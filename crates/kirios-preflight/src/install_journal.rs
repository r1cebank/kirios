//! Fixed-field diagnostics only. A journal is never permission to resume.
use crate::Error;
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

pub(crate) const PATH: &str = "/run/kirios-installer/install-journal.jsonl";
const MAX_BYTES: u64 = 65536;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stage {
    RequestStarted,
    ClosuresVerificationStarted,
    ClosuresVerified,
    ReviewStarted,
    ConsentVerified,
    FormatStarted,
    FormatVerified,
    InstallStarted,
    MountsVerified,
    RecoveryInstallStarted,
    RecoveryInstalled,
    CurrentInstallStarted,
    CurrentInstalled,
    CredentialsStarted,
    CredentialsInstalled,
    InstallationVerified,
    InstallationFailed,
    CleanupFailed,
    Completed,
    Failed,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Binding {
    pub plan_sha256: String,
    pub source_nar_hash: String,
    pub lock_sha256: String,
    pub format_script_sha256: String,
    pub install_script_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Filesystems {
    esp_uuid: String,
    root_uuid: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    schema_version: u8,
    sequence: usize,
    stage: Stage,
    #[serde(skip_serializing_if = "Option::is_none")]
    binding: Option<Binding>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filesystems: Option<Filesystems>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_exit: Option<i32>,
}

fn invalid() -> Error {
    Error::new(
        13,
        "E_JOURNAL_INVALID",
        "The bounded private install journal cannot be verified or saved. No automatic retry is allowed.",
    )
}

fn hex(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_uuid(value: &str, length: usize) -> bool {
    value.len() == length && value.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

fn validate(bytes: &[u8]) -> Result<usize, Error> {
    if bytes.len() as u64 > MAX_BYTES || (!bytes.is_empty() && !bytes.ends_with(b"\n")) {
        return Err(invalid());
    }
    let mut count = 0;
    for line in bytes.split(|b| *b == b'\n').filter(|line| !line.is_empty()) {
        let record: Record = serde_json::from_slice(line).map_err(|_| invalid())?;
        count += 1;
        if record.schema_version != 1 || record.sequence != count || count > 256 {
            return Err(invalid());
        }
        if record
            .error_exit
            .is_some_and(|exit| !(2..=13).contains(&exit))
        {
            return Err(invalid());
        }
        if let Some(b) = record.binding
            && (!hex(&b.plan_sha256, 64)
                || !hex(&b.lock_sha256, 64)
                || !hex(&b.format_script_sha256, 64)
                || !hex(&b.install_script_sha256, 64)
                || !b.source_nar_hash.starts_with("sha256-")
                || b.source_nar_hash.len() != 51
                || !b.source_nar_hash[7..]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
        {
            return Err(invalid());
        }
        if let Some(f) = record.filesystems
            && (!valid_uuid(&f.esp_uuid, 9) || !valid_uuid(&f.root_uuid, 36))
        {
            return Err(invalid());
        }
    }
    Ok(count)
}

fn private_file(path: &Path) -> Result<File, Error> {
    let file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| invalid())?;
    let m = file.metadata().map_err(|_| invalid())?;
    if !m.is_file()
        || m.uid() != unsafe { libc::geteuid() }
        || m.nlink() != 1
        || m.mode() & 0o777 != 0o600
        || m.len() > MAX_BYTES
    {
        return Err(invalid());
    }
    Ok(file)
}

pub(crate) fn event(
    stage: Stage,
    binding: Option<Binding>,
    error_exit: Option<i32>,
) -> Result<(), Error> {
    append(Path::new(PATH), stage, binding, error_exit)
}

fn append(
    path: &Path,
    stage: Stage,
    binding: Option<Binding>,
    error_exit: Option<i32>,
) -> Result<(), Error> {
    let mut file = private_file(path)?;
    let mut previous = Vec::new();
    (&mut file)
        .take(MAX_BYTES + 1)
        .read_to_end(&mut previous)
        .map_err(|_| invalid())?;
    let sequence = validate(&previous)? + 1;
    let record = Record {
        schema_version: 1,
        sequence,
        stage,
        binding,
        filesystems: None,
        error_exit,
    };
    let mut line = serde_json::to_vec(&record).map_err(|_| invalid())?;
    line.push(b'\n');
    previous.extend_from_slice(&line);
    validate(&previous)?;
    file.write_all(&line).map_err(|_| invalid())?;
    file.sync_all().map_err(|_| invalid())?;
    File::open(path.parent().ok_or_else(invalid)?)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn journal_refuses_unknown_fields_stages_sequences_and_truncated_records() {
        let good = br#"{"schemaVersion":1,"sequence":1,"stage":"request-started"}"#;
        let mut bytes = good.to_vec();
        bytes.push(b'\n');
        assert_eq!(validate(&bytes).unwrap(), 1);
        for bad in [good.to_vec(), b"{\"schemaVersion\":1,\"sequence\":2,\"stage\":\"request-started\"}\n".to_vec(),
            b"{\"schemaVersion\":1,\"sequence\":1,\"stage\":\"arbitrary-text\"}\n".to_vec(),
            b"{\"schemaVersion\":1,\"sequence\":1,\"stage\":\"failed\",\"password\":\"must-not-parse\"}\n".to_vec()] {
            assert!(validate(&bad).is_err());
        }
    }

    #[test]
    fn journal_append_is_private_and_rejects_symlink_and_oversize_state() {
        let dir = std::env::temp_dir().join(format!("kirios-journal-test-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("journal");
        append(&path, Stage::RequestStarted, None, None).unwrap();
        append(&path, Stage::Failed, None, Some(7)).unwrap();
        assert_eq!(validate(&std::fs::read(&path).unwrap()).unwrap(), 2);
        assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o777, 0o600);
        let link = dir.join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(append(&link, Stage::Completed, None, None).is_err());
        assert!(validate(&vec![b'x'; MAX_BYTES as usize + 1]).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
