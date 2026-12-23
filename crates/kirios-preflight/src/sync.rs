//! Git-backed profile sync (ADR 0028). The remote is untrusted. It is fetched
//! into a bare repository that is never checked out, and the profile is read
//! from one commit's objects by the same validator as `kirictl profile`. No
//! command here changes a file in the user's home outside KiriOS's own state;
//! conflicting files are copied to private backups, never moved.
//!
//! A second, private repository can be laid over the first (ADR 0029). They
//! are separate connections with separate caches, always fetched together.
use crate::profile::{self, Binding, LayerName, Loaded, Problem, Source, Staged};
use crate::tasks::{stamp, valid_stamp};
use crate::{Error, FileLock, invalid_arguments};
use serde::{Deserialize, Serialize};
use std::ffi::{CString, OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const STATE_LIMIT: u64 = 16 * 1024;
const BACKUP_LIMIT: u64 = 16 * 1024 * 1024;
const RECORD_LIMIT: u64 = 256 * 1024;
const FETCH_LIMIT: libc::rlim_t = 256 * 1024 * 1024;
const FETCH_SECONDS: &str = "300s";
const LOCAL_SECONDS: &str = "30s";
const INCOMING: &str = "refs/kirios/incoming";

fn state_error() -> Error {
    Error::new(
        5,
        "E_SYNC_STATE",
        "The saved sync state is invalid or uses an unsupported schema; it was preserved.",
    )
}
fn unsafe_path() -> Error {
    Error::new(
        8,
        "E_SYNC_UNSAFE",
        "Sync requires a normal user and an owned state directory that others cannot write.",
    )
}
fn io_error(_: io::Error) -> Error {
    Error::new(
        9,
        "E_SYNC_IO",
        "Sync state could not be accessed; check space, ownership and permissions.",
    )
}
fn unconfigured() -> Error {
    Error::new(
        5,
        "E_SYNC_UNCONFIGURED",
        "No profile repository is connected; use kirictl sync init URL.",
    )
}
fn fetch_error() -> Error {
    Error::new(
        6,
        "E_SYNC_FETCH",
        "The repository could not be fetched. Check the address, branch, network and sign-in; an SSH host must already be trusted and its key unlocked in the agent.",
    )
}
fn repository_error() -> Error {
    Error::new(
        9,
        "E_SYNC_REPOSITORY",
        "The fetched profile repository could not be read.",
    )
}
fn conflict_error() -> Error {
    Error::new(
        5,
        "E_SYNC_CONFLICT",
        "Files in your home are in the way of this profile. Nothing was changed; review the plan and back them up.",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Remote,
    Local,
}

/// Accept `https://host/path`, `ssh://[user@]host/path`, `[user@]host:path`
/// and an absolute local path. Anything that could carry a credential, an
/// option or another transport is refused.
pub fn transport(url: &str) -> Option<Transport> {
    if url.is_empty() || url.len() > 512 || url.chars().any(char::is_control) {
        return None;
    }
    if url.starts_with('/') {
        return Some(Transport::Local);
    }
    let path_ok = |path: &str| {
        !path.is_empty()
            && !path.starts_with('-')
            && path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-~/+%".contains(&b))
    };
    let host_ok = |host: &str| {
        host.starts_with(|c: char| c.is_ascii_alphanumeric())
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
    };
    let port_ok = |port: &str| port.parse::<u16>().is_ok_and(|port| port != 0);
    let address_ok = |address: &str| match address.split_once(':') {
        Some((host, port)) => host_ok(host) && port_ok(port),
        None => host_ok(address),
    };
    let user_ok = |user: &str| {
        user.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            && user
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    let valid = if let Some(rest) = url.strip_prefix("https://") {
        let (address, path) = rest.split_once('/')?;
        address_ok(address) && path_ok(path)
    } else if let Some(rest) = url.strip_prefix("ssh://") {
        let (authority, path) = rest.split_once('/')?;
        let (user, address) = match authority.split_once('@') {
            Some((user, address)) => (Some(user), address),
            None => (None, authority),
        };
        user.is_none_or(user_ok) && address_ok(address) && path_ok(path)
    } else {
        let (authority, path) = url.split_once(':')?;
        let (user, host) = match authority.split_once('@') {
            Some((user, host)) => (Some(user), host),
            None => (None, authority),
        };
        user.is_none_or(user_ok) && host_ok(host) && !path.starts_with("//") && path_ok(path)
    };
    valid.then_some(Transport::Remote)
}

pub fn valid_branch(value: &str) -> bool {
    value.len() <= 100
        && value.split('/').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                && !part.ends_with('.')
                && !part.ends_with(".lock")
                && !part.contains("..")
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
        })
}

fn valid_commit(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && profile::valid_revision(value)
}

/// Run the pinned Git with fixed arguments and no shell. Its diagnostics are
/// discarded because they can repeat remote text. `network` names the allowed
/// transport and keeps the user's own Git configuration, which holds their
/// credential helper; local object reads ignore all configuration.
fn git(
    repository: Option<&Path>,
    network: Option<Transport>,
    arguments: &[&OsStr],
    limit: u64,
) -> Option<(i32, Vec<u8>)> {
    let timeout = option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout");
    let seconds = if network.is_some() {
        FETCH_SECONDS
    } else {
        LOCAL_SECONDS
    };
    let mut command = Command::new(timeout);
    command
        .args(["--foreground", "--signal=TERM", "--kill-after=5s", seconds])
        .arg(option_env!("KIRIOS_GIT").unwrap_or("/usr/bin/git"))
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
            "-c",
            "fetch.fsckObjects=true",
            "-c",
            "fetch.unpackLimit=1",
            "-c",
            "fetch.recurseSubmodules=false",
            "-c",
            "core.bigFileThreshold=16m",
            "-c",
            "credential.interactive=false",
        ])
        .env_clear()
        .env("LC_ALL", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for name in ["HOME", "USER", "LOGNAME", "PATH"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    if let Some(transport) = network {
        for name in [
            "XDG_CONFIG_HOME",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "SSH_AUTH_SOCK",
            "SSL_CERT_FILE",
            "NIX_SSL_CERT_FILE",
            "https_proxy",
            "HTTPS_PROXY",
            "all_proxy",
            "ALL_PROXY",
            "no_proxy",
            "NO_PROXY",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        let ssh = option_env!("KIRIOS_SSH").unwrap_or("/usr/bin/ssh");
        command
            .env(
                "GIT_ALLOW_PROTOCOL",
                match transport {
                    Transport::Remote => "https:ssh",
                    Transport::Local => "file",
                },
            )
            // Never prompts, so an unknown host key is refused, not accepted.
            .env("GIT_SSH_COMMAND", format!("{ssh} -oBatchMode=yes"));
        // SAFETY: setrlimit is async-signal-safe and touches only the child.
        unsafe {
            command.pre_exec(|| {
                let limit = libc::rlimit {
                    rlim_cur: FETCH_LIMIT,
                    rlim_max: FETCH_LIMIT,
                };
                if libc::setrlimit(libc::RLIMIT_FSIZE, &limit) == 0 {
                    Ok(())
                } else {
                    Err(io::Error::last_os_error())
                }
            });
        }
    } else {
        command
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null");
    }
    if let Some(repository) = repository {
        command.arg("--git-dir").arg(repository);
    }
    let mut child = command.args(arguments).spawn().ok()?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .expect("piped output")
        .take(limit + 1)
        .read_to_end(&mut bytes);
    let status = child.wait().ok()?;
    if read.is_err() || bytes.len() as u64 > limit {
        return None;
    }
    Some((status.code()?, bytes))
}

fn os<'a>(arguments: &[&'a str]) -> Vec<&'a OsStr> {
    arguments.iter().map(|a| OsStr::new(*a)).collect()
}

fn git_ok(repository: &Path, arguments: &[&str], limit: u64) -> Option<Vec<u8>> {
    match git(Some(repository), None, &os(arguments), limit)? {
        (0, bytes) => Some(bytes),
        _ => None,
    }
}

/// One commit in the bare repository, read as a profile source.
struct Commit<'a> {
    repository: &'a Path,
    revision: &'a str,
}

impl Source for Commit<'_> {
    fn read(&self, path: &str, limit: u64, refuse_executable: bool) -> Loaded {
        let Some(entry) = git_ok(
            self.repository,
            &[
                "--literal-pathspecs",
                "ls-tree",
                "-z",
                "-l",
                "--full-tree",
                self.revision,
                "--",
                path,
            ],
            4096,
        ) else {
            return Loaded::Unsafe;
        };
        if entry.is_empty() {
            return Loaded::Missing;
        }
        // "MODE TYPE OBJECT SIZE\tPATH\0", exactly one entry for this path.
        let Some((mode, object, size)) = std::str::from_utf8(&entry)
            .ok()
            .and_then(|text| text.strip_suffix('\0'))
            .and_then(|text| text.split_once('\t'))
            .filter(|(_, name)| *name == path)
            .and_then(|(head, _)| {
                let mut fields = head.split_ascii_whitespace();
                let mode = fields.next()?;
                let kind = fields.next()?;
                let object = fields.next().filter(|o| valid_commit(o))?;
                let size: u64 = fields.next()?.parse().ok()?;
                (kind == "blob").then_some((mode, object, size))
            })
        else {
            return Loaded::Unsafe;
        };
        match mode {
            "100644" => (),
            "100755" if !refuse_executable => (),
            "100755" => return Loaded::Executable,
            // Symbolic links and anything unusual.
            _ => return Loaded::Unsafe,
        }
        if size > limit {
            return Loaded::TooLarge;
        }
        match git_ok(self.repository, &["cat-file", "blob", object], limit) {
            Some(bytes) if bytes.len() as u64 == size => Loaded::Bytes(bytes),
            _ => Loaded::Unsafe,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct State {
    schema_version: u8,
    url: String,
    branch: String,
    revision: String,
    fetched_at: String,
}

impl State {
    fn valid(&self) -> bool {
        self.schema_version == 1
            && transport(&self.url).is_some()
            && valid_branch(&self.branch)
            && valid_commit(&self.revision)
            && valid_stamp(&self.fetched_at)
    }
}

const LAYERS: [LayerName; 2] = [LayerName::Shared, LayerName::Private];

/// One connected repository.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub layer: LayerName,
    pub url: String,
    pub branch: String,
    pub revision: String,
    pub fetched_at: String,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub configured: bool,
    /// The shared repository first, then the private one.
    pub layers: Vec<Connection>,
    pub applied: Option<Binding>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Add,
    Update,
    Unchanged,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Local {
    /// Nothing is there.
    Absent,
    /// A link into a Home Manager generation.
    Managed,
    /// The user's own file, already equal to the profile's.
    Identical,
    /// The user's own file or link, different from the profile's.
    Modified,
    /// A directory, special, unreadable or oversized entry, or a parent that
    /// is not a plain directory. It cannot be backed up automatically.
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePlan {
    pub target: String,
    /// Which profile it comes from; none when it is being removed.
    pub layer: Option<LayerName>,
    pub change: Change,
    pub local: Local,
    pub conflict: bool,
    pub backed_up: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct PackagePlan {
    pub add: Vec<String>,
    pub remove: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerPlan {
    pub layer: LayerName,
    pub branch: String,
    pub revision: String,
    pub fetched_at: String,
    /// The profile has additions for this machine.
    pub names_host: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub host: Option<String>,
    pub layers: Vec<LayerPlan>,
    pub valid: bool,
    pub problems: Vec<Problem>,
    pub profile: Option<Staged>,
    pub up_to_date: bool,
    pub packages: PackagePlan,
    pub files: Vec<FilePlan>,
    pub conflicts: usize,
    /// Unlocked with `kirictl secrets`, never applied.
    pub secrets: Vec<SecretPlan>,
}

#[derive(Debug, Serialize)]
pub struct SecretPlan {
    pub name: String,
    pub layer: LayerName,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fetched {
    pub layer: LayerName,
    pub previous_revision: String,
    pub revision: String,
    pub changed: bool,
    /// The previous revision is not an ancestor of the new one.
    pub rewritten: bool,
}

#[derive(Debug, Serialize)]
pub struct Pull {
    pub changed: bool,
    pub layers: Vec<Fetched>,
    pub plan: Plan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    File,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Saved {
    target: String,
    kind: Kind,
    /// Of the file's bytes, or of the link's text.
    sha256: String,
    bytes: u64,
    /// Octal permission bits of a file; the copy itself is private.
    mode: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    schema_version: u8,
    created_at: String,
    /// Of the shared profile.
    revision: String,
    entries: Vec<Saved>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub revision: String,
    pub dry_run: bool,
    pub changed: bool,
    pub directory: Option<PathBuf>,
    pub saved: Vec<Saved>,
    pub blocked: Vec<String>,
}

enum Found {
    Absent,
    Managed(Option<String>),
    File { bytes: Vec<u8>, mode: u32 },
    Link(Vec<u8>),
    Blocked,
}

impl Found {
    fn saved(&self, target: &str) -> Option<Saved> {
        let (kind, content, mode) = match self {
            Found::File { bytes, mode } => (Kind::File, bytes, Some(format!("{mode:04o}"))),
            Found::Link(text) => (Kind::Link, text, None),
            _ => return None,
        };
        Some(Saved {
            target: target.to_owned(),
            kind,
            sha256: profile::sha(content),
            bytes: content.len() as u64,
            mode,
        })
    }
}

fn read_link(directory: &File, name: &str) -> io::Result<Vec<u8>> {
    let name = CString::new(name).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut buffer = vec![0u8; 4096];
    // SAFETY: a valid descriptor, a NUL-terminated name and a sized buffer.
    let length = unsafe {
        libc::readlinkat(
            directory.as_raw_fd(),
            name.as_ptr(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
        )
    };
    if length < 0 {
        return Err(io::Error::last_os_error());
    }
    let length = length as usize;
    if length == buffer.len() {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    buffer.truncate(length);
    Ok(buffer)
}

/// Home Manager's own test for a link it may replace.
fn home_manager_link(text: &[u8]) -> bool {
    std::str::from_utf8(text)
        .ok()
        .and_then(|text| text.strip_prefix("/nix/store/"))
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(name, _)| name.ends_with("-home-manager-files"))
}

/// Look at one validated target without following any link on the way.
fn inspect(home: &File, target: &str) -> Found {
    let parts: Vec<&str> = target.split('/').collect();
    let (name, parents) = parts.split_last().expect("a validated path has a name");
    let mut directory: Option<File> = None;
    for part in parents {
        let parent = directory.as_ref().unwrap_or(home).as_raw_fd();
        match profile::open_at(parent, part, true) {
            Ok(next) => directory = Some(next),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Found::Absent,
            Err(_) => return Found::Blocked,
        }
    }
    let parent = directory.as_ref().unwrap_or(home);
    match read_link(parent, name) {
        Ok(text) if home_manager_link(&text) => {
            let mut bytes = Vec::new();
            let content = File::open(PathBuf::from(OsString::from_vec(text)))
                .and_then(|file| file.take(profile::FILE_LIMIT + 1).read_to_end(&mut bytes));
            return Found::Managed(content.ok().map(|_| profile::sha(&bytes)));
        }
        Ok(text) => return Found::Link(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Found::Absent,
        // EINVAL: it exists and is not a link.
        Err(error) if error.raw_os_error() == Some(libc::EINVAL) => (),
        Err(_) => return Found::Blocked,
    }
    let Ok(file) = profile::open_at(parent.as_raw_fd(), name, false) else {
        return Found::Blocked;
    };
    let Some(metadata) = file
        .metadata()
        .ok()
        .filter(|m| m.is_file() && m.len() <= BACKUP_LIMIT)
    else {
        return Found::Blocked;
    };
    let mut bytes = Vec::new();
    match file.take(BACKUP_LIMIT + 1).read_to_end(&mut bytes) {
        Ok(length) if length as u64 <= BACKUP_LIMIT => Found::File {
            bytes,
            mode: metadata.mode() & 0o7777,
        },
        _ => Found::Blocked,
    }
}

fn private_directory(path: &Path) -> Result<(), Error> {
    fs::DirBuilder::new()
        .mode(0o700)
        .create(path)
        .map_err(io_error)
}

fn write_private(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(io_error)?;
    file.write_all(bytes).map_err(io_error)?;
    file.sync_all().map_err(io_error)
}

fn sync_directory(path: &Path) -> Result<(), Error> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(io_error)
}

pub(crate) fn read_bounded(path: &Path, limit: u64) -> io::Result<Option<Vec<u8>>> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    if !file.metadata()?.is_file() || file.take(limit + 1).read_to_end(&mut bytes)? as u64 > limit {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    Ok(Some(bytes))
}

fn now() -> String {
    stamp(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    )
}

pub struct Store {
    home: PathBuf,
    directory: PathBuf,
    bindings: PathBuf,
    host: Option<String>,
}

type Connected = Vec<(LayerName, State)>;

impl Store {
    pub fn from_environment() -> Result<Self, Error> {
        // SAFETY: these calls have no preconditions.
        let (effective, real) = unsafe { (libc::geteuid(), libc::getuid()) };
        if effective == 0 || effective != real {
            return Err(unsafe_path());
        }
        let home = PathBuf::from(std::env::var_os("HOME").ok_or_else(unsafe_path)?);
        let base = std::env::var_os("XDG_STATE_HOME")
            .filter(|path| !path.is_empty())
            .map_or_else(|| home.join(".local/state"), PathBuf::from);
        if !home.is_absolute() || !base.is_absolute() {
            return Err(unsafe_path());
        }
        Ok(Self {
            home,
            directory: base.join("kirios"),
            bindings: profile::bindings_directory(),
            host: profile::current_host(),
        })
    }

    fn sync(&self, layer: LayerName) -> PathBuf {
        self.directory.join(match layer {
            LayerName::Shared => "sync",
            LayerName::Private => "sync-private",
        })
    }
    fn repository(&self, layer: LayerName) -> PathBuf {
        self.sync(layer).join("repo.git")
    }
    fn backups(&self) -> PathBuf {
        self.directory.join("backups")
    }

    fn owned(path: &Path) -> Result<bool, Error> {
        match fs::symlink_metadata(path) {
            // SAFETY: geteuid has no preconditions.
            Ok(m)
                if m.is_dir() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o022 == 0 =>
            {
                Ok(true)
            }
            Ok(_) => Err(unsafe_path()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(io_error(error)),
        }
    }

    fn state(&self, layer: LayerName) -> Result<Option<State>, Error> {
        if !Self::owned(&self.directory)? || !Self::owned(&self.sync(layer))? {
            return Ok(None);
        }
        let bytes = read_bounded(&self.sync(layer).join("state.json"), STATE_LIMIT)
            .map_err(|_| state_error())?
            .ok_or_else(state_error)?;
        serde_json::from_slice::<State>(&bytes)
            .ok()
            .filter(State::valid)
            .map(Some)
            .ok_or_else(state_error)
    }

    /// Every connected repository, shared first. A private one alone is not
    /// used: it would silently leave out the profile it was laid over.
    fn connected(&self) -> Result<Connected, Error> {
        let mut result = Vec::new();
        for layer in LAYERS {
            if let Some(state) = self.state(layer)? {
                result.push((layer, state));
            }
        }
        match result.first() {
            Some((LayerName::Shared, _)) => Ok(result),
            _ => Err(unconfigured()),
        }
    }

    /// Serialize writers. The lock is released when the guard is dropped.
    fn lock(&self) -> Result<FileLock, Error> {
        fs::create_dir_all(self.directory.parent().ok_or_else(unsafe_path)?).map_err(io_error)?;
        if !Self::owned(&self.directory)? {
            private_directory(&self.directory)?;
        }
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(self.directory.join(".sync.lock"))
            .map_err(io_error)?;
        FileLock::acquire(file).map_err(io_error)?.ok_or(Error::new(
            5,
            "E_SYNC_BUSY",
            "Another sync command is running; try again when it finishes.",
        ))
    }

    fn applied(&self) -> Result<Option<Binding>, Error> {
        Ok(profile::status(&self.bindings)?.binding)
    }

    pub fn status(&self) -> Result<Status, Error> {
        let applied = self.applied()?;
        let mut layers = Vec::new();
        for layer in LAYERS {
            if let Some(state) = self.state(layer)? {
                layers.push(Connection {
                    layer,
                    url: state.url,
                    branch: state.branch,
                    revision: state.revision,
                    fetched_at: state.fetched_at,
                });
            }
        }
        Ok(Status {
            configured: layers.first().is_some_and(|l| l.layer == LayerName::Shared),
            layers,
            applied,
        })
    }

    /// Connect a repository. Everything is prepared in a private sibling and
    /// renamed into place, so a failed first fetch leaves nothing connected.
    pub fn init(&self, layer: LayerName, url: &str, branch: Option<&str>) -> Result<Status, Error> {
        let transport = transport(url).ok_or(Error::new(
            2,
            "E_SYNC_URL",
            "Use https://host/path, ssh://user@host/path, user@host:path or an absolute local path, without a password, token or query.",
        ))?;
        if branch.is_some_and(|branch| !valid_branch(branch)) {
            return Err(invalid_arguments());
        }
        let _lock = self.lock()?;
        if layer == LayerName::Private && self.state(LayerName::Shared)?.is_none() {
            return Err(unconfigured());
        }
        if fs::symlink_metadata(self.sync(layer)).is_ok() {
            return Err(Error::new(
                8,
                "E_SYNC_EXISTS",
                "This profile repository is already connected; use kirictl sync status.",
            ));
        }
        let branch = match branch {
            Some(branch) => branch.to_owned(),
            None => default_branch(url, transport)?,
        };
        let staging = self
            .directory
            .join(format!(".sync.staging-{}", std::process::id()));
        private_directory(&staging)?;
        let result = (|| {
            let repository = staging.join("repo.git");
            let mut arguments = os(&["init", "--quiet", "--bare", "--template=", "--"]);
            arguments.push(repository.as_os_str());
            if git(None, None, &arguments, 4096).is_none_or(|(status, _)| status != 0) {
                return Err(repository_error());
            }
            let revision = fetch(&repository, url, transport, &branch)?;
            let state = State {
                schema_version: 1,
                url: url.to_owned(),
                branch,
                revision,
                fetched_at: now(),
            };
            write_private(&staging.join("state.json"), &document(&state))?;
            sync_directory(&staging)?;
            fs::rename(&staging, self.sync(layer)).map_err(io_error)?;
            sync_directory(&self.directory)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result?;
        self.status()
    }

    /// Fetch every connected repository. No saved revision moves unless all of
    /// them could be fetched.
    pub fn pull(&self) -> Result<Pull, Error> {
        self.connected()?;
        let _lock = self.lock()?;
        let mut fetched = Vec::new();
        for (layer, previous) in self.connected()? {
            let transport = transport(&previous.url).ok_or_else(state_error)?;
            let repository = self.repository(layer);
            let revision = fetch(&repository, &previous.url, transport, &previous.branch)?;
            let changed = revision != previous.revision;
            let rewritten = changed
                && git(
                    Some(&repository),
                    None,
                    &os(&["merge-base", "--is-ancestor", &previous.revision, &revision]),
                    4096,
                )
                .is_none_or(|(status, _)| status != 0);
            fetched.push((
                previous,
                Fetched {
                    layer,
                    previous_revision: String::new(),
                    revision,
                    changed,
                    rewritten,
                },
            ));
        }
        let fetched_at = now();
        let mut layers = Vec::new();
        for (previous, mut result) in fetched {
            result.previous_revision.clone_from(&previous.revision);
            self.save(
                result.layer,
                &State {
                    revision: result.revision.clone(),
                    fetched_at: fetched_at.clone(),
                    ..previous
                },
            )?;
            layers.push(result);
        }
        Ok(Pull {
            changed: layers.iter().any(|layer| layer.changed),
            layers,
            plan: self.plan()?,
        })
    }

    fn save(&self, layer: LayerName, state: &State) -> Result<(), Error> {
        let directory = self.sync(layer);
        let staging = directory.join(format!(".state.json.{}", std::process::id()));
        let written = write_private(&staging, &document(state))
            .and_then(|()| fs::rename(&staging, directory.join("state.json")).map_err(io_error));
        if written.is_err() {
            let _ = fs::remove_file(&staging);
        }
        written?;
        sync_directory(&directory)
    }

    fn home_directory(&self) -> Result<File, Error> {
        profile::open_root(&self.home).ok_or_else(unsafe_path)
    }

    /// Validate every connected profile and combine them for this machine.
    /// Also returns which of them have additions for it.
    #[allow(clippy::type_complexity)]
    fn validate(
        &self,
        connected: &Connected,
    ) -> Result<(Vec<bool>, Result<profile::Validated, Vec<Problem>>), Error> {
        let mut layers = Vec::new();
        let mut names_host = Vec::new();
        let mut problems = Vec::new();
        for (layer, state) in connected {
            let repository = self.repository(*layer);
            // Tell an unreadable cache apart from a profile that lacks a file.
            git_ok(
                &repository,
                &["cat-file", "-e", &format!("{}^{{tree}}", state.revision)],
                4096,
            )
            .ok_or_else(repository_error)?;
            let commit = Commit {
                repository: &repository,
                revision: &state.revision,
            };
            match profile::read_layer(&commit, *layer, Some(&state.revision)) {
                Ok(read) => {
                    names_host.push(read.names_host(self.host.as_deref()));
                    layers.push(read);
                }
                Err(found) => {
                    names_host.push(false);
                    problems.extend(found.into_iter().map(|problem| Problem {
                        layer: Some(*layer),
                        ..problem
                    }));
                }
            }
        }
        let result = if problems.is_empty() {
            profile::compose(&layers, self.host.as_deref())
        } else {
            Err(problems)
        };
        Ok((names_host, result))
    }

    /// Compare the fetched revisions with the applied profile and the home
    /// directory. Reads only.
    pub fn plan(&self) -> Result<Plan, Error> {
        let connected = self.connected()?;
        let applied = self.applied()?;
        let (names_host, result) = self.validate(&connected)?;
        let mut plan = Plan {
            host: self.host.clone(),
            layers: connected
                .into_iter()
                .zip(names_host)
                .map(|((layer, state), names_host)| LayerPlan {
                    layer,
                    branch: state.branch,
                    revision: state.revision,
                    fetched_at: state.fetched_at,
                    names_host,
                })
                .collect(),
            valid: false,
            problems: Vec::new(),
            profile: None,
            up_to_date: false,
            packages: PackagePlan::default(),
            files: Vec::new(),
            conflicts: 0,
            secrets: Vec::new(),
        };
        let (staged, origins) = match result {
            Ok(validated) => {
                plan.secrets = validated
                    .secrets
                    .iter()
                    .map(|secret| SecretPlan {
                        name: secret.name.clone(),
                        layer: secret.layer,
                    })
                    .collect();
                (validated.profile, validated.origins)
            }
            Err(problems) => {
                plan.problems = problems;
                return Ok(plan);
            }
        };
        let home = self.home_directory()?;
        let saved = self.saved()?;
        let bound: Vec<&String> = applied
            .iter()
            .flat_map(|b| b.packages.iter().chain(&b.excluded_packages))
            .collect();
        plan.packages.add = staged
            .packages
            .iter()
            .filter(|p| !bound.contains(p))
            .cloned()
            .collect();
        plan.packages.remove = bound
            .iter()
            .filter(|p| !staged.packages.contains(p))
            .map(|p| (*p).clone())
            .collect();
        let old: &[String] = applied.as_ref().map_or(&[], |b| &b.targets);
        for file in &staged.files {
            let found = inspect(&home, &file.target);
            let equal = match &found {
                Found::Managed(digest) => digest.as_ref() == Some(&file.sha256),
                Found::File { bytes, .. } => profile::sha(bytes) == file.sha256,
                _ => false,
            };
            let local = match found {
                Found::Absent => Local::Absent,
                Found::Managed(_) => Local::Managed,
                Found::File { .. } if equal => Local::Identical,
                Found::File { .. } | Found::Link(_) => Local::Modified,
                Found::Blocked => Local::Blocked,
            };
            let conflict = matches!(local, Local::Modified | Local::Blocked);
            plan.files.push(FilePlan {
                target: file.target.clone(),
                layer: origins.get(&file.target).copied(),
                change: match (old.contains(&file.target), equal) {
                    (true, true) => Change::Unchanged,
                    (true, false) => Change::Update,
                    (false, _) => Change::Add,
                },
                local,
                conflict,
                backed_up: found
                    .saved(&file.target)
                    .is_some_and(|entry| conflict && saved.contains(&entry)),
            });
        }
        for target in old {
            if staged.files.iter().any(|file| &file.target == target) {
                continue;
            }
            // Home Manager only removes its own link, so this never conflicts.
            plan.files.push(FilePlan {
                target: target.clone(),
                layer: None,
                change: Change::Remove,
                local: match inspect(&home, target) {
                    Found::Absent => Local::Absent,
                    Found::Managed(_) => Local::Managed,
                    Found::File { .. } | Found::Link(_) => Local::Modified,
                    Found::Blocked => Local::Blocked,
                },
                conflict: false,
                backed_up: false,
            });
        }
        plan.valid = true;
        plan.conflicts = plan.files.iter().filter(|file| file.conflict).count();
        plan.up_to_date = applied.is_some_and(|b| b.content_sha256 == staged.content_sha256);
        plan.profile = Some(staged);
        Ok(plan)
    }

    /// Entries of every complete backup whose stored copy still matches.
    fn saved(&self) -> Result<Vec<Saved>, Error> {
        let directory = self.backups();
        if !Self::owned(&self.directory)? || !Self::owned(&directory)? {
            return Ok(Vec::new());
        }
        let mut result = Vec::new();
        for backup in fs::read_dir(&directory).map_err(io_error)? {
            let path = backup.map_err(io_error)?.path();
            let hidden = path
                .file_name()
                .and_then(OsStr::to_str)
                .is_none_or(|name| name.starts_with('.'));
            let Some(record) = (!hidden)
                .then(|| read_bounded(&path.join("manifest.json"), RECORD_LIMIT).ok()?)
                .flatten()
                .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
                .filter(|record| record.schema_version == 1)
            else {
                continue;
            };
            let Some(files) = profile::open_root(&path.join("files")) else {
                continue;
            };
            for entry in record.entries {
                if profile::valid_path(&entry.target) && stored(&files, &entry) {
                    result.push(entry);
                }
            }
        }
        Ok(result)
    }

    /// Copy conflicting files that have no verified backup yet. Originals are
    /// only read.
    pub fn backup(&self, dry_run: bool) -> Result<(Backup, Option<Error>), Error> {
        let _lock = if dry_run { None } else { Some(self.lock()?) };
        let plan = self.plan()?;
        if !plan.valid {
            return Err(profile::invalid_profile());
        }
        let home = self.home_directory()?;
        let revision = plan.layers[0].revision.clone();
        let mut backup = Backup {
            revision: revision.clone(),
            dry_run,
            changed: false,
            directory: None,
            saved: Vec::new(),
            blocked: Vec::new(),
        };
        let mut contents = Vec::new();
        for file in plan.files.iter().filter(|f| f.conflict && !f.backed_up) {
            let found = inspect(&home, &file.target);
            match found.saved(&file.target) {
                Some(entry) => {
                    backup.saved.push(entry);
                    contents.push(found);
                }
                None => backup.blocked.push(file.target.clone()),
            }
        }
        if !dry_run && !backup.saved.is_empty() {
            backup.directory = Some(self.write_backup(&revision, &backup.saved, &contents)?);
            backup.changed = true;
        }
        let refusal = (!backup.blocked.is_empty()).then(|| {
            Error::new(
                5,
                "E_SYNC_BLOCKED",
                "Some conflicting paths are not plain files and were not backed up; move them yourself.",
            )
        });
        Ok((backup, refusal))
    }

    fn write_backup(
        &self,
        revision: &str,
        saved: &[Saved],
        contents: &[Found],
    ) -> Result<PathBuf, Error> {
        let parent = self.backups();
        if !Self::owned(&parent)? {
            private_directory(&parent)?;
        }
        let created_at = now();
        let base = format!("{}-{}", created_at.replace([':', '-'], ""), &revision[..12]);
        let destination = (0..100)
            .map(|n| {
                parent.join(if n == 0 {
                    base.clone()
                } else {
                    format!("{base}-{n}")
                })
            })
            .find(|path| fs::symlink_metadata(path).is_err())
            .ok_or_else(unsafe_path)?;
        let staging = parent.join(format!(".staging-{}", std::process::id()));
        private_directory(&staging)?;
        let result = (|| {
            let files = staging.join("files");
            private_directory(&files)?;
            for (entry, found) in saved.iter().zip(contents) {
                let path = files.join(&entry.target);
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(path.parent().expect("a target below files"))
                    .map_err(io_error)?;
                match found {
                    Found::File { bytes, .. } => write_private(&path, bytes)?,
                    Found::Link(text) => {
                        std::os::unix::fs::symlink(OsString::from_vec(text.clone()), &path)
                            .map_err(io_error)?;
                    }
                    _ => return Err(unsafe_path()),
                }
            }
            let record = Record {
                schema_version: 1,
                created_at,
                revision: revision.to_owned(),
                entries: saved.to_vec(),
            };
            write_private(&staging.join("manifest.json"), &document(&record))?;
            let root = profile::open_root(&files).ok_or_else(unsafe_path)?;
            if !saved.iter().all(|entry| stored(&root, entry)) {
                return Err(io_error(io::Error::from(io::ErrorKind::InvalidData)));
            }
            sync_directory(&staging)?;
            fs::rename(&staging, &destination).map_err(io_error)?;
            sync_directory(&parent)
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(&staging);
        }
        result.map(|()| destination)
    }

    /// The encrypted secrets of the fetched revisions, for this machine.
    pub(crate) fn secrets(&self) -> Result<Vec<profile::Secret>, Error> {
        match self.validate(&self.connected()?)?.1 {
            Ok(validated) => Ok(validated.secrets),
            Err(_) => Err(profile::invalid_profile()),
        }
    }

    /// Write a stage for the administrator from the fetched revisions.
    pub fn stage(&self, destination: &Path) -> Result<profile::Report, Error> {
        Ok(match self.validate(&self.connected()?)?.1 {
            Ok(validated) => {
                profile::stage(&validated, destination)?;
                profile::Report {
                    valid: true,
                    staged: true,
                    secrets: validated.secret_names(),
                    profile: Some(validated.profile),
                    problems: Vec::new(),
                }
            }
            Err(problems) => profile::Report {
                valid: false,
                staged: false,
                profile: None,
                secrets: Vec::new(),
                problems,
            },
        })
    }
}

fn stored(files: &File, entry: &Saved) -> bool {
    match (inspect(files, &entry.target), entry.kind) {
        (Found::File { bytes, .. }, Kind::File) => profile::sha(&bytes) == entry.sha256,
        (Found::Link(text), Kind::Link) => profile::sha(&text) == entry.sha256,
        _ => false,
    }
}

fn document<T: Serialize>(value: &T) -> Vec<u8> {
    let mut bytes = serde_json::to_vec_pretty(value).expect("serializable sync document");
    bytes.push(b'\n');
    bytes
}

fn default_branch(url: &str, transport: Transport) -> Result<String, Error> {
    let (status, bytes) = git(
        None,
        Some(transport),
        &os(&["ls-remote", "--symref", "--", url, "HEAD"]),
        64 * 1024,
    )
    .ok_or_else(fetch_error)?;
    if status != 0 {
        return Err(fetch_error());
    }
    std::str::from_utf8(&bytes)
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                line.strip_prefix("ref: refs/heads/")?
                    .strip_suffix("\tHEAD")
            })
        })
        .filter(|branch| valid_branch(branch))
        .map(str::to_owned)
        .ok_or(Error::new(
            5,
            "E_SYNC_BRANCH",
            "The repository has no usable default branch; name one with --branch.",
        ))
}

fn fetch(
    repository: &Path,
    url: &str,
    transport: Transport,
    branch: &str,
) -> Result<String, Error> {
    let refspec = format!("+refs/heads/{branch}:{INCOMING}");
    let fetched = git(
        Some(repository),
        Some(transport),
        &os(&[
            "fetch",
            "--quiet",
            "--force",
            "--no-tags",
            "--no-write-fetch-head",
            "--no-recurse-submodules",
            "--no-auto-maintenance",
            "--",
            url,
            &refspec,
        ]),
        4096,
    );
    if fetched.is_none_or(|(status, _)| status != 0) {
        return Err(fetch_error());
    }
    git_ok(
        repository,
        &["rev-parse", "--verify", &format!("{INCOMING}^{{commit}}")],
        4096,
    )
    .and_then(|bytes| String::from_utf8(bytes).ok())
    .map(|text| text.trim_end().to_owned())
    .filter(|revision| valid_commit(revision))
    .ok_or_else(repository_error)
}

fn plan_refusal(plan: &Plan) -> Option<Error> {
    if !plan.valid {
        Some(profile::invalid_profile())
    } else if plan.conflicts > 0 {
        Some(conflict_error())
    } else {
        None
    }
}

fn value<T: Serialize>(data: &T) -> serde_json::Value {
    serde_json::to_value(data).expect("serializable sync result")
}

/// `init URL [--branch NAME] [--private]`, `pull`, `status`, `plan`,
/// `backup [--dry-run]` and `stage DEST`; `--json` is handled by the caller. A refusal with data to
/// review returns both.
pub fn command(args: &[String]) -> Result<(serde_json::Value, Option<Error>), Error> {
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    let store = Store::from_environment;
    match args.as_slice() {
        ["status"] => Ok((value(&store()?.status()?), None)),
        ["init", rest @ ..] => {
            let private = rest.iter().filter(|a| **a == "--private").count();
            let rest: Vec<&str> = rest.iter().copied().filter(|a| *a != "--private").collect();
            let (positional, [branch]) = profile::options(&rest, ["--branch"])?;
            let ([url], 0 | 1) = (positional.as_slice(), private) else {
                return Err(invalid_arguments());
            };
            let layer = LAYERS[private];
            Ok((value(&store()?.init(layer, url, branch)?), None))
        }
        ["pull"] => {
            let pull = store()?.pull()?;
            Ok((value(&pull), plan_refusal(&pull.plan)))
        }
        ["plan"] => {
            let plan = store()?.plan()?;
            Ok((value(&plan), plan_refusal(&plan)))
        }
        ["backup"] | ["backup", "--dry-run"] => {
            let (backup, refusal) = store()?.backup(args.len() == 2)?;
            Ok((value(&backup), refusal))
        }
        ["stage", destination] if !destination.starts_with('-') => {
            let report = store()?.stage(Path::new(destination))?;
            let refusal = (!report.valid).then(profile::invalid_profile);
            Ok((value(&report), refusal))
        }
        _ => Err(invalid_arguments()),
    }
}

#[cfg(test)]
#[path = "sync_tests.rs"]
mod tests;
