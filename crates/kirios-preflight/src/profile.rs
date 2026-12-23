//! Restricted personal profiles (ADR 0026). A profile source is untrusted: it
//! is read only through `kirios-profile.json` and the regular files that it
//! names, walked component by component without following symlinks. A stage
//! holds the normalized manifest and content-addressed copies of exactly the
//! bytes that were validated. Nothing from the source is executed or evaluated.
use crate::{Error, invalid_arguments};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "kirios-profile.json";
const MANIFEST_LIMIT: u64 = 64 * 1024;
pub(crate) const FILE_LIMIT: u64 = 256 * 1024;
const TOTAL_LIMIT: u64 = 2 * 1024 * 1024;
const MAX_PACKAGES: usize = 64;
const MAX_FILES: usize = 64;
const MAX_PATH: usize = 200;
const CATALOGUE: &str = include_str!("../../../contracts/profile-catalogue.json");
const BINDINGS: &str = "/etc/kirios/profiles";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Catalogue {
    pub schema_version: u8,
    pub packages: BTreeMap<String, String>,
    pub file_roots: Vec<String>,
    pub reserved: Vec<String>,
}

pub fn catalogue() -> Catalogue {
    serde_json::from_str(CATALOGUE).expect("the compiled profile catalogue is valid")
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    schema_version: u8,
    name: String,
    packages: Vec<String>,
    files: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    source: String,
    target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StagedFile {
    pub target: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Canonical<'a> {
    schema_version: u8,
    name: &'a str,
    packages: &'a [String],
    files: &'a [StagedFile],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Staged {
    pub schema_version: u8,
    pub name: String,
    pub packages: Vec<String>,
    pub files: Vec<StagedFile>,
    pub content_sha256: String,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: &'static str,
    pub field: &'static str,
    pub entry: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub valid: bool,
    pub staged: bool,
    pub profile: Option<Staged>,
    pub problems: Vec<Problem>,
}

/// A validated profile: the normalized manifest plus the exact validated bytes.
pub struct Validated {
    pub profile: Staged,
    contents: BTreeMap<String, Vec<u8>>,
}

fn problem(code: &'static str, field: &'static str, entry: Option<usize>) -> Problem {
    Problem { code, field, entry }
}

/// Home- or source-relative path: conservative characters, no empty, `.`,
/// `..` or `.git` component, no leading slash.
pub fn valid_path(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_PATH
        && value.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part != ".git"
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        })
}

pub fn valid_name(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 40
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn valid_revision(value: &str) -> bool {
    (7..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn under(target: &str, root: &str) -> bool {
    if root.ends_with('/') {
        target.len() > root.len() && target.starts_with(root)
    } else {
        target == root
    }
}

/// Reserved paths win over allowed roots.
pub fn target_allowed(target: &str, catalogue: &Catalogue) -> Result<(), &'static str> {
    let reserved = catalogue
        .reserved
        .iter()
        .any(|root| under(target, root) || target == root.trim_end_matches('/'));
    if reserved {
        Err("E_PROFILE_TARGET_RESERVED")
    } else if catalogue.file_roots.iter().any(|root| under(target, root)) {
        Ok(())
    } else {
        Err("E_PROFILE_TARGET_NOT_ALLOWED")
    }
}

pub(crate) fn open_at(directory: RawFd, name: &str, want_directory: bool) -> io::Result<File> {
    let name = CString::new(name).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut flags = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK;
    if want_directory {
        flags |= libc::O_DIRECTORY;
    }
    // SAFETY: a valid directory descriptor and a NUL-terminated name.
    let fd = unsafe { libc::openat(directory, name.as_ptr(), flags) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a new descriptor that nothing else owns.
    Ok(File::from(unsafe { OwnedFd::from_raw_fd(fd) }))
}

/// Open a directory the caller named. Its ancestors are the caller's choice;
/// only paths inside the profile are walked without following symlinks.
pub(crate) fn open_root(path: &Path) -> Option<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_CLOEXEC)
        .open(path)
        .ok()?;
    file.metadata().ok()?.is_dir().then_some(file)
}

pub(crate) enum Loaded {
    Bytes(Vec<u8>),
    Missing,
    Unsafe,
    TooLarge,
    Executable,
}

/// Where a profile is read from: an opened directory, or a commit in the sync
/// cache (`sync.rs`). Paths passed to `read` have already been validated.
pub(crate) trait Source {
    fn read(&self, path: &str, limit: u64, refuse_executable: bool) -> Loaded;
}

impl Source for File {
    fn read(&self, path: &str, limit: u64, refuse_executable: bool) -> Loaded {
        read_relative(self, path, limit, refuse_executable)
    }
}

/// Walk a validated relative path from the root without following symlinks
/// and read one regular, single-link, non-executable file within a limit.
fn read_relative(root: &File, path: &str, limit: u64, refuse_executable: bool) -> Loaded {
    let parts: Vec<&str> = path.split('/').collect();
    let mut directory: Option<File> = None;
    for part in &parts[..parts.len() - 1] {
        let parent = directory.as_ref().unwrap_or(root).as_raw_fd();
        match open_at(parent, part, true) {
            Ok(next) => directory = Some(next),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
            Err(_) => return Loaded::Unsafe,
        }
    }
    let parent = directory.as_ref().unwrap_or(root).as_raw_fd();
    let file = match open_at(parent, parts[parts.len() - 1], false) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
        Err(_) => return Loaded::Unsafe,
    };
    let Ok(metadata) = file.metadata() else {
        return Loaded::Unsafe;
    };
    if !metadata.is_file() || metadata.nlink() != 1 {
        return Loaded::Unsafe;
    }
    if refuse_executable && metadata.mode() & 0o7111 != 0 {
        return Loaded::Executable;
    }
    if metadata.len() > limit {
        return Loaded::TooLarge;
    }
    let mut bytes = Vec::new();
    if file.take(limit + 1).read_to_end(&mut bytes).is_err() {
        return Loaded::Unsafe;
    }
    if bytes.len() as u64 > limit {
        return Loaded::TooLarge;
    }
    Loaded::Bytes(bytes)
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn sha(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn content_sha256(name: &str, packages: &[String], files: &[StagedFile]) -> String {
    let canonical = Canonical {
        schema_version: 1,
        name,
        packages,
        files,
    };
    sha(&serde_json::to_vec(&canonical).expect("serializable canonical profile"))
}

/// Validate a profile source. Problems name a field and an entry index, never
/// path text from the source.
pub fn validate(source: &Path, revision: Option<&str>) -> Result<Validated, Vec<Problem>> {
    let Some(root) = open_root(source) else {
        return Err(vec![problem("E_PROFILE_SOURCE_UNSAFE", "manifest", None)]);
    };
    validate_from(&root, revision)
}

pub(crate) fn validate_from(
    source: &impl Source,
    revision: Option<&str>,
) -> Result<Validated, Vec<Problem>> {
    let catalogue = catalogue();
    let bytes = match source.read(MANIFEST, MANIFEST_LIMIT, false) {
        Loaded::Bytes(bytes) => bytes,
        Loaded::Missing => {
            return Err(vec![problem(
                "E_PROFILE_MANIFEST_MISSING",
                "manifest",
                None,
            )]);
        }
        Loaded::TooLarge => return Err(vec![problem("E_PROFILE_TOO_LARGE", "manifest", None)]),
        Loaded::Unsafe | Loaded::Executable => {
            return Err(vec![problem("E_PROFILE_SOURCE_UNSAFE", "manifest", None)]);
        }
    };
    let Ok(manifest) = serde_json::from_slice::<Manifest>(&bytes) else {
        return Err(vec![problem(
            "E_PROFILE_MANIFEST_INVALID",
            "manifest",
            None,
        )]);
    };
    if manifest.schema_version != 1 {
        return Err(vec![problem(
            "E_PROFILE_SCHEMA_UNSUPPORTED",
            "manifest",
            None,
        )]);
    }
    let mut problems = Vec::new();
    if !valid_name(&manifest.name) {
        problems.push(problem("E_PROFILE_NAME_INVALID", "name", None));
    }
    if manifest.packages.len() > MAX_PACKAGES {
        problems.push(problem("E_PROFILE_TOO_MANY", "packages", None));
    }
    let mut seen = BTreeSet::new();
    for (index, package) in manifest.packages.iter().enumerate() {
        if !catalogue.packages.contains_key(package) {
            problems.push(problem(
                "E_PROFILE_PACKAGE_UNKNOWN",
                "packages",
                Some(index),
            ));
        } else if !seen.insert(package.clone()) {
            problems.push(problem(
                "E_PROFILE_PACKAGE_DUPLICATE",
                "packages",
                Some(index),
            ));
        }
    }
    if manifest.files.len() > MAX_FILES {
        problems.push(problem("E_PROFILE_TOO_MANY", "files", None));
    }
    let mut files = Vec::new();
    let mut contents = BTreeMap::new();
    let mut targets: Vec<&str> = Vec::new();
    let mut total = 0u64;
    for (index, entry) in manifest.files.iter().enumerate().take(MAX_FILES) {
        let entry_problems = problems.len();
        if !valid_path(&entry.source) {
            problems.push(problem("E_PROFILE_SOURCE_PATH", "files", Some(index)));
        }
        if !valid_path(&entry.target) {
            problems.push(problem("E_PROFILE_TARGET_PATH", "files", Some(index)));
        } else if let Err(code) = target_allowed(&entry.target, &catalogue) {
            problems.push(problem(code, "files", Some(index)));
        } else {
            if targets.contains(&entry.target.as_str()) {
                problems.push(problem("E_PROFILE_TARGET_DUPLICATE", "files", Some(index)));
            } else if targets.iter().any(|earlier| {
                entry.target.starts_with(&format!("{earlier}/"))
                    || earlier.starts_with(&format!("{}/", entry.target))
            }) {
                problems.push(problem("E_PROFILE_TARGET_NESTED", "files", Some(index)));
            }
            targets.push(&entry.target);
        }
        if problems.len() != entry_problems {
            continue;
        }
        let bytes = match source.read(&entry.source, FILE_LIMIT, true) {
            Loaded::Bytes(bytes) => bytes,
            Loaded::Missing => {
                problems.push(problem("E_PROFILE_SOURCE_MISSING", "files", Some(index)));
                continue;
            }
            Loaded::Unsafe => {
                problems.push(problem("E_PROFILE_SOURCE_UNSAFE", "files", Some(index)));
                continue;
            }
            Loaded::Executable => {
                problems.push(problem("E_PROFILE_SOURCE_EXECUTABLE", "files", Some(index)));
                continue;
            }
            Loaded::TooLarge => {
                problems.push(problem("E_PROFILE_TOO_LARGE", "files", Some(index)));
                continue;
            }
        };
        if contains(&bytes, b"PRIVATE KEY-----") || contains(&bytes, b"PRIVATE KEY BLOCK-----") {
            problems.push(problem("E_PROFILE_SECRET", "files", Some(index)));
            continue;
        }
        total += bytes.len() as u64;
        let digest = sha(&bytes);
        files.push(StagedFile {
            target: entry.target.clone(),
            sha256: digest.clone(),
            bytes: bytes.len() as u64,
        });
        contents.insert(digest, bytes);
    }
    if total > TOTAL_LIMIT {
        problems.push(problem("E_PROFILE_TOO_LARGE", "files", None));
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut packages = manifest.packages;
    packages.sort();
    files.sort_by(|a, b| a.target.cmp(&b.target));
    let content = content_sha256(&manifest.name, &packages, &files);
    Ok(Validated {
        profile: Staged {
            schema_version: 1,
            name: manifest.name,
            packages,
            files,
            content_sha256: content,
            revision: revision.map(str::to_owned),
        },
        contents,
    })
}

fn destination_error() -> Error {
    Error::new(
        8,
        "E_PROFILE_DESTINATION",
        "The stage destination must not exist and its parent must be an existing directory.",
    )
}

fn io_error(_: io::Error) -> Error {
    Error::new(9, "E_PROFILE_IO", "The profile stage could not be written.")
}

pub fn invalid_profile() -> Error {
    Error::new(
        5,
        "E_PROFILE_INVALID",
        "The profile was refused; see the problem list. Nothing was staged.",
    )
}

/// Write a new stage directory. The destination must not exist; a private
/// sibling is filled first and renamed into place, and removed on failure.
pub fn stage(validated: &Validated, destination: &Path) -> Result<(), Error> {
    let name = destination
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| valid_path(name))
        .ok_or_else(destination_error)?;
    let parent = match destination.parent() {
        Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
        Some(parent) => parent,
        None => return Err(destination_error()),
    };
    if open_root(parent).is_none() || fs::symlink_metadata(destination).is_ok() {
        return Err(destination_error());
    }
    let staging = parent.join(format!(".{name}.staging-{}", std::process::id()));
    let result = write_stage(validated, &staging).and_then(|()| {
        if fs::symlink_metadata(destination).is_ok() {
            return Err(destination_error());
        }
        fs::rename(&staging, destination).map_err(io_error)
    });
    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(io_error)?;
    file.write_all(bytes).map_err(io_error)?;
    file.sync_all().map_err(io_error)
}

fn write_stage(validated: &Validated, staging: &Path) -> Result<(), Error> {
    let mut builder = fs::DirBuilder::new();
    builder.mode(0o755);
    builder.create(staging).map_err(|_| destination_error())?;
    builder.create(staging.join("files")).map_err(io_error)?;
    for (digest, bytes) in &validated.contents {
        write_file(&staging.join("files").join(digest), bytes)?;
    }
    let mut manifest = serde_json::to_vec_pretty(&validated.profile).expect("serializable stage");
    manifest.push(b'\n');
    write_file(&staging.join("manifest.json"), &manifest)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Binding {
    pub schema_version: u8,
    pub user: String,
    pub name: String,
    pub content_sha256: String,
    pub revision: Option<String>,
    pub packages: Vec<String>,
    pub excluded_packages: Vec<String>,
    pub targets: Vec<String>,
}

impl Binding {
    fn valid(&self) -> bool {
        self.schema_version == 1
            && valid_user(&self.user)
            && valid_name(&self.name)
            && self.content_sha256.len() == 64
            && self
                .content_sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            && self.revision.as_deref().is_none_or(valid_revision)
            && self
                .packages
                .iter()
                .chain(&self.excluded_packages)
                .all(|p| valid_name(p))
            && self.targets.iter().all(|t| valid_path(t))
    }
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub bound: bool,
    pub binding: Option<Binding>,
}

pub fn valid_user(value: &str) -> bool {
    let bytes = value.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 32
        && (bytes[0].is_ascii_lowercase() || bytes[0] == b'_')
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

pub(crate) fn current_user() -> Option<String> {
    // SAFETY: getpwuid returns a pointer into static storage or null.
    let entry = unsafe { libc::getpwuid(libc::geteuid()) };
    if entry.is_null() {
        return None;
    }
    // SAFETY: pw_name is a NUL-terminated string owned by the C library.
    let name = unsafe { std::ffi::CStr::from_ptr((*entry).pw_name) };
    name.to_str()
        .ok()
        .filter(|n| valid_user(n))
        .map(str::to_owned)
}

fn binding_error() -> Error {
    Error::new(
        5,
        "E_PROFILE_BINDING",
        "The profile binding record is unreadable or invalid.",
    )
}

/// Read the current user's binding record written by the NixOS adapter. The
/// directory is administrator-owned `/etc`, whose entries are store links.
pub fn status(directory: &Path) -> Result<Status, Error> {
    let user = current_user().ok_or_else(binding_error)?;
    let path = directory.join(format!("{user}.json"));
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Status {
                bound: false,
                binding: None,
            });
        }
        Err(_) => return Err(binding_error()),
    };
    let mut bytes = Vec::new();
    file.take(MANIFEST_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| binding_error())?;
    if bytes.len() as u64 > MANIFEST_LIMIT {
        return Err(binding_error());
    }
    let binding: Binding = serde_json::from_slice(&bytes).map_err(|_| binding_error())?;
    if !binding.valid() || binding.user != user {
        return Err(binding_error());
    }
    Ok(Status {
        bound: true,
        binding: Some(binding),
    })
}

pub enum Outcome {
    Report(Report),
    Status(Status),
}

pub(crate) fn bindings_directory() -> PathBuf {
    // Test-only override; the record is read-only data either way.
    std::env::var_os("KIRIOS_PROFILE_BINDINGS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(BINDINGS))
}

/// `check SOURCE`, `stage SOURCE DEST [--revision REV]`, `status`; `--json`
/// is handled by the caller. An invalid profile returns its report with an
/// error so the caller can print both.
pub fn command(args: &[String]) -> Result<(Outcome, Option<Error>), Error> {
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    match args.as_slice() {
        ["status"] => Ok((Outcome::Status(status(&bindings_directory())?), None)),
        ["check", source] => Ok(report(validate(Path::new(source), None))),
        ["stage", source, destination] => stage_command(source, destination, None),
        ["stage", source, destination, "--revision", revision]
        | ["stage", source, "--revision", revision, destination] => {
            if !valid_revision(revision) {
                return Err(invalid_arguments());
            }
            stage_command(source, destination, Some(revision))
        }
        _ => Err(invalid_arguments()),
    }
}

fn stage_command(
    source: &str,
    destination: &str,
    revision: Option<&str>,
) -> Result<(Outcome, Option<Error>), Error> {
    match validate(Path::new(source), revision) {
        Ok(validated) => {
            stage(&validated, Path::new(destination))?;
            Ok((
                Outcome::Report(Report {
                    valid: true,
                    staged: true,
                    profile: Some(validated.profile),
                    problems: Vec::new(),
                }),
                None,
            ))
        }
        Err(problems) => Ok(report(Err(problems))),
    }
}

fn report(result: Result<Validated, Vec<Problem>>) -> (Outcome, Option<Error>) {
    match result {
        Ok(validated) => (
            Outcome::Report(Report {
                valid: true,
                staged: false,
                profile: Some(validated.profile),
                problems: Vec::new(),
            }),
            None,
        ),
        Err(problems) => (
            Outcome::Report(Report {
                valid: false,
                staged: false,
                profile: None,
                problems,
            }),
            Some(invalid_profile()),
        ),
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
