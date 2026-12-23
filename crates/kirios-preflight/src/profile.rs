//! Restricted personal profiles (ADR 0026). A profile source is untrusted: it
//! is read only through `kirios-profile.json` and the regular files that it
//! names, walked component by component without following symlinks. A stage
//! holds the normalized manifest and content-addressed copies of exactly the
//! bytes that were validated. Nothing from the source is executed or evaluated.
//! A profile may add to itself on named hosts, and a private profile may be
//! laid over a shared one (ADR 0029); the stage holds only the result.
use crate::{Error, invalid_arguments, secrets};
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
const MAX_HOSTS: usize = 16;
const MAX_SECRETS: usize = 32;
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
    #[serde(default)]
    secrets: Vec<SecretEntry>,
    #[serde(default)]
    hosts: Vec<Overlay>,
}

/// What a profile adds, or replaces by target, on one named host.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Overlay {
    name: String,
    #[serde(default)]
    packages: Vec<String>,
    #[serde(default)]
    files: Vec<Entry>,
    #[serde(default)]
    secrets: Vec<SecretEntry>,
}

/// An age file in the source, unlocked under this name (`secrets.rs`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SecretEntry {
    name: String,
    source: String,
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
    /// Of the private profile laid over the shared one, if any.
    pub private_revision: Option<String>,
    /// Set when the profile distinguishes hosts; the stage is for this one.
    pub host: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LayerName {
    Shared,
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: &'static str,
    /// The connected profile it is in; none for a plain directory.
    pub layer: Option<LayerName>,
    /// Index into `hosts`; none for the common part.
    pub host: Option<usize>,
    pub field: &'static str,
    pub entry: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub valid: bool,
    pub staged: bool,
    pub profile: Option<Staged>,
    /// Names only. Secrets are not part of a stage.
    pub secrets: Vec<String>,
    pub problems: Vec<Problem>,
}

/// A validated profile: the normalized manifest plus the exact validated bytes.
pub struct Validated {
    pub profile: Staged,
    /// Where each target's content comes from.
    pub(crate) origins: BTreeMap<String, LayerName>,
    contents: BTreeMap<String, Vec<u8>>,
    pub(crate) secrets: Vec<Secret>,
}

impl Validated {
    pub(crate) fn secret_names(&self) -> Vec<String> {
        self.secrets.iter().map(|s| s.name.clone()).collect()
    }
}

/// One secret, still encrypted.
#[derive(Clone)]
pub struct Secret {
    pub(crate) name: String,
    pub(crate) layer: LayerName,
    pub(crate) sha256: String,
    pub(crate) encrypted: Vec<u8>,
}

/// The common part of a profile, or one host's additions.
#[derive(Default)]
struct Section {
    packages: Vec<String>,
    files: Vec<StagedFile>,
    secrets: Vec<Secret>,
}

/// One profile source, validated in full, for every host it names.
pub(crate) struct Layer {
    layer: LayerName,
    name: String,
    revision: Option<String>,
    common: Section,
    hosts: Vec<(String, Section)>,
    contents: BTreeMap<String, Vec<u8>>,
}

impl Layer {
    pub(crate) fn names_host(&self, host: Option<&str>) -> bool {
        self.hosts
            .iter()
            .any(|(name, _)| Some(name.as_str()) == host)
    }
}

fn problem(code: &'static str, field: &'static str, entry: Option<usize>) -> Problem {
    Problem {
        code,
        layer: None,
        host: None,
        field,
        entry,
    }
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

/// A lowercase host name without a domain.
pub fn valid_host(value: &str) -> bool {
    value.len() <= 63
        && !value.is_empty()
        && !value.starts_with('-')
        && !value.ends_with('-')
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// This machine's name, as `networking.hostName` sets it.
pub(crate) fn current_host() -> Option<String> {
    let mut buffer = [0u8; 256];
    // SAFETY: a valid buffer and its length.
    if unsafe { libc::gethostname(buffer.as_mut_ptr().cast(), buffer.len()) } != 0 {
        return None;
    }
    let name = std::ffi::CStr::from_bytes_until_nul(&buffer).ok()?;
    let name = name.to_str().ok()?.split('.').next()?.to_ascii_lowercase();
    valid_host(&name).then_some(name)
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

/// Validate a profile source for one host. Problems name a field and an entry
/// index, never path text from the source.
pub fn validate(
    source: &Path,
    revision: Option<&str>,
    host: Option<&str>,
) -> Result<Validated, Vec<Problem>> {
    let Some(root) = open_root(source) else {
        return Err(vec![problem("E_PROFILE_SOURCE_UNSAFE", "manifest", None)]);
    };
    let layer = read_layer(&root, LayerName::Shared, revision)?;
    compose(&[layer], host)
}

/// Read and validate everything a profile holds, including the parts for other
/// hosts, so a mistake shows on every machine.
pub(crate) fn read_layer(
    source: &impl Source,
    layer: LayerName,
    revision: Option<&str>,
) -> Result<Layer, Vec<Problem>> {
    let refuse = |code| Err(vec![problem(code, "manifest", None)]);
    let bytes = match source.read(MANIFEST, MANIFEST_LIMIT, false) {
        Loaded::Bytes(bytes) => bytes,
        Loaded::Missing => return refuse("E_PROFILE_MANIFEST_MISSING"),
        Loaded::TooLarge => return refuse("E_PROFILE_TOO_LARGE"),
        Loaded::Unsafe | Loaded::Executable => return refuse("E_PROFILE_SOURCE_UNSAFE"),
    };
    let Ok(manifest) = serde_json::from_slice::<Manifest>(&bytes) else {
        return refuse("E_PROFILE_MANIFEST_INVALID");
    };
    if manifest.schema_version != 1 {
        return refuse("E_PROFILE_SCHEMA_UNSUPPORTED");
    }
    let mut reader = Reader {
        source,
        layer,
        catalogue: catalogue(),
        contents: BTreeMap::new(),
        total: 0,
        problems: Vec::new(),
    };
    if !valid_name(&manifest.name) {
        reader
            .problems
            .push(problem("E_PROFILE_NAME_INVALID", "name", None));
    }
    let targets: Vec<&str> = manifest.files.iter().map(|f| f.target.as_str()).collect();
    let common = reader.section(&manifest.packages, &manifest.files, &manifest.secrets, &[]);
    if manifest.hosts.len() > MAX_HOSTS {
        reader
            .problems
            .push(problem("E_PROFILE_TOO_MANY", "hosts", None));
    }
    let mut hosts: Vec<(String, Section)> = Vec::new();
    for (index, overlay) in manifest.hosts.iter().enumerate().take(MAX_HOSTS) {
        if !valid_host(&overlay.name) {
            reader
                .problems
                .push(problem("E_PROFILE_HOST_INVALID", "hosts", Some(index)));
        } else if hosts.iter().any(|(name, _)| name == &overlay.name) {
            reader
                .problems
                .push(problem("E_PROFILE_HOST_DUPLICATE", "hosts", Some(index)));
        }
        let first = reader.problems.len();
        let section = reader.section(
            &overlay.packages,
            &overlay.files,
            &overlay.secrets,
            &targets,
        );
        for problem in &mut reader.problems[first..] {
            problem.host = Some(index);
        }
        hosts.push((overlay.name.clone(), section));
    }
    if reader.total > TOTAL_LIMIT {
        reader
            .problems
            .push(problem("E_PROFILE_TOO_LARGE", "files", None));
    }
    if !reader.problems.is_empty() {
        return Err(reader.problems);
    }
    Ok(Layer {
        layer,
        name: manifest.name,
        revision: revision.map(str::to_owned),
        common,
        hosts,
        contents: reader.contents,
    })
}

fn nested(a: &str, b: &str) -> bool {
    a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
}

struct Reader<'a, S: Source> {
    source: &'a S,
    layer: LayerName,
    catalogue: Catalogue,
    contents: BTreeMap<String, Vec<u8>>,
    total: u64,
    problems: Vec<Problem>,
}

impl<S: Source> Reader<'_, S> {
    /// `common` holds the targets this section is laid over: it may replace
    /// one, but not turn one into a directory or the reverse.
    fn section(
        &mut self,
        packages: &[String],
        entries: &[Entry],
        secrets: &[SecretEntry],
        common: &[&str],
    ) -> Section {
        if packages.len() > MAX_PACKAGES {
            self.problems
                .push(problem("E_PROFILE_TOO_MANY", "packages", None));
        }
        let mut seen = BTreeSet::new();
        for (index, package) in packages.iter().enumerate() {
            let code = if !self.catalogue.packages.contains_key(package) {
                "E_PROFILE_PACKAGE_UNKNOWN"
            } else if !seen.insert(package) {
                "E_PROFILE_PACKAGE_DUPLICATE"
            } else {
                continue;
            };
            self.problems.push(problem(code, "packages", Some(index)));
        }
        if entries.len() > MAX_FILES {
            self.problems
                .push(problem("E_PROFILE_TOO_MANY", "files", None));
        }
        let mut files = Vec::new();
        let mut targets: Vec<&str> = Vec::new();
        for (index, entry) in entries.iter().enumerate().take(MAX_FILES) {
            let before = self.problems.len();
            let mut refuse = |code| self.problems.push(problem(code, "files", Some(index)));
            if !valid_path(&entry.source) {
                refuse("E_PROFILE_SOURCE_PATH");
            }
            if !valid_path(&entry.target) {
                refuse("E_PROFILE_TARGET_PATH");
            } else if let Err(code) = target_allowed(&entry.target, &self.catalogue) {
                refuse(code);
            } else {
                if targets.contains(&entry.target.as_str()) {
                    refuse("E_PROFILE_TARGET_DUPLICATE");
                } else if targets
                    .iter()
                    .chain(common)
                    .any(|t| nested(&entry.target, t))
                {
                    refuse("E_PROFILE_TARGET_NESTED");
                }
                targets.push(&entry.target);
            }
            // Past the total the profile is refused anyway; stop reading it.
            if self.problems.len() != before || self.total > TOTAL_LIMIT {
                continue;
            }
            match self.file(&entry.source) {
                Ok(bytes) => {
                    let sha256 = sha(&bytes);
                    files.push(StagedFile {
                        target: entry.target.clone(),
                        sha256: sha256.clone(),
                        bytes: bytes.len() as u64,
                    });
                    self.contents.insert(sha256, bytes);
                }
                Err(code) => self.problems.push(problem(code, "files", Some(index))),
            }
        }
        Section {
            packages: packages.to_vec(),
            files,
            secrets: self.secrets(secrets),
        }
    }

    fn secrets(&mut self, entries: &[SecretEntry]) -> Vec<Secret> {
        if entries.len() > MAX_SECRETS {
            self.problems
                .push(problem("E_PROFILE_TOO_MANY", "secrets", None));
        }
        let mut result: Vec<Secret> = Vec::new();
        for (index, entry) in entries.iter().enumerate().take(MAX_SECRETS) {
            let checked = if !valid_name(&entry.name) {
                Err("E_PROFILE_SECRET_NAME")
            } else if entries[..index].iter().any(|e| e.name == entry.name) {
                Err("E_PROFILE_SECRET_DUPLICATE")
            } else if !valid_path(&entry.source) {
                Err("E_PROFILE_SOURCE_PATH")
            } else if self.total > TOTAL_LIMIT {
                continue;
            } else {
                self.load(&entry.source, secrets::CIPHER_LIMIT)
                    .and_then(|bytes| {
                        secrets::encrypted(&bytes)
                            .then_some(bytes)
                            .ok_or("E_PROFILE_SECRET_PLAINTEXT")
                    })
            };
            match checked {
                Ok(encrypted) => result.push(Secret {
                    name: entry.name.clone(),
                    layer: self.layer,
                    sha256: sha(&encrypted),
                    encrypted,
                }),
                Err(code) => self.problems.push(problem(code, "secrets", Some(index))),
            }
        }
        result
    }

    fn load(&mut self, path: &str, limit: u64) -> Result<Vec<u8>, &'static str> {
        let bytes = match self.source.read(path, limit, true) {
            Loaded::Bytes(bytes) => bytes,
            Loaded::Missing => return Err("E_PROFILE_SOURCE_MISSING"),
            Loaded::Unsafe => return Err("E_PROFILE_SOURCE_UNSAFE"),
            Loaded::Executable => return Err("E_PROFILE_SOURCE_EXECUTABLE"),
            Loaded::TooLarge => return Err("E_PROFILE_TOO_LARGE"),
        };
        self.total += bytes.len() as u64;
        Ok(bytes)
    }

    fn file(&mut self, path: &str) -> Result<Vec<u8>, &'static str> {
        let bytes = self.load(path, FILE_LIMIT)?;
        let markers: [&[u8]; 3] = [
            b"PRIVATE KEY-----",
            b"PRIVATE KEY BLOCK-----",
            b"AGE-SECRET-KEY-",
        ];
        if markers.iter().any(|marker| contains(&bytes, marker)) {
            return Err("E_PROFILE_SECRET");
        }
        Ok(bytes)
    }
}

/// Lay the profiles over each other in order, each followed by its additions
/// for this host. Packages add up; a later file replaces an earlier one with
/// the same target. The first profile names the result.
pub(crate) fn compose(layers: &[Layer], host: Option<&str>) -> Result<Validated, Vec<Problem>> {
    let refuse = |code, layer: &Layer, field| {
        Err(vec![Problem {
            layer: (layers.len() > 1).then_some(layer.layer),
            ..problem(code, field, None)
        }])
    };
    let first = layers.first().expect("at least one profile");
    let mut packages = BTreeSet::new();
    let mut files: BTreeMap<&str, (&StagedFile, &Layer)> = BTreeMap::new();
    let mut secrets: BTreeMap<&str, &Secret> = BTreeMap::new();
    let distinguishes_hosts = layers.iter().find(|layer| !layer.hosts.is_empty());
    if let (Some(layer), None) = (distinguishes_hosts, host) {
        return refuse("E_PROFILE_HOST_UNKNOWN", layer, "hosts");
    }
    for layer in layers {
        let own = layer
            .hosts
            .iter()
            .filter(|(name, _)| Some(name.as_str()) == host)
            .map(|(_, section)| section);
        for section in std::iter::once(&layer.common).chain(own) {
            packages.extend(section.packages.iter().cloned());
            for file in &section.files {
                if files.keys().any(|target| nested(target, &file.target)) {
                    return refuse("E_PROFILE_TARGET_NESTED", layer, "files");
                }
                files.insert(&file.target, (file, layer));
            }
            secrets.extend(section.secrets.iter().map(|s| (s.name.as_str(), s)));
        }
        if secrets.len() > MAX_SECRETS {
            return refuse("E_PROFILE_TOO_MANY", layer, "secrets");
        }
        if packages.len() > MAX_PACKAGES {
            return refuse("E_PROFILE_TOO_MANY", layer, "packages");
        }
        if files.len() > MAX_FILES {
            return refuse("E_PROFILE_TOO_MANY", layer, "files");
        }
        if files.values().map(|(file, _)| file.bytes).sum::<u64>() > TOTAL_LIMIT {
            return refuse("E_PROFILE_TOO_LARGE", layer, "files");
        }
    }
    let packages: Vec<String> = packages.into_iter().collect();
    let staged: Vec<StagedFile> = files.values().map(|(file, _)| (*file).clone()).collect();
    Ok(Validated {
        secrets: secrets.into_values().cloned().collect(),
        origins: files
            .iter()
            .map(|(target, (_, layer))| ((*target).to_owned(), layer.layer))
            .collect(),
        contents: files
            .values()
            .map(|(file, layer)| (file.sha256.clone(), layer.contents[&file.sha256].clone()))
            .collect(),
        profile: Staged {
            schema_version: 1,
            name: first.name.clone(),
            content_sha256: content_sha256(&first.name, &packages, &staged),
            packages,
            files: staged,
            revision: first.revision.clone(),
            private_revision: layers
                .iter()
                .find(|layer| layer.layer == LayerName::Private)
                .and_then(|layer| layer.revision.clone()),
            host: distinguishes_hosts.and(host).map(str::to_owned),
        },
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
    // Other local users get no early look at a private profile. Once bound, its
    // files are in the world-readable store like any other.
    builder.mode(if validated.profile.private_revision.is_some() {
        0o700
    } else {
        0o755
    });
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
    pub private_revision: Option<String>,
    pub host: Option<String>,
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
            && self.private_revision.as_deref().is_none_or(valid_revision)
            && self.host.as_deref().is_none_or(valid_host)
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

/// Split arguments into positional ones and the named options, each given at
/// most once. An option is `--name VALUE`.
pub(crate) fn options<'a, const N: usize>(
    args: &[&'a str],
    names: [&str; N],
) -> Result<(Vec<&'a str>, [Option<&'a str>; N]), Error> {
    let mut positional = Vec::new();
    let mut values = [None; N];
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if let Some(index) = names.iter().position(|name| name == arg) {
            let value = args.next().ok_or_else(invalid_arguments)?;
            if values[index].replace(*value).is_some() {
                return Err(invalid_arguments());
            }
        } else if arg.starts_with('-') {
            return Err(invalid_arguments());
        } else {
            positional.push(*arg);
        }
    }
    Ok((positional, values))
}

/// `check SOURCE [--host NAME]`, `stage SOURCE DEST [--revision REV]
/// [--host NAME]`, `status`; `--json` is handled by the caller. The host is
/// this machine unless named. An invalid profile returns its report with an
/// error so the caller can print both.
pub fn command(args: &[String]) -> Result<(Outcome, Option<Error>), Error> {
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    let (positional, [revision, host]) = options(&args, ["--revision", "--host"])?;
    if revision.is_some_and(|r| !valid_revision(r)) || host.is_some_and(|h| !valid_host(h)) {
        return Err(invalid_arguments());
    }
    let named = host.is_some();
    let host = host.map(str::to_owned).or_else(current_host);
    match positional.as_slice() {
        ["status"] if revision.is_none() && !named => {
            Ok((Outcome::Status(status(&bindings_directory())?), None))
        }
        ["check", source] if revision.is_none() => {
            Ok(report(validate(Path::new(source), None, host.as_deref())))
        }
        ["stage", source, destination] => {
            stage_command(source, destination, revision, host.as_deref())
        }
        _ => Err(invalid_arguments()),
    }
}

fn stage_command(
    source: &str,
    destination: &str,
    revision: Option<&str>,
    host: Option<&str>,
) -> Result<(Outcome, Option<Error>), Error> {
    match validate(Path::new(source), revision, host) {
        Ok(validated) => {
            stage(&validated, Path::new(destination))?;
            Ok((
                Outcome::Report(Report {
                    valid: true,
                    staged: true,
                    secrets: validated.secret_names(),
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
                secrets: validated.secret_names(),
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
                secrets: Vec::new(),
                problems,
            }),
            Some(invalid_profile()),
        ),
    }
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
