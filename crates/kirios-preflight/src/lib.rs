pub mod desktop_status;
mod hardware;
mod install_journal;
pub mod install_plan;
pub mod preferences;
mod preflight;
pub mod profile;
pub mod secrets;
pub mod sync;
pub mod tasks;
pub mod vm_format;
pub mod welcome;

pub use hardware::{BlockDevice, HardwareProbe, assess_disks, hardware_probe};
pub use preflight::{Check, CheckStatus, Preflight, collect_preflight, validate_metadata};

use serde::Serialize;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Error {
    pub code: &'static str,
    pub message: &'static str,
    pub recoverable: bool,
    #[serde(skip)]
    pub exit: i32,
}

impl Error {
    pub fn new(exit: i32, code: &'static str, message: &'static str) -> Self {
        Self {
            code,
            message,
            recoverable: true,
            exit,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope<T: Serialize> {
    schema_version: u8,
    ok: bool,
    request_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Error>,
    warnings: Vec<&'static str>,
}

impl<T: Serialize> Envelope<T> {
    pub fn with_warnings(mut self, warnings: Vec<&'static str>) -> Self {
        self.warnings = warnings;
        self
    }
}

pub fn envelope<T: Serialize>(data: Option<T>, error: Option<Error>) -> Envelope<T> {
    Envelope {
        schema_version: 1,
        ok: error.is_none(),
        request_id: format!(
            "req-{}-{:x}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ),
        data,
        error,
        warnings: vec!["Diagnostics and previews grant no write authorization."],
    }
}

// Fixed executables and argument arrays; never invoke a shell. Production paths
// are compiled from pinned Nix packages. Raw subprocess diagnostics are discarded.
pub(crate) fn output(program: &str, arguments: &[&str]) -> Option<String> {
    let (status, text) = command_result(program, arguments)?;
    (status == 0).then_some(text)
}

pub(crate) fn command_result(program: &str, arguments: &[&str]) -> Option<(i32, String)> {
    let timeout = option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout");
    let result = Command::new(timeout)
        .args(["--signal=TERM", "--kill-after=2s", "12s", program])
        .args(arguments)
        .env_clear()
        .env("LC_ALL", "C")
        .env("PATH", "/run/current-system/sw/bin")
        .env("HOME", "/var/empty")
        .output()
        .ok()?;
    if result.stdout.len() > 2 * 1024 * 1024 {
        return None;
    }
    Some((
        result.status.code()?,
        String::from_utf8(result.stdout).ok()?,
    ))
}

/// An exclusive advisory lock on an open file, never waited for. Closing the
/// file is not enough to release it: a child forked by another thread shares
/// the lock until it executes its program, so dropping the guard unlocks.
#[derive(Debug)]
pub(crate) struct FileLock(File);

impl FileLock {
    /// `None` when another holder has the lock.
    pub(crate) fn acquire(file: File) -> io::Result<Option<Self>> {
        // SAFETY: a valid descriptor.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(Some(Self(file)));
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::WouldBlock {
            Ok(None)
        } else {
            Err(error)
        }
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        // SAFETY: a valid descriptor.
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

pub fn display_safe(value: &str) -> String {
    value
        .chars()
        .filter(|c| !c.is_control())
        .take(240)
        .collect()
}

pub fn print_json<T: Serialize>(value: &T) {
    // All models contain only JSON-compatible fields, with no raw command output.
    println!(
        "{}",
        serde_json::to_string(value).expect("serializable diagnostic model")
    );
}

pub fn invalid_arguments() -> Error {
    Error::new(
        2,
        "E_ARGUMENTS",
        "Unsupported command or arguments; use --help.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_lock_is_released_even_if_a_child_inherited_it() {
        let path = std::env::temp_dir().join(format!("kirios-lock-test-{}", std::process::id()));
        let file = File::create(&path).unwrap();
        // Shares the open file, as a forked child does before it executes.
        let inherited = file.try_clone().unwrap();
        let lock = FileLock::acquire(file).unwrap().unwrap();
        assert!(
            FileLock::acquire(File::open(&path).unwrap())
                .unwrap()
                .is_none()
        );
        drop(lock);
        assert!(
            FileLock::acquire(File::open(&path).unwrap())
                .unwrap()
                .is_some()
        );
        drop(inherited);
        std::fs::remove_file(path).unwrap();
    }
}
