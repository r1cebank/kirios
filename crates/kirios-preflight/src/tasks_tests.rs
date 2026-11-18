use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::sync::atomic::{AtomicU64, Ordering};

static FIXTURE_ID: AtomicU64 = AtomicU64::new(0);

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let name = format!(
            "kirios-tasks-test-{}-{}-{}",
            std::process::id(),
            FIXTURE_ID.fetch_add(1, Ordering::Relaxed),
            now().nanos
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
        self.0.join("kirios/tasks.jsonl")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn add(title: &str, due: Option<&str>) -> Change {
    Change::Add {
        title: title.into(),
        due: due.map(Into::into),
    }
}

#[test]
fn missing_list_and_dry_run_create_nothing() {
    let f = Fixture::new();
    let store = f.store();
    let empty = store.read().unwrap();
    assert_eq!((empty.source, empty.tasks.len()), ("missing", 0));
    let preview = store.update(&add("Send stems", None), true).unwrap();
    assert!(preview.dry_run && preview.changed && preview.tasks.len() == 1);
    assert!(!f.0.join("kirios").exists());
}

#[test]
fn add_done_undone_remove_round_trip_with_private_modes() {
    let f = Fixture::new();
    let store = f.store();
    let first = store
        .update(&add("  Send stems  ", Some("2026-11-17T12:00")), false)
        .unwrap();
    assert_eq!(first.source, "user");
    assert_eq!(fs::metadata(f.file()).unwrap().mode() & 0o777, 0o600);
    assert_eq!(
        fs::metadata(f.0.join("kirios")).unwrap().mode() & 0o777,
        0o700
    );
    let task = first.tasks[0].clone();
    assert_eq!(task.title, "Send stems");
    assert_eq!(task.due.as_deref(), Some("2026-11-17T12:00"));
    assert!(valid_id(&task.id) && !task.done && task.completed.is_none());

    store.update(&add("Buy cables", None), false).unwrap();
    let text = fs::read_to_string(f.file()).unwrap();
    assert_eq!(text.lines().count(), 3);
    assert_eq!(text.lines().next().unwrap(), r#"{"schemaVersion":1}"#);

    let done = Change::Done {
        id: task.id.clone(),
        done: true,
    };
    let after = store.update(&done, false).unwrap();
    assert!(after.changed && after.tasks[0].done && after.tasks[0].completed.is_some());
    let before = fs::read(f.file()).unwrap();
    assert!(!store.update(&done, false).unwrap().changed);
    assert_eq!(fs::read(f.file()).unwrap(), before);

    let undone = Change::Done {
        id: task.id.clone(),
        done: false,
    };
    let after = store.update(&undone, false).unwrap();
    assert!(!after.tasks[0].done && after.tasks[0].completed.is_none());

    let after = store
        .update(&Change::Remove { id: task.id }, false)
        .unwrap();
    assert_eq!(after.tasks.len(), 1);
    assert_eq!(after.tasks[0].title, "Buy cables");
    assert_eq!(store.read().unwrap().tasks, after.tasks);
}

#[test]
fn unknown_identifier_and_invalid_arguments_change_nothing() {
    let f = Fixture::new();
    let store = f.store();
    store.update(&add("Keep", None), false).unwrap();
    let before = fs::read(f.file()).unwrap();
    let absent = Change::Remove {
        id: "t-000000000000".into(),
    };
    assert_eq!(
        store.update(&absent, false).unwrap_err().code,
        "E_TASKS_NOT_FOUND"
    );
    for change in [
        add("", None),
        add("   ", None),
        add("line\nbreak", None),
        add(&"x".repeat(201), None),
        add("ok", Some("tomorrow")),
        add("ok", Some("2026-13-01")),
        add("ok", Some("2026-11-17T24:00")),
        add("ok", Some("2026-11-17 12:00")),
        Change::Remove {
            id: "../etc/passwd".into(),
        },
        Change::Done {
            id: "t-XYZ".into(),
            done: true,
        },
    ] {
        assert_eq!(
            store.update(&change, false).unwrap_err().code,
            "E_ARGUMENTS"
        );
    }
    assert_eq!(fs::read(f.file()).unwrap(), before);
}

#[test]
fn invalid_future_and_oversized_files_are_preserved() {
    let valid = r#"{"id":"t-0123456789ab","title":"A","due":null,"done":false,"created":"2026-11-17T01:02:03Z","completed":null}"#;
    let cases: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"not json\n".to_vec(),
        b"{\"schemaVersion\":2}\n".to_vec(),
        format!("{{\"schemaVersion\":1}}\n{valid}\n{valid}\n").into_bytes(),
        format!(
            "{{\"schemaVersion\":1}}\n{}\n",
            valid.replace("\"done\":false", "\"done\":true")
        )
        .into_bytes(),
        format!(
            "{{\"schemaVersion\":1}}\n{}\n",
            valid.replace("}", ",\"extra\":1}")
        )
        .into_bytes(),
        vec![b' '; (LIMIT + 1) as usize],
    ];
    for bytes in cases {
        let f = Fixture::new();
        let store = f.store();
        fs::DirBuilder::new()
            .mode(0o700)
            .create(f.0.join("kirios"))
            .unwrap();
        fs::write(f.file(), &bytes).unwrap();
        fs::set_permissions(f.file(), fs::Permissions::from_mode(0o600)).unwrap();
        let snapshot = store.read().unwrap();
        assert_eq!((snapshot.source, snapshot.tasks.len()), ("invalid", 0));
        assert_eq!(
            store.update(&add("New", None), false).unwrap_err().code,
            "E_TASKS_INVALID"
        );
        assert_eq!(
            store.update(&add("New", None), true).unwrap_err().code,
            "E_TASKS_INVALID"
        );
        assert_eq!(fs::read(f.file()).unwrap(), bytes);
    }
}

#[test]
fn symlinked_and_shared_paths_are_refused() {
    let f = Fixture::new();
    let store = f.store();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(f.0.join("kirios"))
        .unwrap();
    let target = f.0.join("elsewhere");
    fs::write(&target, b"{\"schemaVersion\":1}\n").unwrap();
    symlink(&target, f.file()).unwrap();
    assert_eq!(store.read().unwrap_err().code, "E_TASKS_UNSAFE");
    assert_eq!(
        store.update(&add("New", None), false).unwrap_err().code,
        "E_TASKS_UNSAFE"
    );
    assert_eq!(fs::read(&target).unwrap(), b"{\"schemaVersion\":1}\n");

    let g = Fixture::new();
    fs::DirBuilder::new()
        .mode(0o777)
        .create(g.0.join("kirios"))
        .unwrap();
    fs::set_permissions(g.0.join("kirios"), fs::Permissions::from_mode(0o777)).unwrap();
    assert_eq!(g.store().read().unwrap_err().code, "E_TASKS_UNSAFE");
}

#[test]
fn list_is_capped_and_timestamps_are_well_formed() {
    assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
    assert_eq!(stamp(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(stamp(1_794_873_723), "2026-11-17T00:02:03Z");
    assert!(valid_stamp(&stamp(now().seconds)));

    let mut tasks = Vec::new();
    for index in 0..MAX_TASKS {
        assert!(
            add(&format!("Task {index}"), None)
                .apply(&mut tasks)
                .unwrap()
        );
    }
    assert_eq!(parse(&serialize(&tasks)).unwrap().len(), MAX_TASKS);
    assert_eq!(
        add("One too many", None)
            .apply(&mut tasks)
            .unwrap_err()
            .code,
        "E_TASKS_LIMIT"
    );
    let mut ids: Vec<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), MAX_TASKS);
}

#[test]
fn command_parses_flags_once_and_rejects_everything_else() {
    let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    for bad in [
        vec![],
        vec!["list", "--dry-run"],
        vec!["list", "--due", "2026-11-17"],
        vec!["add"],
        vec!["add", "a", "b"],
        vec!["add", "a", "--due"],
        vec!["add", "a", "--due", "x", "--due", "y"],
        vec!["add", "a", "--json", "--json"],
        vec!["add", "a", "--unknown"],
        vec!["done", "t-0123456789ab", "--due", "2026-11-17"],
        vec!["purge"],
    ] {
        assert_eq!(command(&args(&bad)).unwrap_err().code, "E_ARGUMENTS");
    }
}
