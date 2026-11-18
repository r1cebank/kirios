//! Unprivileged personal task list (ADR 0025). One user-owned JSON Lines file,
//! one task per line so independent edits merge by line. Readers fail safely;
//! writers serialize, replace atomically and preserve invalid input.
use crate::{Error, invalid_arguments};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: u64 = 256 * 1024;
const MAX_TASKS: usize = 500;
const MAX_TITLE: usize = 200;
const FILE: &str = "tasks.jsonl";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Header {
    schema_version: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// Local wall-clock `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`; no time zone.
    pub due: Option<String>,
    pub done: bool,
    /// UTC `YYYY-MM-DDTHH:MM:SSZ`.
    pub created: String,
    pub completed: Option<String>,
}

fn digits(bytes: &[u8]) -> Option<u32> {
    bytes.iter().try_fold(0u32, |total, byte| {
        byte.is_ascii_digit()
            .then(|| total * 10 + u32::from(byte - b'0'))
    })
}

fn valid_date(bytes: &[u8]) -> bool {
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && digits(&bytes[..4]).is_some()
        && digits(&bytes[5..7]).is_some_and(|month| (1..=12).contains(&month))
        && digits(&bytes[8..10]).is_some_and(|day| (1..=31).contains(&day))
}

fn valid_clock(bytes: &[u8], seconds: bool) -> bool {
    let length = if seconds { 8 } else { 5 };
    bytes.len() == length
        && bytes[2] == b':'
        && digits(&bytes[..2]).is_some_and(|hour| hour < 24)
        && digits(&bytes[3..5]).is_some_and(|minute| minute < 60)
        && (!seconds || (bytes[5] == b':' && digits(&bytes[6..8]).is_some_and(|s| s < 60)))
}

pub fn valid_due(value: &str) -> bool {
    let bytes = value.as_bytes();
    match bytes.len() {
        10 => valid_date(bytes),
        16 => valid_date(&bytes[..10]) && bytes[10] == b'T' && valid_clock(&bytes[11..], false),
        _ => false,
    }
}

fn valid_stamp(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 20
        && valid_date(&bytes[..10])
        && bytes[10] == b'T'
        && valid_clock(&bytes[11..19], true)
        && bytes[19] == b'Z'
}

pub fn valid_title(value: &str) -> bool {
    !value.trim().is_empty()
        && value.chars().count() <= MAX_TITLE
        && !value.chars().any(char::is_control)
}

pub fn valid_id(value: &str) -> bool {
    value.len() == 14
        && value.starts_with("t-")
        && value[2..]
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

impl Task {
    fn valid(&self) -> bool {
        valid_id(&self.id)
            && valid_title(&self.title)
            && self.due.as_deref().is_none_or(valid_due)
            && valid_stamp(&self.created)
            && self.completed.as_deref().is_none_or(valid_stamp)
            && self.done == self.completed.is_some()
    }
}

/// A complete, strict document or nothing: one bad line invalidates the file.
pub fn parse(bytes: &[u8]) -> Option<Vec<Task>> {
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text.lines();
    let header: Header = serde_json::from_str(lines.next()?).ok()?;
    if header.schema_version != 1 {
        return None;
    }
    let mut tasks: Vec<Task> = Vec::new();
    for line in lines {
        let task: Task = serde_json::from_str(line).ok()?;
        if !task.valid() || tasks.len() >= MAX_TASKS || tasks.iter().any(|t| t.id == task.id) {
            return None;
        }
        tasks.push(task);
    }
    Some(tasks)
}

fn serialize(tasks: &[Task]) -> Vec<u8> {
    let mut out = serde_json::to_vec(&Header { schema_version: 1 }).expect("serializable header");
    out.push(b'\n');
    for task in tasks {
        out.extend(serde_json::to_vec(task).expect("serializable task"));
        out.push(b'\n');
    }
    out
}

/// UTC timestamp from seconds since the epoch, without a date-time dependency.
fn stamp(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let rest = seconds % 86_400;
    // Civil-from-days, proleptic Gregorian calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

fn now() -> SystemTimeParts {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    SystemTimeParts {
        seconds: elapsed.as_secs(),
        nanos: elapsed.as_nanos(),
    }
}

struct SystemTimeParts {
    seconds: u64,
    nanos: u128,
}

fn new_id(title: &str, existing: &[Task]) -> String {
    let time = now();
    for attempt in 0u32.. {
        let mut hash = Sha256::new();
        hash.update(time.nanos.to_le_bytes());
        hash.update(std::process::id().to_le_bytes());
        hash.update(attempt.to_le_bytes());
        hash.update(title.as_bytes());
        let id = format!(
            "t-{}",
            hash.finalize()[..6]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        );
        if !existing.iter().any(|task| task.id == id) {
            return id;
        }
    }
    unreachable!("an unused identifier exists below the task limit")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Add { title: String, due: Option<String> },
    Done { id: String, done: bool },
    Remove { id: String },
}

impl Change {
    fn valid(&self) -> bool {
        match self {
            Change::Add { title, due } => {
                valid_title(title) && due.as_deref().is_none_or(valid_due)
            }
            Change::Done { id, .. } | Change::Remove { id } => valid_id(id),
        }
    }

    fn apply(&self, tasks: &mut Vec<Task>) -> Result<bool, Error> {
        match self {
            Change::Add { title, due } => {
                if tasks.len() >= MAX_TASKS {
                    return Err(Error::new(
                        5,
                        "E_TASKS_LIMIT",
                        "The task list is full; remove finished tasks before adding more.",
                    ));
                }
                tasks.push(Task {
                    id: new_id(title, tasks),
                    title: title.trim().to_string(),
                    due: due.clone(),
                    done: false,
                    created: stamp(now().seconds),
                    completed: None,
                });
                Ok(true)
            }
            Change::Done { id, done } => {
                let task = tasks.iter_mut().find(|t| &t.id == id).ok_or_else(missing)?;
                if task.done == *done {
                    return Ok(false);
                }
                task.done = *done;
                task.completed = done.then(|| stamp(now().seconds));
                Ok(true)
            }
            Change::Remove { id } => {
                let index = tasks.iter().position(|t| &t.id == id).ok_or_else(missing)?;
                tasks.remove(index);
                Ok(true)
            }
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub tasks: Vec<Task>,
    pub source: &'static str,
    pub dry_run: bool,
    pub changed: bool,
}

fn io_error(_: std::io::Error) -> Error {
    Error::new(
        9,
        "E_TASKS_IO",
        "Tasks could not be accessed; check ownership and permissions.",
    )
}
fn unsafe_path() -> Error {
    Error::new(
        8,
        "E_TASKS_UNSAFE",
        "Tasks require an owned, non-writable-by-others directory and regular file, without symlinks or hard links.",
    )
}
fn conflict() -> Error {
    Error::new(
        5,
        "E_TASKS_INVALID",
        "The task file is invalid or uses an unsupported schema; preserve and repair it before changing it.",
    )
}
fn missing() -> Error {
    Error::new(5, "E_TASKS_NOT_FOUND", "No task has that identifier.")
}

pub struct Store {
    directory: PathBuf,
}

impl Store {
    pub fn from_environment() -> Result<Self, Error> {
        // sudo must never create root-owned files in a user's data directory.
        if unsafe { libc::geteuid() } == 0 || unsafe { libc::geteuid() != libc::getuid() } {
            return Err(unsafe_path());
        }
        let base = match std::env::var_os("XDG_DATA_HOME").filter(|p| !p.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => PathBuf::from(std::env::var_os("HOME").ok_or_else(unsafe_path)?)
                .join(".local/share"),
        };
        if !base.is_absolute() {
            return Err(unsafe_path());
        }
        Ok(Self {
            directory: base.join("kirios"),
        })
    }

    fn check_directory(&self, create: bool) -> Result<bool, Error> {
        if create {
            fs::create_dir_all(self.directory.parent().ok_or_else(unsafe_path)?)
                .map_err(io_error)?;
            match fs::DirBuilder::new().mode(0o700).create(&self.directory) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(e) => return Err(io_error(e)),
            }
        }
        let metadata = match fs::symlink_metadata(&self.directory) {
            Ok(value) => value,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(io_error(e)),
        };
        if !metadata.is_dir()
            || metadata.uid() != unsafe { libc::geteuid() }
            || metadata.mode() & 0o022 != 0
        {
            return Err(unsafe_path());
        }
        Ok(true)
    }

    fn open(&self, name: &str, create: bool) -> Result<Option<File>, Error> {
        let mut options = OpenOptions::new();
        options
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
        if create {
            options.write(true).create(true).mode(0o600);
        }
        let file = match options.open(self.directory.join(name)) {
            Ok(file) => file,
            Err(e) if !create && e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return Err(unsafe_path()),
            Err(e) => return Err(io_error(e)),
        };
        let m = file.metadata().map_err(io_error)?;
        if !m.is_file()
            || m.uid() != unsafe { libc::geteuid() }
            || m.mode() & 0o022 != 0
            || m.nlink() > 1
            || (create && m.nlink() != 1)
        {
            return Err(unsafe_path());
        }
        Ok(Some(file))
    }

    pub fn read(&self) -> Result<Snapshot, Error> {
        let file = if self.check_directory(false)? {
            self.open(FILE, false)?
        } else {
            None
        };
        let (tasks, source) = if let Some(file) = file {
            let mut bytes = Vec::new();
            file.take(LIMIT + 1)
                .read_to_end(&mut bytes)
                .map_err(io_error)?;
            match parse(&bytes) {
                Some(tasks) => (tasks, "user"),
                None => (Vec::new(), "invalid"),
            }
        } else {
            (Vec::new(), "missing")
        };
        Ok(Snapshot {
            tasks,
            source,
            dry_run: false,
            changed: false,
        })
    }

    pub fn update(&self, change: &Change, dry_run: bool) -> Result<Snapshot, Error> {
        // Validate arguments before creating directories or lock files.
        if !change.valid() {
            return Err(invalid_arguments());
        }
        if dry_run {
            return self.preview(change);
        }
        self.check_directory(true)?;
        let lock = self.open("tasks.lock", true)?.ok_or_else(unsafe_path)?;
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::WouldBlock {
                return Err(io_error(error));
            }
            return Err(Error::new(
                5,
                "E_TASKS_BUSY",
                "Another task writer is active; retry the change.",
            ));
        }
        let result = self.preview(change)?;
        if result.changed {
            self.replace(&result.tasks, result.source == "missing")?;
        }
        Ok(Snapshot {
            dry_run: false,
            source: if result.changed {
                "user"
            } else {
                result.source
            },
            ..result
        })
    }

    fn preview(&self, change: &Change) -> Result<Snapshot, Error> {
        let mut snapshot = self.read()?;
        if snapshot.source == "invalid" {
            return Err(conflict());
        }
        snapshot.changed = change.apply(&mut snapshot.tasks)?;
        snapshot.dry_run = true;
        Ok(snapshot)
    }

    fn replace(&self, tasks: &[Task], absent: bool) -> Result<(), Error> {
        let temporary =
            self.directory
                .join(format!(".tasks-{}-{}.tmp", std::process::id(), now().nanos));
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&temporary)
                .map_err(io_error)?;
            file.write_all(&serialize(tasks)).map_err(io_error)?;
            file.sync_all().map_err(io_error)?;
            let destination = self.directory.join(FILE);
            if absent {
                // Atomic create-if-absent: never truncate a file that appeared.
                fs::hard_link(&temporary, destination).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        conflict()
                    } else {
                        io_error(e)
                    }
                })?;
                fs::remove_file(&temporary).map_err(io_error)?;
            } else {
                self.open(FILE, false)?.ok_or_else(conflict)?;
                fs::rename(&temporary, destination).map_err(io_error)?;
            }
            File::open(&self.directory)
                .and_then(|file| file.sync_all())
                .map_err(io_error)
        })();
        let _ = fs::remove_file(temporary);
        result
    }
}

pub fn command(args: &[String]) -> Result<Snapshot, Error> {
    let mut positional: Vec<&str> = Vec::new();
    let mut json = false;
    let mut dry_run = false;
    let mut due: Option<String> = None;
    let mut iterator = args.iter();
    while let Some(arg) = iterator.next() {
        match arg.as_str() {
            "--json" if !json => json = true,
            "--dry-run" if !dry_run => dry_run = true,
            "--due" if due.is_none() => {
                due = Some(iterator.next().ok_or_else(invalid_arguments)?.clone())
            }
            value if !value.starts_with("--") => positional.push(value),
            _ => return Err(invalid_arguments()),
        }
    }
    let change = match positional.as_slice() {
        ["list"] if !dry_run && due.is_none() => return Store::from_environment()?.read(),
        ["add", title] => Change::Add {
            title: (*title).to_string(),
            due,
        },
        ["done", id] if due.is_none() => Change::Done {
            id: (*id).to_string(),
            done: true,
        },
        ["undone", id] if due.is_none() => Change::Done {
            id: (*id).to_string(),
            done: false,
        },
        ["remove", id] if due.is_none() => Change::Remove {
            id: (*id).to_string(),
        },
        _ => return Err(invalid_arguments()),
    };
    if !change.valid() {
        return Err(invalid_arguments());
    }
    Store::from_environment()?
        .update(&change, dry_run)
        .map(|mut result| {
            result.dry_run = dry_run;
            result
        })
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
