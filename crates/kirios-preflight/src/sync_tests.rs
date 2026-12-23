use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU64, Ordering};

static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

/// A home, a state directory and a local Git repository acting as the remote.
struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "kirios-sync-test-{}-{}",
            std::process::id(),
            FIXTURE_ID.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        for part in ["home", "state", "bindings", "remote"] {
            fs::create_dir_all(path.join(part)).unwrap();
        }
        let fixture = Self(path);
        fixture.git(&["init", "--quiet", "--initial-branch=main", "."]);
        fixture
    }
    fn git(&self, arguments: &[&str]) -> String {
        let output = Command::new(option_env!("KIRIOS_GIT").unwrap_or("/usr/bin/git"))
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(["-c", "commit.gpgSign=false"])
            .args(arguments)
            .current_dir(self.0.join("remote"))
            .env("HOME", self.0.join("home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{arguments:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }
    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.0.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }
    fn profile(&self, packages: &[&str], files: &[(&str, &[u8])]) {
        let entries: Vec<_> = files
            .iter()
            .enumerate()
            .map(|(n, (target, bytes))| {
                self.write(&format!("remote/files/{n}"), bytes);
                serde_json::json!({"source": format!("files/{n}"), "target": target})
            })
            .collect();
        let manifest = serde_json::json!({
            "schemaVersion": 1, "name": "personal", "packages": packages, "files": entries
        });
        self.write(
            &format!("remote/{}", profile::MANIFEST),
            manifest.to_string().as_bytes(),
        );
    }
    fn commit(&self) -> String {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "-m", "change"]);
        self.git(&["rev-parse", "HEAD"])
    }
    fn store(&self) -> Store {
        Store {
            home: self.0.join("home"),
            directory: self.0.join("state/kirios"),
            bindings: self.0.join("bindings"),
            host: Some("desk".to_owned()),
        }
    }
    fn url(&self) -> String {
        self.0.join("remote").to_str().unwrap().to_owned()
    }
    fn init(&self) -> Store {
        let store = self.store();
        store.init(SHARED, &self.url(), None).unwrap();
        store
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn file<'a>(plan: &'a Plan, target: &str) -> &'a FilePlan {
    plan.files.iter().find(|f| f.target == target).unwrap()
}

const HELIX: &str = ".config/helix/config.toml";
const SHARED: LayerName = LayerName::Shared;
const PRIVATE: LayerName = LayerName::Private;
const TMUX: &str = ".config/tmux/tmux.conf";

#[test]
fn addresses_that_could_carry_a_secret_or_another_transport_are_refused() {
    for url in [
        "https://example.org/me/profile.git",
        "https://example.org:8443/me/profile",
        "ssh://git@example.org/me/profile.git",
        "ssh://git@example.org:2222/~me/profile.git",
        "git@example.org:me/profile.git",
        "example.org:profile",
    ] {
        assert_eq!(transport(url), Some(Transport::Remote), "{url}");
    }
    assert_eq!(transport("/srv/my profile"), Some(Transport::Local));
    for url in [
        "",
        "profile",
        "./profile",
        "http://example.org/x",
        "git://example.org/x",
        "file:///srv/x",
        "ext::sh -c id",
        "https://token@example.org/x",
        "https://example.org/x?token=secret",
        "https://example.org/x#y",
        "https://example.org",
        "https://example.org:0/x",
        "https://-example.org/x",
        "ssh://me:secret@example.org/x",
        "ssh://-oProxyCommand=id/x",
        "ssh://-l@example.org/x",
        "-oProxyCommand=id:x",
        "-u@example.org:x",
        "git@example.org:-x",
        "git@example.org:x;id",
        "git@example.org:$(id)",
        "https://example.org/x\n",
        "https://example.org/x y",
        "--upload-pack=id",
    ] {
        assert_eq!(transport(url), None, "{url}");
    }
    // Built here so the source holds no address that looks like a credential.
    let password = format!("https://{}@example.org/x", "me:secret");
    assert_eq!(transport(&password), None);
    assert_eq!(transport(&format!("/{}", "a".repeat(512))), None);
}

#[test]
fn branches_are_conservative() {
    for branch in ["main", "feature/one", "v1.2", "_x", "a+b"] {
        assert!(valid_branch(branch), "{branch}");
    }
    for branch in [
        "", "-x", "a..b", "a//b", "/a", "a/", ".a", "a/.b", "a.lock", "a.", "a b", "a:b", "a^",
        "a~1", "@{u}", "*",
    ] {
        assert!(!valid_branch(branch), "{branch}");
    }
}

#[test]
fn init_connects_once_and_reads_the_committed_profile() {
    let fixture = Fixture::new();
    fixture.profile(&["jq"], &[(HELIX, b"theme = \"a\"\n")]);
    let revision = fixture.commit();
    // Uncommitted work in the source is not part of the profile.
    fixture.profile(&["jq", "ripgrep"], &[(HELIX, b"theme = \"dirty\"\n")]);
    let store = fixture.store();
    assert!(!store.status().unwrap().configured);
    assert_eq!(store.plan().unwrap_err().code, "E_SYNC_UNCONFIGURED");
    assert_eq!(store.pull().unwrap_err().code, "E_SYNC_UNCONFIGURED");
    assert!(
        !fixture.0.join("state/kirios").exists(),
        "reads create nothing"
    );

    let status = store.init(SHARED, &fixture.url(), None).unwrap();
    assert!(status.configured);
    assert_eq!(status.layers[0].branch, "main");
    assert_eq!(status.layers[0].revision, revision);
    let plan = store.plan().unwrap();
    assert!(plan.valid && !plan.up_to_date);
    assert_eq!(plan.packages.add, ["jq"]);
    let staged = plan.profile.as_ref().unwrap();
    assert_eq!(staged.revision.as_deref(), Some(revision.as_str()));
    assert_eq!(staged.files[0].sha256, profile::sha(b"theme = \"a\"\n"));
    assert_eq!(file(&plan, HELIX).change, Change::Add);
    assert_eq!(file(&plan, HELIX).local, Local::Absent);
    assert_eq!(plan.conflicts, 0);

    let sync = store.sync(SHARED);
    assert_eq!(fs::metadata(&sync).unwrap().mode() & 0o777, 0o700);
    // Nothing is checked out, and no hook from a template is installed.
    assert!(!sync.join("repo.git").join(profile::MANIFEST).exists());
    assert!(!sync.join("repo.git/hooks").exists());
    assert_eq!(
        store.init(SHARED, &fixture.url(), None).unwrap_err().code,
        "E_SYNC_EXISTS"
    );
}

#[test]
fn a_failed_first_fetch_leaves_nothing_connected() {
    let fixture = Fixture::new();
    let store = fixture.store();
    // No commit yet, so there is no default branch.
    assert!(store.init(SHARED, &fixture.url(), None).is_err());
    fixture.commit();
    let missing = store
        .init(SHARED, &fixture.url(), Some("absent"))
        .unwrap_err();
    assert_eq!((missing.exit, missing.code), (6, "E_SYNC_FETCH"));
    let nowhere = fixture.0.join("nowhere");
    assert_eq!(
        store
            .init(SHARED, nowhere.to_str().unwrap(), None)
            .unwrap_err()
            .code,
        "E_SYNC_FETCH"
    );
    assert_eq!(
        store.init(SHARED, "ext::sh -c id", None).unwrap_err().code,
        "E_SYNC_URL"
    );
    assert!(!store.status().unwrap().configured);
    let left: Vec<_> = fs::read_dir(&store.directory)
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    assert_eq!(left, [".sync.lock"]);
}

#[test]
fn pull_reports_changes_and_rewritten_history_and_survives_a_lost_remote() {
    let fixture = Fixture::new();
    fixture.profile(&["jq"], &[]);
    let first = fixture.commit();
    let store = fixture.init();
    let same = store.pull().unwrap();
    assert!(!same.changed && !same.layers[0].rewritten);

    fixture.profile(&["ripgrep"], &[]);
    let second = fixture.commit();
    let pull = store.pull().unwrap();
    assert!(pull.changed && !pull.layers[0].rewritten);
    assert_eq!(
        (
            &pull.layers[0].previous_revision,
            &pull.plan.layers[0].revision
        ),
        (&first, &second)
    );
    assert_eq!(pull.plan.packages.add, ["ripgrep"]);

    fixture.git(&["commit", "--quiet", "--amend", "-m", "rewritten"]);
    let third = fixture.git(&["rev-parse", "HEAD"]);
    let pull = store.pull().unwrap();
    assert!(pull.changed && pull.layers[0].rewritten);
    assert_eq!(pull.layers[0].previous_revision, second);

    // Offline: the last fetched revision stays readable.
    fs::rename(fixture.0.join("remote"), fixture.0.join("gone")).unwrap();
    assert_eq!(store.pull().unwrap_err().code, "E_SYNC_FETCH");
    let plan = store.plan().unwrap();
    assert!(plan.valid);
    assert_eq!(plan.layers[0].revision, third);
}

#[test]
fn hostile_commits_are_refused_by_the_profile_validator() {
    let fixture = Fixture::new();
    fixture.write(
        &format!("remote/{}", profile::MANIFEST),
        serde_json::json!({
            "schemaVersion": 1, "name": "p", "packages": [],
            "files": [
                {"source": "link", "target": ".config/nvim/a"},
                {"source": "dir-link/x", "target": ".config/nvim/b"},
                {"source": "script", "target": ".config/nvim/c"},
                {"source": "real", "target": ".config/nvim/d"},
                {"source": "big", "target": ".config/nvim/e"},
                {"source": "../outside", "target": ".config/nvim/f"},
                {"source": "key", "target": ".config/nvim/g"},
                {"source": "ok", "target": ".config/kirios/preferences.json"},
                {"source": "vendored", "target": ".config/nvim/h"}
            ]
        })
        .to_string()
        .as_bytes(),
    );
    let remote = fixture.0.join("remote");
    fixture.write("remote/real/x", b"x");
    fixture.write("remote/ok", b"{}");
    fixture.write("remote/big", &vec![b'a'; 256 * 1024 + 1]);
    let header = format!("-----BEGIN OPENSSH {} KEY-----\n", "PRIVATE");
    fixture.write("remote/key", header.as_bytes());
    fixture.write("remote/script", b"#!/bin/sh\n");
    fs::set_permissions(remote.join("script"), fs::Permissions::from_mode(0o755)).unwrap();
    symlink("/etc/passwd", remote.join("link")).unwrap();
    symlink("real", remote.join("dir-link")).unwrap();
    fixture.git(&["add", "--all"]);
    // A submodule entry, without any submodule configuration.
    let gitlink = format!("160000,{},vendored", "1".repeat(40));
    fixture.git(&["update-index", "--add", "--cacheinfo", &gitlink]);
    fixture.git(&["commit", "--quiet", "-m", "hostile"]);
    let store = fixture.init();
    let plan = store.plan().unwrap();
    assert!(!plan.valid && plan.profile.is_none() && plan.files.is_empty());
    let codes: Vec<_> = plan
        .problems
        .iter()
        .map(|p| (p.code, p.entry.unwrap()))
        .collect();
    assert_eq!(
        codes,
        [
            ("E_PROFILE_SOURCE_UNSAFE", 0),
            ("E_PROFILE_SOURCE_MISSING", 1),
            ("E_PROFILE_SOURCE_EXECUTABLE", 2),
            ("E_PROFILE_SOURCE_UNSAFE", 3),
            ("E_PROFILE_TOO_LARGE", 4),
            ("E_PROFILE_SOURCE_PATH", 5),
            ("E_PROFILE_SECRET", 6),
            ("E_PROFILE_TARGET_RESERVED", 7),
            ("E_PROFILE_SOURCE_UNSAFE", 8),
        ]
    );
    assert_eq!(plan_refusal(&plan).unwrap().code, "E_PROFILE_INVALID");
    let report = store.stage(&fixture.0.join("stage")).unwrap();
    assert!(!report.valid && !report.staged);
    assert!(!fixture.0.join("stage").exists());
}

#[test]
fn conflicts_are_copied_once_and_originals_are_never_changed() {
    let fixture = Fixture::new();
    fixture.profile(
        &[],
        &[
            (HELIX, b"theme = \"profile\"\n"),
            (TMUX, b"set -g mouse on\n"),
            (".config/bat/config", b"--plain\n"),
            (".config/git/config", b"[core]\n"),
            (".config/btop/btop.conf", b"x\n"),
        ],
    );
    fixture.commit();
    let store = fixture.init();
    let home = fixture.0.join("home");
    fixture.write(&format!("home/{HELIX}"), b"theme = \"mine\"\n");
    fs::set_permissions(home.join(HELIX), fs::Permissions::from_mode(0o640)).unwrap();
    fixture.write(&format!("home/{TMUX}"), b"set -g mouse on\n");
    fs::create_dir_all(home.join(".config/bat/config")).unwrap();
    fs::create_dir_all(home.join("dotfiles/btop")).unwrap();
    symlink("../dotfiles/btop", home.join(".config/btop")).unwrap();
    fs::create_dir_all(home.join(".config/git")).unwrap();
    symlink("/nowhere/gitconfig", home.join(".config/git/config")).unwrap();

    let plan = store.plan().unwrap();
    assert_eq!(file(&plan, HELIX).local, Local::Modified);
    assert_eq!(file(&plan, TMUX).local, Local::Identical);
    assert_eq!(file(&plan, ".config/bat/config").local, Local::Blocked);
    assert_eq!(file(&plan, ".config/btop/btop.conf").local, Local::Blocked);
    assert_eq!(file(&plan, ".config/git/config").local, Local::Modified);
    assert_eq!(plan.conflicts, 4);
    assert_eq!(plan_refusal(&plan).unwrap().code, "E_SYNC_CONFLICT");

    let (dry, refusal) = store.backup(true).unwrap();
    assert_eq!(refusal.unwrap().code, "E_SYNC_BLOCKED");
    assert!(!dry.changed && dry.directory.is_none());
    assert_eq!(dry.saved.len(), 2);
    assert!(!store.backups().exists());

    let (backup, refusal) = store.backup(false).unwrap();
    assert_eq!(refusal.unwrap().code, "E_SYNC_BLOCKED");
    assert_eq!(
        backup.blocked,
        [".config/bat/config", ".config/btop/btop.conf"]
    );
    let directory = backup.directory.unwrap();
    let copy = directory.join("files").join(HELIX);
    assert_eq!(fs::read(&copy).unwrap(), b"theme = \"mine\"\n");
    assert_eq!(fs::metadata(&copy).unwrap().mode() & 0o777, 0o600);
    assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
    assert_eq!(
        fs::read_link(directory.join("files/.config/git/config")).unwrap(),
        Path::new("/nowhere/gitconfig")
    );
    let entry = backup.saved.iter().find(|s| s.target == HELIX).unwrap();
    assert_eq!(entry.mode.as_deref(), Some("0640"));
    // The originals are untouched, and the plan knows about the copies.
    assert_eq!(fs::read(home.join(HELIX)).unwrap(), b"theme = \"mine\"\n");
    assert_eq!(
        fs::metadata(home.join(HELIX)).unwrap().mode() & 0o777,
        0o640
    );
    let plan = store.plan().unwrap();
    assert!(file(&plan, HELIX).backed_up && file(&plan, HELIX).conflict);
    assert!(!file(&plan, ".config/bat/config").backed_up);
    let (again, _) = store.backup(false).unwrap();
    assert!(!again.changed && again.saved.is_empty());

    // A newer edit, or a damaged copy, needs a new backup.
    fixture.write(&format!("home/{HELIX}"), b"theme = \"newer\"\n");
    assert!(!file(&store.plan().unwrap(), HELIX).backed_up);
    let (newer, _) = store.backup(false).unwrap();
    assert!(newer.changed && newer.directory.as_ref() != Some(&directory));
    let copy = newer.directory.unwrap().join("files").join(HELIX);
    fs::write(copy, b"damaged").unwrap();
    assert!(!file(&store.plan().unwrap(), HELIX).backed_up);
    assert_eq!(
        fs::read(directory.join("files").join(HELIX)).unwrap(),
        b"theme = \"mine\"\n"
    );
}

#[test]
fn the_plan_compares_with_the_applied_profile() {
    let Some(user) = profile::current_user() else {
        return;
    };
    let fixture = Fixture::new();
    fixture.profile(&["jq", "tree"], &[(HELIX, b"a\n"), (TMUX, b"b\n")]);
    fixture.commit();
    let store = fixture.init();
    let staged = store.plan().unwrap().profile.unwrap();
    let mut binding = serde_json::json!({
        "schemaVersion": 1, "user": user, "name": "personal",
        "contentSha256": staged.content_sha256, "revision": staged.revision,
        "packages": ["jq"], "excludedPackages": ["tree"], "targets": [HELIX, TMUX]
    });
    let record = format!("bindings/{user}.json");
    fixture.write(&record, binding.to_string().as_bytes());
    let plan = store.plan().unwrap();
    assert!(plan.up_to_date);
    assert!(plan.packages.add.is_empty() && plan.packages.remove.is_empty());
    assert_eq!(store.status().unwrap().applied.unwrap().name, "personal");

    binding["contentSha256"] = "0".repeat(64).into();
    binding["packages"] = serde_json::json!(["bat"]);
    binding["targets"] = serde_json::json!([HELIX, ".config/bat/config"]);
    fixture.write(&record, binding.to_string().as_bytes());
    fixture.write("home/.config/bat/config", b"mine\n");
    let plan = store.plan().unwrap();
    assert!(!plan.up_to_date);
    assert_eq!(plan.packages.add, ["jq"]);
    assert_eq!(plan.packages.remove, ["bat"]);
    assert_eq!(file(&plan, HELIX).change, Change::Update);
    assert_eq!(file(&plan, TMUX).change, Change::Add);
    let removed = file(&plan, ".config/bat/config");
    assert_eq!(removed.change, Change::Remove);
    assert!(
        !removed.conflict,
        "Home Manager leaves a replaced link alone"
    );
    assert_eq!(plan.conflicts, 0);
}

#[test]
fn only_home_manager_links_count_as_managed() {
    let store = "/nix/store/0123456789abcdfghijklmnpqrsvwxyz";
    assert!(home_manager_link(
        format!("{store}-home-manager-files/.config/x").as_bytes()
    ));
    for text in [
        format!("{store}-other/.config/x"),
        format!("{store}-home-manager-files"),
        "/home/me/x-home-manager-files/y".to_owned(),
    ] {
        assert!(!home_manager_link(text.as_bytes()), "{text}");
    }
}

#[test]
fn damaged_or_unsafe_state_is_refused_and_preserved() {
    let fixture = Fixture::new();
    fixture.profile(&[], &[]);
    fixture.commit();
    let store = fixture.init();
    let path = store.sync(SHARED).join("state.json");
    let good = fs::read_to_string(&path).unwrap();
    for bad in [
        "{}".to_owned(),
        good.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2"),
        good.replace("\"branch\": \"main\"", "\"branch\": \"--upload-pack=id\""),
        good.replace(&fixture.url(), "ext::sh -c id"),
    ] {
        assert_ne!(bad, good);
        fs::write(&path, &bad).unwrap();
        assert_eq!(store.status().unwrap_err().code, "E_SYNC_STATE");
        assert_eq!(store.pull().unwrap_err().code, "E_SYNC_STATE");
        assert_eq!(fs::read_to_string(&path).unwrap(), bad);
    }
    fs::write(&path, &good).unwrap();
    let held = store.lock().unwrap();
    assert_eq!(store.pull().unwrap_err().code, "E_SYNC_BUSY");
    drop(held);
    fs::set_permissions(&store.directory, fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(store.status().unwrap_err().code, "E_SYNC_UNSAFE");
    assert_eq!(store.pull().unwrap_err().code, "E_SYNC_UNSAFE");
}

/// The committed fixtures: a shared profile, a private one laid over it, and
/// the stage they make on the host `kirios-vm`.
#[test]
fn a_private_repository_is_laid_over_the_shared_one() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = fixtures
        .ancestors()
        .map(|path| path.join("tests/fixtures/profile"))
        .find(|path| path.is_dir())
        .unwrap();
    let publish = |fixture: &Fixture, name: &str| {
        let manifest = fs::read(fixtures.join(name).join(profile::MANIFEST)).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        let hosts = value["hosts"].as_array().unwrap();
        for file in hosts
            .iter()
            .chain([&value])
            .flat_map(|section| section["files"].as_array().unwrap())
        {
            let source = file["source"].as_str().unwrap();
            let bytes = fs::read(fixtures.join(name).join(source)).unwrap();
            fixture.write(&format!("remote/{source}"), &bytes);
        }
        fixture.write(&format!("remote/{}", profile::MANIFEST), &manifest);
        fixture.commit()
    };
    let (shared, private) = (Fixture::new(), Fixture::new());
    let first = publish(&shared, "shared");
    let second = publish(&private, "private");
    let mut store = shared.store();
    store.host = Some("kirios-vm".to_owned());
    // A private repository is only ever an addition.
    let alone = store.init(PRIVATE, &private.url(), None).unwrap_err();
    assert_eq!(alone.code, "E_SYNC_UNCONFIGURED");
    store.init(SHARED, &shared.url(), None).unwrap();
    let plan = store.plan().unwrap();
    assert_eq!(plan.packages.add, ["btop", "jq", "ripgrep"]);
    let status = store.init(PRIVATE, &private.url(), None).unwrap();
    assert_eq!(
        status.layers.iter().map(|l| l.layer).collect::<Vec<_>>(),
        LAYERS
    );
    let again = store.init(PRIVATE, &private.url(), None).unwrap_err();
    assert_eq!(again.code, "E_SYNC_EXISTS");

    let plan = store.plan().unwrap();
    assert_eq!(plan.host.as_deref(), Some("kirios-vm"));
    assert!(plan.layers.iter().all(|layer| layer.names_host));
    assert_eq!(
        file(&plan, ".config/git/config").layer,
        Some(LayerName::Private)
    );
    assert_eq!(
        file(&plan, ".config/nvim/init.lua").layer,
        Some(LayerName::Shared)
    );
    let stage = shared.0.join("stage");
    assert!(store.stage(&stage).unwrap().staged);
    let staged = fs::read_to_string(stage.join("manifest.json"))
        .unwrap()
        .replace(&first, "a1b2c3d4e5f6")
        .replace(&second, "0f1e2d3c4b5a");
    let committed = fixtures.join("stages/layered");
    assert_eq!(
        staged,
        fs::read_to_string(committed.join("manifest.json")).unwrap()
    );
    let names = |path: &Path| {
        let mut names: Vec<_> = fs::read_dir(path.join("files"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&stage), names(&committed));

    // Another machine shares the common part only.
    store.host = Some("kirios-arm-vm".to_owned());
    let other = store.plan().unwrap();
    assert!(other.layers[0].names_host && !other.layers[1].names_host);
    assert_eq!(other.profile.unwrap().packages, ["jq", "ripgrep", "tree"]);
}

#[test]
fn a_pull_moves_both_repositories_or_neither() {
    let (shared, private) = (Fixture::new(), Fixture::new());
    shared.profile(&["jq"], &[]);
    let first = shared.commit();
    private.profile(&["tree"], &[]);
    private.commit();
    let store = shared.init();
    store.init(PRIVATE, &private.url(), None).unwrap();
    shared.profile(&["bat"], &[]);
    let second = shared.commit();
    let (here, away) = (private.0.join("remote"), private.0.join("away"));
    fs::rename(&here, &away).unwrap();
    assert_eq!(store.pull().unwrap_err().code, "E_SYNC_FETCH");
    let plan = store.plan().unwrap();
    assert_eq!(plan.layers[0].revision, first);
    assert_eq!(plan.packages.add, ["jq", "tree"]);

    fs::rename(&away, &here).unwrap();
    let pull = store.pull().unwrap();
    assert!(pull.changed && pull.layers[0].changed && !pull.layers[1].changed);
    assert_eq!(pull.plan.layers[0].revision, second);
    assert_eq!(pull.plan.packages.add, ["bat", "tree"]);

    // A refusal says which repository it is in, without repeating its text.
    private.profile(&["not-a-package"], &[]);
    private.commit();
    let plan = store.pull().unwrap().plan;
    assert!(!plan.valid);
    assert_eq!(plan.problems.len(), 1);
    assert_eq!(plan.problems[0].code, "E_PROFILE_PACKAGE_UNKNOWN");
    assert_eq!(plan.problems[0].layer, Some(LayerName::Private));

    // A damaged private connection is reported, not ignored.
    fs::write(store.sync(PRIVATE).join("state.json"), "{}").unwrap();
    assert_eq!(store.plan().unwrap_err().code, "E_SYNC_STATE");
    assert_eq!(store.status().unwrap_err().code, "E_SYNC_STATE");
}
