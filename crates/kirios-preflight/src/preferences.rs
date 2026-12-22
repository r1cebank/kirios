//! Unprivileged, bounded runtime preferences. Declarative defaults never own
//! the user's file; readers fail safely and writers preserve invalid input.
use crate::{Error, invalid_arguments};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const LIMIT: u64 = 16 * 1024;
const DEFAULTS: &str = include_str!("../../../desktop/theme/defaults.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    schema_version: u8,
    accent: String,
    wallpaper: String,
    clock_visible: bool,
    clock_position: String,
    panel_position: String,
    desktop_label_visible: bool,
    // Added after v1 shipped (ADR 0027). Absent means classic, and classic is
    // written as absent, so documents that never chose another experience keep
    // the original v1 form that earlier generations accept.
    #[serde(default = "classic", skip_serializing_if = "is_classic")]
    experience: String,
}

fn classic() -> String {
    "classic".into()
}
fn is_classic(value: &str) -> bool {
    value == "classic"
}

impl Default for Preferences {
    fn default() -> Self {
        serde_json::from_str(DEFAULTS).expect("validated packaged defaults")
    }
}

impl Preferences {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        if bytes.len() as u64 > LIMIT {
            return None;
        }
        let value: Self = serde_json::from_slice(bytes).ok()?;
        (value.schema_version == 1
            && ["blue", "teal", "amber"].contains(&value.accent.as_str())
            && ["geometry", "plain"].contains(&value.wallpaper.as_str())
            && ["left", "right"].contains(&value.clock_position.as_str())
            && ["top", "bottom"].contains(&value.panel_position.as_str())
            && ["classic", "quiet", "studio"].contains(&value.experience.as_str()))
        .then_some(value)
    }

    fn change(&mut self, field: &str, value: &str) -> Result<(), Error> {
        match field {
            "accent" if ["blue", "teal", "amber"].contains(&value) => self.accent = value.into(),
            "wallpaper" if ["geometry", "plain"].contains(&value) => self.wallpaper = value.into(),
            "clockPosition" if ["left", "right"].contains(&value) => {
                self.clock_position = value.into()
            }
            "panelPosition" if ["top", "bottom"].contains(&value) => {
                self.panel_position = value.into()
            }
            "experience" if ["classic", "quiet", "studio"].contains(&value) => {
                self.experience = value.into()
            }
            "clockVisible" if ["true", "false"].contains(&value) => {
                self.clock_visible = value == "true"
            }
            "desktopLabelVisible" if ["true", "false"].contains(&value) => {
                self.desktop_label_visible = value == "true"
            }
            _ => return Err(invalid_arguments()),
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub preferences: Preferences,
    pub source: &'static str,
    pub dry_run: bool,
    pub changed: bool,
}

fn io_error(_: std::io::Error) -> Error {
    Error::new(
        9,
        "E_PREFERENCES_IO",
        "Preferences could not be accessed; check ownership and permissions.",
    )
}
fn unsafe_path() -> Error {
    Error::new(
        8,
        "E_PREFERENCES_UNSAFE",
        "Preferences require an owned, non-writable-by-others directory and regular file, without symlinks or hard links.",
    )
}
fn conflict() -> Error {
    Error::new(
        5,
        "E_PREFERENCES_INVALID",
        "Preferences are invalid or use an unsupported schema; preserve and repair the file before changing it.",
    )
}

pub struct Store {
    directory: PathBuf,
}

impl Store {
    pub fn from_environment() -> Result<Self, Error> {
        // sudo must never create root-owned files in a user's configuration.
        if unsafe { libc::geteuid() } == 0 || unsafe { libc::geteuid() != libc::getuid() } {
            return Err(unsafe_path());
        }
        let base = match std::env::var_os("XDG_CONFIG_HOME").filter(|p| !p.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => {
                PathBuf::from(std::env::var_os("HOME").ok_or_else(unsafe_path)?).join(".config")
            }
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
            // XDG_CONFIG_HOME may itself be a user-chosen symlink; only the
            // dedicated kirios directory and files must not be symlinks.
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
        // An already-open reader may observe nlink=0 after a concurrent
        // atomic replacement. Its old inode still contains a complete file.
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
            self.open("preferences.json", false)?
        } else {
            None
        };
        let (preferences, source) = if let Some(file) = file {
            let mut bytes = Vec::new();
            file.take(LIMIT + 1)
                .read_to_end(&mut bytes)
                .map_err(io_error)?;
            match Preferences::parse(&bytes) {
                Some(value) => (value, "user"),
                None => (Preferences::default(), "defaults-invalid"),
            }
        } else {
            (Preferences::default(), "defaults-missing")
        };
        Ok(Snapshot {
            preferences,
            source,
            dry_run: false,
            changed: false,
        })
    }

    pub fn update(&self, change: Option<(&str, &str)>, dry_run: bool) -> Result<Snapshot, Error> {
        // Validate arguments before creating directories or lock files.
        if let Some((field, value)) = change {
            Preferences::default().change(field, value)?;
        }
        if dry_run {
            return self.preview(change);
        }
        self.check_directory(true)?;
        let lock = self
            .open("preferences.lock", true)?
            .ok_or_else(unsafe_path)?;
        // Cooperating writers serialize complete read-modify-replace operations.
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::WouldBlock {
                return Err(io_error(error));
            }
            return Err(Error::new(
                5,
                "E_PREFERENCES_BUSY",
                "Another preferences writer is active; retry the change.",
            ));
        }
        let result = self.preview(change)?;
        if result.changed {
            self.replace(&result.preferences, result.source == "defaults-missing")?;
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

    fn preview(&self, change: Option<(&str, &str)>) -> Result<Snapshot, Error> {
        let mut snapshot = self.read()?;
        if change.is_some() && snapshot.source == "defaults-invalid" {
            return Err(conflict());
        }
        let before = snapshot.preferences.clone();
        if let Some((field, value)) = change {
            snapshot.preferences.change(field, value)?;
        }
        snapshot.changed = before != snapshot.preferences || snapshot.source == "defaults-missing";
        // init deliberately preserves even a malformed/future file byte-for-byte.
        if change.is_none() && snapshot.source == "defaults-invalid" {
            snapshot.changed = false;
        }
        snapshot.dry_run = true;
        Ok(snapshot)
    }

    fn replace(&self, preferences: &Preferences, absent: bool) -> Result<(), Error> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let temporary = self
            .directory
            .join(format!(".preferences-{}-{nonce}.tmp", std::process::id()));
        let result = (|| {
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(&temporary)
                .map_err(io_error)?;
            let mut bytes =
                serde_json::to_vec_pretty(preferences).expect("serializable preferences");
            bytes.push(b'\n');
            file.write_all(&bytes).map_err(io_error)?;
            file.sync_all().map_err(io_error)?;
            let destination = self.directory.join("preferences.json");
            if absent {
                // Atomic create-if-absent also protects against noncooperating
                // first-run creators. Never truncate an existing user file.
                fs::hard_link(&temporary, destination).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        conflict()
                    } else {
                        io_error(e)
                    }
                })?;
                fs::remove_file(&temporary).map_err(io_error)?;
            } else {
                // External editors are same-user trusted peers. Their edits
                // must also use preferences.lock to participate in serialization.
                self.open("preferences.json", false)?.ok_or_else(conflict)?;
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
    for arg in args {
        match arg.as_str() {
            "--json" if !json => json = true,
            "--dry-run" if !dry_run => dry_run = true,
            value if !value.starts_with("--") => positional.push(value),
            _ => return Err(invalid_arguments()),
        }
    }
    let change = match positional.as_slice() {
        ["get"] if !dry_run => return Store::from_environment()?.read(),
        ["init"] => None,
        ["set", field, value] => Some((*field, *value)),
        _ => return Err(invalid_arguments()),
    };
    Store::from_environment()?
        .update(change, dry_run)
        .map(|mut result| {
            result.dry_run = dry_run;
            result
        })
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
