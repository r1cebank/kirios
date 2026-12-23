use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU64, Ordering};

static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "kirios-secrets-test-{}-{}",
            std::process::id(),
            FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir(&path).unwrap();
        DirBuilder::new()
            .mode(0o700)
            .create(path.join("run"))
            .unwrap();
        Self(path)
    }
    fn store(&self) -> Store {
        Store {
            data: self.0.join("data/kirios"),
            runtime: Some(self.0.join("run")),
            memory_only: false,
        }
    }
    /// Encrypt with the real command and wrap it as the profile reader would.
    fn secret(&self, store: &Store, name: &str, plain: &[u8]) -> Secret {
        let id = FIXTURE_ID.fetch_add(1, Ordering::Relaxed);
        let path = self.0.join(format!("{name}-{id}.age"));
        store.encrypt(plain, &path, &[]).unwrap();
        wrap(name, fs::read(path).unwrap())
    }
    /// Everything under the runtime directory except the lock file.
    fn left(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.0.join("run/kirios"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|name| name != ".secrets.lock")
            .collect();
        names.sort();
        names
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn wrap(name: &str, encrypted: Vec<u8>) -> Secret {
    Secret {
        name: name.to_owned(),
        layer: LayerName::Private,
        sha256: crate::profile::sha(&encrypted),
        encrypted,
    }
}

fn mode(path: &Path) -> u32 {
    fs::metadata(path).unwrap().mode() & 0o777
}

#[test]
fn recipients_that_could_run_a_plugin_are_refused() {
    let good = format!("age1{}", "q".repeat(58));
    assert!(valid_recipient(&good));
    for bad in [
        "",
        "age1",
        "age1yubikey1qqqq",
        &format!("{good}q"),
        &good.to_uppercase(),
        &format!("ssh-ed25519 {}", "A".repeat(50)),
        &format!("age1{}\n", "q".repeat(57)),
    ] {
        assert!(!valid_recipient(bad), "{bad}");
    }
}

#[test]
fn a_key_is_created_once_and_only_a_private_one_is_used() {
    let fixture = Fixture::new();
    let store = fixture.store();
    assert_eq!(store.status(&[]).unwrap().key, Key::Absent);
    assert_eq!(store.read_key().unwrap_err().code, "E_SECRETS_KEY_MISSING");
    let created = store.keygen(false).unwrap();
    assert!(valid_recipient(&created.recipient) && !created.protected);
    assert_eq!(mode(&created.path), 0o600);
    assert_eq!(mode(&store.data), 0o700);
    let before = fs::read(&created.path).unwrap();
    assert_eq!(
        store.keygen(false).unwrap_err().code,
        "E_SECRETS_KEY_EXISTS"
    );
    assert_eq!(fs::read(&created.path).unwrap(), before);
    assert_eq!(store.status(&[]).unwrap().key, Key::Ready);

    fs::set_permissions(&created.path, fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(store.status(&[]).unwrap().key, Key::Unsafe);
    assert_eq!(store.read_key().unwrap_err().code, "E_SECRETS_KEY_UNSAFE");
    fs::rename(&created.path, fixture.0.join("elsewhere")).unwrap();
    fs::set_permissions(
        fixture.0.join("elsewhere"),
        fs::Permissions::from_mode(0o600),
    )
    .unwrap();
    symlink(fixture.0.join("elsewhere"), &created.path).unwrap();
    assert_eq!(store.read_key().unwrap_err().code, "E_SECRETS_KEY_UNSAFE");
    fs::remove_file(&created.path).unwrap();
    write_new(&created.path, 0o600, b"not a key\n").unwrap();
    let error = store
        .encrypt(b"x", &fixture.0.join("x.age"), &[])
        .unwrap_err();
    assert_eq!(error.code, "E_SECRETS_KEY");
}

#[test]
fn secrets_unlock_together_follow_the_profile_and_lock() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.keygen(false).unwrap();
    let one = fixture.secret(&store, "one", b"canary one\n");
    let binary: Vec<u8> = (0..=255).cycle().take(PLAIN_LIMIT as usize).collect();
    let two = fixture.secret(&store, "two", &binary);
    assert!(!contains(&one.encrypted, b"canary"));
    let states = |wanted: &[Secret]| {
        let status = store.status(wanted).unwrap();
        let states: Vec<_> = status.secrets.iter().map(|s| s.state).collect();
        (states, status.extra)
    };
    let both = [one.clone(), two.clone()];
    assert_eq!(states(&both).0, [Lock::Locked, Lock::Locked]);

    let (unlocked, refusal) = store.unlock(&both).unwrap();
    assert!(refusal.is_none() && unlocked.changed);
    assert_eq!(unlocked.unlocked, ["one", "two"]);
    let directory = unlocked.directory;
    assert_eq!(mode(&directory), 0o700);
    assert_eq!(mode(&directory.join("one")), 0o400);
    assert_eq!(fs::read(directory.join("one")).unwrap(), b"canary one\n");
    assert_eq!(fs::read(directory.join("two")).unwrap(), binary);
    assert_eq!(states(&both).0, [Lock::Unlocked, Lock::Unlocked]);
    assert_eq!(fixture.left(), ["secrets"]);
    assert!(!store.unlock(&both).unwrap().0.changed);

    // A changed file is reported until it is unlocked again, and one that left
    // the profile is removed.
    let newer = [fixture.secret(&store, "one", b"newer\n")];
    assert_eq!(
        states(&newer),
        (vec![Lock::Outdated], vec!["two".to_owned()])
    );
    assert!(store.unlock(&newer).unwrap().0.changed);
    assert_eq!(fs::read(directory.join("one")).unwrap(), b"newer\n");
    assert!(!directory.join("two").exists());

    // Locking needs no key, and clears up after a killed unlock.
    fs::remove_file(store.key_path()).unwrap();
    let staging = fixture.0.join("run/kirios").join(STAGING);
    DirBuilder::new().mode(0o700).create(&staging).unwrap();
    fs::write(staging.join("one"), b"canary").unwrap();
    assert!(store.lock().unwrap().changed);
    assert!(fixture.left().is_empty());
    assert!(!store.lock().unwrap().changed);
}

#[test]
fn a_wrong_key_or_damaged_file_changes_nothing() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.keygen(false).unwrap();
    let good = fixture.secret(&store, "good", b"canary\n");
    store.unlock(std::slice::from_ref(&good)).unwrap();
    let directory = fixture.0.join("run/kirios/secrets");

    let stranger = Fixture::new();
    let theirs = stranger.store();
    theirs.keygen(false).unwrap();
    let foreign = stranger.secret(&theirs, "foreign", b"theirs\n");
    // Truncated inside the payload: age prints part of it before failing.
    let raw = store.key_path();
    let recipient = Store::recipients(&fs::read(raw).unwrap())
        .unwrap()
        .remove(0);
    let whole = age(
        age_program(),
        &os(&["--encrypt", "--recipient", &recipient]),
        Some(&vec![b'a'; PLAIN_LIMIT as usize]),
        CIPHER_LIMIT,
    )
    .unwrap();
    let cut = wrap("cut", whole[..whole.len() - 40].to_vec());
    let newer = fixture.secret(&store, "good", b"newer\n");
    let (result, refusal) = store.unlock(&[newer, foreign.clone(), cut]).unwrap();
    assert_eq!(refusal.unwrap().code, "E_SECRETS_DECRYPT");
    assert_eq!(result.failed, ["foreign", "cut"]);
    assert!(!result.changed && result.unlocked.is_empty());
    assert_eq!(fs::read(directory.join("good")).unwrap(), b"canary\n");
    assert_eq!(fixture.left(), ["secrets"]);

    // Another person's key can be added when encrypting.
    let shared = fixture.0.join("shared.age");
    let recipient = Store::recipients(&theirs.identity().unwrap())
        .unwrap()
        .remove(0);
    let encrypted = store.encrypt(b"both\n", &shared, &[&recipient]).unwrap();
    assert_eq!(encrypted.recipients, 2);
    let shared = wrap("shared", fs::read(shared).unwrap());
    for store in [&store, &theirs] {
        assert!(
            store
                .unlock(std::slice::from_ref(&shared))
                .unwrap()
                .1
                .is_none()
        );
    }
}

#[test]
fn only_a_private_memory_backed_directory_is_used() {
    let fixture = Fixture::new();
    let mut store = fixture.store();
    store.keygen(false).unwrap();
    let secret = [fixture.secret(&store, "one", b"canary\n")];
    let run = fixture.0.join("run");
    fs::set_permissions(&run, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(store.unlock(&secret).unwrap_err().code, "E_SECRETS_RUNTIME");
    assert_eq!(store.status(&secret).unwrap().directory, None);
    fs::set_permissions(&run, fs::Permissions::from_mode(0o700)).unwrap();
    // Someone prepared the destination.
    symlink("/nowhere", run.join("kirios")).unwrap();
    assert_eq!(store.unlock(&secret).unwrap_err().code, "E_SECRETS_UNSAFE");
    fs::remove_file(run.join("kirios")).unwrap();
    store.runtime = None;
    assert_eq!(store.unlock(&secret).unwrap_err().code, "E_SECRETS_RUNTIME");
    #[cfg(target_os = "linux")]
    assert!(!in_memory(Path::new("/proc")));
}

#[test]
fn encrypt_never_replaces_a_file() {
    let fixture = Fixture::new();
    let store = fixture.store();
    store.keygen(false).unwrap();
    let path = fixture.0.join("x.age");
    fs::write(&path, b"mine").unwrap();
    for destination in [path.clone(), fixture.0.join("absent/x.age")] {
        let error = store.encrypt(b"x", &destination, &[]).unwrap_err();
        assert_eq!(error.code, "E_SECRETS_DESTINATION");
    }
    assert_eq!(fs::read(&path).unwrap(), b"mine");
}

#[test]
fn command_arguments_are_strict() {
    for bad in [
        &[][..],
        &["show"],
        &["unlock", "--force"],
        &["encrypt"],
        &["encrypt", "--recipient"],
        &["encrypt", "x.age", "--recipient"],
        &["encrypt", "x.age", "--recipient", "age1plugin1x"],
        &["keygen", "x"],
    ] {
        let args: Vec<_> = bad.iter().map(|s| s.to_string()).collect();
        assert_eq!(command(&args).unwrap_err().code, "E_ARGUMENTS", "{bad:?}");
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}
