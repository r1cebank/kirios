use super::*;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Barrier};

static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let name = format!(
            "kirios-preferences-test-{}-{}-{}",
            std::process::id(),
            FIXTURE_ID.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn store(&self) -> Store {
        Store {
            directory: self.0.join("kirios"),
        }
    }
    fn file(&self) -> PathBuf {
        self.0.join("kirios/preferences.json")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn missing_defaults_preview_and_initialization_do_not_overwrite() {
    let f = Fixture::new();
    let store = f.store();
    assert_eq!(store.read().unwrap().source, "defaults-missing");
    assert!(
        store
            .update(Some(("accent", "teal")), true)
            .unwrap()
            .dry_run
    );
    assert!(!f.0.join("kirios").exists());
    store.update(None, false).unwrap();
    assert_eq!(fs::metadata(f.file()).unwrap().mode() & 0o777, 0o600);
    store.update(Some(("accent", "teal")), false).unwrap();
    let before = fs::read(f.file()).unwrap();
    assert!(!store.update(None, false).unwrap().changed);
    assert_eq!(fs::read(f.file()).unwrap(), before);
    assert_eq!(store.read().unwrap().preferences.accent, "teal");
}

#[test]
fn invalid_duplicate_future_and_large_documents_fall_back_without_data_loss() {
    let f = Fixture::new();
    let store = f.store();
    store.update(None, false).unwrap();
    let original = DEFAULTS.as_bytes();
    let mut cases = vec![
        b"broken synthetic-secret-canary".to_vec(),
        DEFAULTS
            .replace("\"schemaVersion\": 1", "\"schemaVersion\": 2")
            .into_bytes(),
        DEFAULTS
            .replace(
                "\"accent\": \"blue\"",
                "\"accent\": \"blue\", \"accent\": \"teal\"",
            )
            .into_bytes(),
        DEFAULTS
            .replace(
                "\"accent\": \"blue\"",
                "\"accent\": \"; touch /tmp/canary\"",
            )
            .into_bytes(),
        DEFAULTS
            .replace("\"clockVisible\": true", "\"clockVisible\": \"true\"")
            .into_bytes(),
        DEFAULTS.replace("\"clockVisible\": true,", "").into_bytes(),
        DEFAULTS
            .replace(
                "\"clockVisible\": true",
                "\"unknown\": true, \"clockVisible\": true",
            )
            .into_bytes(),
    ];
    for experience in ["\"neon\"", "null", "\"quiet\", \"experience\": \"studio\""] {
        cases.push(
            DEFAULTS
                .replace(
                    "\"clockVisible\": true",
                    &format!("\"experience\": {experience}, \"clockVisible\": true"),
                )
                .into_bytes(),
        );
    }
    let mut large = original.to_vec();
    large.extend(vec![b' '; LIMIT as usize]);
    cases.push(large);
    for bytes in cases {
        fs::write(f.file(), &bytes).unwrap();
        let snapshot = store.read().unwrap();
        assert_eq!(snapshot.source, "defaults-invalid");
        assert_eq!(snapshot.preferences, Preferences::default());
        assert!(!store.update(None, false).unwrap().changed);
        assert_eq!(
            store
                .update(Some(("accent", "teal")), false)
                .unwrap_err()
                .exit,
            5
        );
        assert_eq!(fs::read(f.file()).unwrap(), bytes);
    }
}

#[test]
fn invalid_mutation_has_no_filesystem_side_effects() {
    let f = Fixture::new();
    for pair in [
        ("accent", "#ffffff"),
        ("wallpaper", "/tmp/file"),
        ("clockVisible", "yes"),
        ("command", "sh"),
        ("panelPosition", "center"),
        ("experience", "neon"),
    ] {
        assert_eq!(f.store().update(Some(pair), false).unwrap_err().exit, 2);
        assert!(!f.0.join("kirios").exists());
    }
}

#[test]
fn experience_is_optional_and_classic_restores_the_original_document() {
    let f = Fixture::new();
    let store = f.store();
    store.update(None, false).unwrap();
    let original = fs::read(f.file()).unwrap();
    assert!(!String::from_utf8_lossy(&original).contains("experience"));
    assert_eq!(store.read().unwrap().preferences.experience, "classic");
    store.update(Some(("experience", "studio")), false).unwrap();
    store.update(Some(("accent", "teal")), false).unwrap();
    let saved = store.read().unwrap();
    assert_eq!(saved.source, "user");
    assert_eq!(saved.preferences.experience, "studio");
    store.update(Some(("accent", "blue")), false).unwrap();
    store
        .update(Some(("experience", "classic")), false)
        .unwrap();
    assert_eq!(fs::read(f.file()).unwrap(), original);
}

#[test]
fn symlink_hardlink_and_shared_writable_targets_are_refused() {
    let f = Fixture::new();
    let outside = f.0.join("outside");
    fs::write(&outside, b"preserve").unwrap();
    f.store().check_directory(true).unwrap();
    symlink(&outside, f.file()).unwrap();
    assert_eq!(f.store().read().unwrap_err().exit, 8);
    assert_eq!(f.store().update(None, false).unwrap_err().exit, 8);
    assert_eq!(fs::read(&outside).unwrap(), b"preserve");
    fs::remove_file(f.file()).unwrap();
    fs::hard_link(&outside, f.file()).unwrap();
    assert_eq!(f.store().read().unwrap_err().exit, 8);
    fs::remove_file(f.file()).unwrap();
    fs::set_permissions(f.0.join("kirios"), fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(f.store().read().unwrap_err().exit, 8);
    fs::remove_dir_all(f.0.join("kirios")).unwrap();
    symlink(&f.0, f.0.join("kirios")).unwrap();
    assert_eq!(f.store().read().unwrap_err().exit, 8);
}

#[test]
fn cooperating_writers_preserve_independent_changes_and_readers_never_see_partial_json() {
    let f = Fixture::new();
    f.store().update(None, false).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let mut writers = Vec::new();
    for (field, value) in [("accent", "teal"), ("panelPosition", "bottom")] {
        let directory = f.store().directory;
        let barrier = barrier.clone();
        writers.push(std::thread::spawn(move || {
            barrier.wait();
            for iteration in 0..40 {
                let next = if iteration % 2 == 1 {
                    value
                } else if field == "accent" {
                    "blue"
                } else {
                    "top"
                };
                loop {
                    match (Store {
                        directory: directory.clone(),
                    })
                    .update(Some((field, next)), false)
                    {
                        Ok(_) => break,
                        Err(error) if error.code == "E_PREFERENCES_BUSY" => {
                            std::thread::yield_now()
                        }
                        Err(error) => panic!("unexpected error: {error:?}"),
                    }
                }
            }
        }));
    }
    barrier.wait();
    for _ in 0..400 {
        assert_eq!(f.store().read().unwrap().source, "user");
    }
    for writer in writers {
        writer.join().unwrap();
    }
    let prefs = f.store().read().unwrap().preferences;
    assert_eq!(prefs.accent, "teal");
    assert_eq!(prefs.panel_position, "bottom");
    assert!(
        !fs::read_dir(f.0.join("kirios")).unwrap().any(|p| p
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".tmp"))
    );
}

#[test]
fn locked_writer_and_symlinked_lock_refuse_without_changing_data() {
    let f = Fixture::new();
    let store = f.store();
    store.update(None, false).unwrap();
    let before = fs::read(f.file()).unwrap();
    let lock = store.open("preferences.lock", true).unwrap().unwrap();
    assert_eq!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    let error = store.update(Some(("accent", "teal")), false).unwrap_err();
    assert_eq!(error.code, "E_PREFERENCES_BUSY");
    assert_eq!(error.exit, 5);
    assert_eq!(fs::read(f.file()).unwrap(), before);
    drop(lock);
    fs::remove_file(f.0.join("kirios/preferences.lock")).unwrap();
    symlink(f.file(), f.0.join("kirios/preferences.lock")).unwrap();
    assert_eq!(
        store
            .update(Some(("accent", "teal")), false)
            .unwrap_err()
            .exit,
        8
    );
    assert_eq!(fs::read(f.file()).unwrap(), before);
}
