//! Create-only first-run receipt, separate from mutable appearance preferences.
use crate::{Error, invalid_arguments};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::PathBuf;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Receipt {
    schema_version: u8,
    dismissal: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub pending: bool,
    pub source: &'static str,
    dismissal: Option<String>,
    dry_run: bool,
    changed: bool,
}

fn unsafe_path() -> Error {
    Error::new(
        8,
        "E_WELCOME_UNSAFE",
        "Welcome state requires an unprivileged user and owned regular files/directories without symlinks, hard links or shared write access.",
    )
}
fn io_error(_: std::io::Error) -> Error {
    Error::new(
        9,
        "E_WELCOME_IO",
        "Welcome state is unavailable; check ownership and permissions.",
    )
}
fn conflict() -> Error {
    Error::new(
        5,
        "E_WELCOME_CONFLICT",
        "Welcome state is invalid, unsupported or changed concurrently; preserve and review it before retrying.",
    )
}

fn directory() -> Result<PathBuf, Error> {
    if unsafe { libc::geteuid() } == 0 || unsafe { libc::geteuid() != libc::getuid() } {
        return Err(unsafe_path());
    }
    let base = match std::env::var_os("XDG_STATE_HOME").filter(|p| !p.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => {
            PathBuf::from(std::env::var_os("HOME").ok_or_else(unsafe_path)?).join(".local/state")
        }
    };
    if !base.is_absolute() {
        return Err(unsafe_path());
    }
    Ok(base.join("kirios"))
}

fn check_directory(path: &PathBuf, create: bool) -> Result<bool, Error> {
    if create {
        fs::create_dir_all(path.parent().ok_or_else(unsafe_path)?).map_err(io_error)?;
        match fs::DirBuilder::new().mode(0o700).create(path) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(io_error(e)),
        }
    }
    let m = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(io_error(e)),
    };
    if !m.is_dir() || m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o022 != 0 {
        return Err(unsafe_path());
    }
    Ok(true)
}

fn read(path: &PathBuf) -> Result<State, Error> {
    let pending = |source| State {
        pending: true,
        source,
        dismissal: None,
        dry_run: false,
        changed: false,
    };
    if !check_directory(path, false)? {
        return Ok(pending("missing"));
    }
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path.join("welcome.json"))
    {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(pending("missing")),
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return Err(unsafe_path()),
        Err(e) => return Err(io_error(e)),
    };
    let m = file.metadata().map_err(io_error)?;
    if !m.is_file()
        || m.uid() != unsafe { libc::geteuid() }
        || m.mode() & 0o022 != 0
        || m.nlink() != 1
    {
        return Err(unsafe_path());
    }
    let mut bytes = Vec::new();
    file.take(4097).read_to_end(&mut bytes).map_err(io_error)?;
    let receipt = if bytes.len() <= 4096 {
        serde_json::from_slice::<Receipt>(&bytes).ok()
    } else {
        None
    };
    match receipt {
        Some(r)
            if r.schema_version == 1
                && ["skipped", "completed"].contains(&r.dismissal.as_str()) =>
        {
            Ok(State {
                pending: false,
                source: "user",
                dismissal: Some(r.dismissal),
                dry_run: false,
                changed: false,
            })
        }
        _ => Ok(pending("invalid")),
    }
}

fn dismiss(path: &PathBuf, dismissal: &str, dry_run: bool) -> Result<State, Error> {
    let mut state = read(path)?;
    if state.source == "invalid" {
        return Err(conflict());
    }
    state.dry_run = dry_run;
    if !state.pending {
        return Ok(state);
    }
    state.pending = false;
    state.dismissal = Some(dismissal.into());
    state.changed = true;
    if dry_run {
        return Ok(state);
    }
    check_directory(path, true)?;
    let temporary = path.join(format!(".welcome-{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temporary)
        .map_err(io_error)?;
    let result = (|| {
        let mut bytes = serde_json::to_vec(&Receipt {
            schema_version: 1,
            dismissal: dismissal.into(),
        })
        .expect("serializable receipt");
        bytes.push(b'\n');
        file.write_all(&bytes).map_err(io_error)?;
        file.sync_all().map_err(io_error)?;
        // Complete publication without replacing a preexisting receipt, even
        // from another simultaneous first-run session or uncooperative editor.
        fs::hard_link(&temporary, path.join("welcome.json")).map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                conflict()
            } else {
                io_error(e)
            }
        })?;
        fs::remove_file(&temporary).map_err(io_error)?;
        File::open(path)
            .and_then(|f| f.sync_all())
            .map_err(io_error)
    })();
    let _ = fs::remove_file(&temporary);
    result?;
    state.source = "user";
    Ok(state)
}

pub fn command(args: &[String]) -> Result<State, Error> {
    let mut positional = Vec::new();
    let (mut json, mut dry_run) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--json" if !json => json = true,
            "--dry-run" if !dry_run => dry_run = true,
            value if !value.starts_with("--") => positional.push(value),
            _ => return Err(invalid_arguments()),
        }
    }
    match positional.as_slice() {
        ["get"] if !dry_run => read(&directory()?),
        ["dismiss", reason @ ("skipped" | "completed")] => dismiss(&directory()?, reason, dry_run),
        _ => Err(invalid_arguments()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn receipt_is_create_only_and_preview_preserves_invalid_or_existing_bytes() {
        let path = std::env::temp_dir()
            .join(format!("kirios-welcome-{}", std::process::id()))
            .join("kirios");
        assert!(read(&path).unwrap().pending);
        assert!(dismiss(&path, "skipped", true).unwrap().changed);
        assert!(!path.exists());
        assert!(!dismiss(&path, "skipped", false).unwrap().pending);
        assert_eq!(
            fs::metadata(path.join("welcome.json")).unwrap().mode() & 0o777,
            0o600
        );
        let bytes = fs::read(path.join("welcome.json")).unwrap();
        assert!(!dismiss(&path, "completed", false).unwrap().changed);
        assert_eq!(fs::read(path.join("welcome.json")).unwrap(), bytes);
        for invalid in [
            b"synthetic-canary".as_slice(),
            b"{\"schemaVersion\":999}",
            b"{\"schemaVersion\":1,\"dismissal\":\"skipped\",\"extra\":true}",
        ] {
            fs::write(path.join("welcome.json"), invalid).unwrap();
            assert_eq!(read(&path).unwrap().source, "invalid");
            assert_eq!(dismiss(&path, "completed", false).unwrap_err().exit, 5);
            assert_eq!(fs::read(path.join("welcome.json")).unwrap(), invalid);
        }
        fs::remove_file(path.join("welcome.json")).unwrap();
        std::os::unix::fs::symlink("/dev/null", path.join("welcome.json")).unwrap();
        assert_eq!(read(&path).unwrap_err().exit, 8);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
