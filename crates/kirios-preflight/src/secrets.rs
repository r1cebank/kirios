//! Encrypted secrets from the connected profiles (ADR 0030). A profile holds
//! only age files. `unlock` decrypts them for the current login into the
//! user's memory-backed runtime directory; plaintext is never written anywhere
//! else, staged, logged or returned.
//!
//! Anyone who knows a public key can encrypt to it, so a decrypted value is
//! still untrusted: a profile chooses its name, never where it is put.
use crate::profile::{LayerName, Secret};
use crate::{Error, FileLock, invalid_arguments, sync};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, IsTerminal, Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const KEY: &str = "age-key.txt";
const INDEX: &str = ".index.json";
const STAGING: &str = ".secrets.staging";
const KEY_LIMIT: u64 = 16 * 1024;
const INDEX_LIMIT: u64 = 64 * 1024;
/// Of one decrypted secret.
pub(crate) const PLAIN_LIMIT: u64 = 64 * 1024;
/// The same, encrypted to several recipients and armored.
pub(crate) const CIPHER_LIMIT: u64 = 96 * 1024;
const MAX_RECIPIENTS: usize = 16;
const ARMOR: &[u8] = b"-----BEGIN AGE ENCRYPTED FILE-----";
/// Long enough to type a passphrase.
const SECONDS: &str = "120s";

fn io_error(_: impl Sized) -> Error {
    Error::new(
        9,
        "E_SECRETS_IO",
        "Secret storage could not be accessed; check space, ownership and permissions.",
    )
}
fn unsafe_path() -> Error {
    Error::new(
        8,
        "E_SECRETS_UNSAFE",
        "Secrets require a normal user and directories that only this user can access.",
    )
}
fn runtime_error() -> Error {
    Error::new(
        8,
        "E_SECRETS_RUNTIME",
        "No private memory-backed runtime directory is available; unlock from a normal login session.",
    )
}
fn key_missing() -> Error {
    Error::new(
        5,
        "E_SECRETS_KEY_MISSING",
        "There is no age key; copy yours into place or use kirictl secrets keygen.",
    )
}
fn key_unsafe() -> Error {
    Error::new(
        8,
        "E_SECRETS_KEY_UNSAFE",
        "The age key must be a regular file owned by you with mode 0600; it was not used.",
    )
}
fn key_error() -> Error {
    Error::new(
        5,
        "E_SECRETS_KEY",
        "The age key could not be opened; check its passphrase and format. Nothing was changed.",
    )
}
fn decrypt_error() -> Error {
    Error::new(
        5,
        "E_SECRETS_DECRYPT",
        "Some secrets are damaged or not encrypted to your key. Nothing was changed.",
    )
}
fn encrypt_error() -> Error {
    Error::new(
        9,
        "E_SECRETS_ENCRYPT",
        "The secret could not be encrypted; nothing was written.",
    )
}

pub(crate) fn encrypted(bytes: &[u8]) -> bool {
    bytes.starts_with(b"age-encryption.org/v1\n") || bytes.starts_with(ARMOR)
}

/// A native X25519 recipient. Plugin recipients would name a program to run.
pub fn valid_recipient(value: &str) -> bool {
    value.len() == 62
        && value.strip_prefix("age1").is_some_and(|rest| {
            rest.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// Run a pinned age program with fixed arguments and no shell. `input` goes
/// through a pipe, never an argument or the environment. age asks for a
/// passphrase on the terminal itself. Its diagnostics are discarded.
fn age(program: &str, arguments: &[&OsStr], input: Option<&[u8]>, limit: u64) -> Option<Vec<u8>> {
    let mut child = Command::new(option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout"))
        .args(["--foreground", "--signal=TERM", "--kill-after=5s", SECONDS])
        .arg(program)
        .args(arguments)
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdin = child.stdin.take();
    let mut stdout = child.stdout.take().expect("piped output");
    let mut bytes = Vec::new();
    let read = std::thread::scope(|scope| {
        if let (Some(mut stdin), Some(input)) = (stdin, input) {
            // A failure here shows up as a failed exit status.
            scope.spawn(move || stdin.write_all(input));
        }
        let read = (&mut stdout).take(limit + 1).read_to_end(&mut bytes);
        drop(stdout);
        read
    });
    let status = child.wait().ok()?;
    // age writes before it has authenticated the end of a file, so output
    // counts only once it has succeeded.
    (read.is_ok() && status.success() && bytes.len() as u64 <= limit).then_some(bytes)
}

fn age_program() -> &'static str {
    option_env!("KIRIOS_AGE").unwrap_or("/usr/bin/age")
}
fn keygen_program() -> &'static str {
    option_env!("KIRIOS_AGE_KEYGEN").unwrap_or("/usr/bin/age-keygen")
}

fn os<'a>(arguments: &[&'a str]) -> Vec<&'a OsStr> {
    arguments.iter().map(|a| OsStr::new(*a)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Key {
    Absent,
    Ready,
    /// Encrypted with a passphrase, asked for on each use.
    Protected,
    Unsafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Lock {
    Locked,
    Unlocked,
    /// Unlocked from an earlier version of the profile.
    Outdated,
}

#[derive(Debug, Serialize)]
pub struct Item {
    pub name: String,
    pub layer: LayerName,
    pub state: Lock,
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub key: Key,
    /// Where unlocked secrets are; none outside a login session.
    pub directory: Option<PathBuf>,
    pub secrets: Vec<Item>,
    /// Still unlocked, but no longer in the profile.
    pub extra: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Unlocked {
    pub changed: bool,
    pub directory: PathBuf,
    pub unlocked: Vec<String>,
    pub failed: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct Locked {
    pub changed: bool,
}

#[derive(Debug, Serialize)]
pub struct Created {
    pub path: PathBuf,
    pub recipient: String,
    pub protected: bool,
}

#[derive(Debug, Serialize)]
pub struct Encrypted {
    pub path: PathBuf,
    pub recipients: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Index {
    schema_version: u8,
    secrets: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    /// Of the encrypted file it came from.
    sha256: String,
}

pub struct Store {
    data: PathBuf,
    runtime: Option<PathBuf>,
    /// Off only in unit tests, which run on an ordinary disk.
    memory_only: bool,
}

/// The current user's own directory, closed to everyone else.
fn private(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        // SAFETY: geteuid has no preconditions.
        m.is_dir() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0
    })
}

#[cfg(target_os = "linux")]
fn in_memory(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: a zeroed statfs is valid, and the path is NUL-terminated.
    let mut info: libc::statfs = unsafe { std::mem::zeroed() };
    let known = unsafe { libc::statfs(path.as_ptr(), &mut info) } == 0;
    // tmpfs and ramfs.
    known && matches!(info.f_type as i64, 0x0102_1994 | 0x8584_58f6)
}
#[cfg(not(target_os = "linux"))]
fn in_memory(_: &Path) -> bool {
    false
}

fn create_private(path: &Path) -> Result<(), Error> {
    match DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && private(path) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Err(unsafe_path()),
        Err(e) => Err(io_error(e)),
    }
}

fn write_new(path: &Path, mode: u32, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        let _ = fs::remove_file(path);
    }
    written
}

impl Store {
    pub fn from_environment() -> Result<Self, Error> {
        // SAFETY: these calls have no preconditions.
        let (effective, real) = unsafe { (libc::geteuid(), libc::getuid()) };
        if effective == 0 || effective != real {
            return Err(unsafe_path());
        }
        let path = |name: &str| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let data = match path("XDG_DATA_HOME") {
            Some(path) => path,
            None => path("HOME").ok_or_else(unsafe_path)?.join(".local/share"),
        };
        if !data.is_absolute() {
            return Err(unsafe_path());
        }
        Ok(Self {
            data: data.join("kirios"),
            runtime: path("XDG_RUNTIME_DIR").filter(|path| path.is_absolute()),
            memory_only: true,
        })
    }

    fn key_path(&self) -> PathBuf {
        self.data.join(KEY)
    }

    /// The key file's bytes, if it is safe to use.
    fn read_key(&self) -> Result<Vec<u8>, Error> {
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(self.key_path())
        {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(key_missing()),
            Err(_) => return Err(key_unsafe()),
        };
        let safe = file.metadata().is_ok_and(|m| {
            // SAFETY: geteuid has no preconditions.
            m.is_file() && m.uid() == unsafe { libc::geteuid() } && m.mode() & 0o077 == 0
        });
        let mut bytes = Vec::new();
        if !safe
            || file.take(KEY_LIMIT + 1).read_to_end(&mut bytes).is_err()
            || bytes.len() as u64 > KEY_LIMIT
        {
            return Err(key_unsafe());
        }
        Ok(bytes)
    }

    /// The usable identity. Opens a protected key once, however many secrets
    /// follow.
    fn identity(&self) -> Result<Vec<u8>, Error> {
        let bytes = self.read_key()?;
        if !encrypted(&bytes) {
            return Ok(bytes);
        }
        let path = self.key_path();
        age(
            age_program(),
            &[OsStr::new("--decrypt"), OsStr::new("--"), path.as_os_str()],
            None,
            KEY_LIMIT,
        )
        .ok_or_else(key_error)
    }

    fn recipients(identity: &[u8]) -> Result<Vec<String>, Error> {
        age(keygen_program(), &os(&["-y"]), Some(identity), KEY_LIMIT)
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .map(|text| text.lines().map(str::to_owned).collect::<Vec<_>>())
            .filter(|lines| !lines.is_empty() && lines.iter().all(|l| l.starts_with("age1")))
            .ok_or_else(key_error)
    }

    /// Create a key, never replacing one.
    pub fn keygen(&self, protect: bool) -> Result<Created, Error> {
        fs::create_dir_all(self.data.parent().ok_or_else(unsafe_path)?).map_err(io_error)?;
        create_private(&self.data)?;
        let path = self.key_path();
        let exists = || {
            Error::new(
                8,
                "E_SECRETS_KEY_EXISTS",
                "An age key already exists and was kept.",
            )
        };
        if fs::symlink_metadata(&path).is_ok() {
            return Err(exists());
        }
        let identity = age(keygen_program(), &[], None, KEY_LIMIT).ok_or_else(key_error)?;
        let recipient = Self::recipients(&identity)?.remove(0);
        let stored = if protect {
            age(
                age_program(),
                &os(&["--encrypt", "--passphrase", "--armor"]),
                Some(&identity),
                KEY_LIMIT,
            )
            .ok_or_else(key_error)?
        } else {
            identity
        };
        write_new(&path, 0o600, &stored).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists => exists(),
            _ => io_error(e),
        })?;
        Ok(Created {
            path,
            recipient,
            protected: protect,
        })
    }

    /// Encrypt `plain` to this user's key and any others, into a new file.
    pub fn encrypt(
        &self,
        plain: &[u8],
        destination: &Path,
        others: &[&str],
    ) -> Result<Encrypted, Error> {
        let destination_error = || {
            Error::new(
                8,
                "E_SECRETS_DESTINATION",
                "The encrypted file must not exist yet, and its directory must.",
            )
        };
        if fs::symlink_metadata(destination).is_ok() {
            return Err(destination_error());
        }
        let mut recipients = Self::recipients(&self.identity()?)?;
        for other in others {
            if !recipients.iter().any(|known| known == other) {
                recipients.push((*other).to_owned());
            }
        }
        let mut arguments = os(&["--encrypt", "--armor"]);
        for recipient in &recipients {
            arguments.extend(os(&["--recipient", recipient]));
        }
        let bytes = age(age_program(), &arguments, Some(plain), CIPHER_LIMIT)
            .filter(|bytes| encrypted(bytes))
            .ok_or_else(encrypt_error)?;
        write_new(destination, 0o644, &bytes).map_err(|e| match e.kind() {
            io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound => destination_error(),
            _ => io_error(e),
        })?;
        Ok(Encrypted {
            path: destination.to_owned(),
            recipients: recipients.len(),
        })
    }

    /// `$XDG_RUNTIME_DIR`, only if it is private and held in memory.
    fn runtime(&self) -> Result<PathBuf, Error> {
        self.runtime
            .as_ref()
            .filter(|path| private(path) && (!self.memory_only || in_memory(path)))
            .map(|path| path.join("kirios"))
            .ok_or_else(runtime_error)
    }

    fn index(directory: &Path) -> Result<Vec<Entry>, Error> {
        if fs::symlink_metadata(directory).is_err() {
            return Ok(Vec::new());
        }
        if !private(directory) {
            return Err(unsafe_path());
        }
        // Anything unreadable counts as nothing unlocked; unlock replaces it.
        Ok(sync::read_bounded(&directory.join(INDEX), INDEX_LIMIT)
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice::<Index>(&bytes).ok())
            .filter(|index| index.schema_version == 1)
            .map(|index| index.secrets)
            .unwrap_or_default())
    }

    pub fn status(&self, wanted: &[Secret]) -> Result<Status, Error> {
        let key = match self.read_key() {
            Ok(bytes) if encrypted(&bytes) => Key::Protected,
            Ok(_) => Key::Ready,
            Err(error) if error.code == "E_SECRETS_KEY_MISSING" => Key::Absent,
            Err(_) => Key::Unsafe,
        };
        let directory = self.runtime().ok().map(|path| path.join("secrets"));
        let present = match &directory {
            Some(path) => Self::index(path)?
                .into_iter()
                .filter(|entry| {
                    crate::profile::valid_name(&entry.name)
                        && fs::symlink_metadata(path.join(&entry.name)).is_ok_and(|m| m.is_file())
                })
                .collect(),
            None => Vec::new(),
        };
        Ok(Status {
            key,
            directory,
            secrets: wanted
                .iter()
                .map(|secret| Item {
                    name: secret.name.clone(),
                    layer: secret.layer,
                    state: match present.iter().find(|entry| entry.name == secret.name) {
                        None => Lock::Locked,
                        Some(entry) if entry.sha256 == secret.sha256 => Lock::Unlocked,
                        Some(_) => Lock::Outdated,
                    },
                })
                .collect(),
            extra: present
                .into_iter()
                .map(|entry| entry.name)
                .filter(|name| !wanted.iter().any(|secret| &secret.name == name))
                .collect(),
        })
    }

    fn lock_file(runtime: &Path) -> Result<FileLock, Error> {
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(runtime.join(".secrets.lock"))
            .map_err(io_error)?;
        FileLock::acquire(file).map_err(io_error)?.ok_or(Error::new(
            5,
            "E_SECRETS_BUSY",
            "Another secrets command is running; try again when it finishes.",
        ))
    }

    /// Decrypt every secret for this login, or change nothing.
    pub fn unlock(&self, wanted: &[Secret]) -> Result<(Unlocked, Option<Error>), Error> {
        let runtime = self.runtime()?;
        create_private(&runtime)?;
        let _lock = Self::lock_file(&runtime)?;
        // Left behind only if an earlier unlock was killed.
        let staging = runtime.join(STAGING);
        Self::discard(&staging)?;
        let directory = runtime.join("secrets");
        let status = self.status(wanted)?;
        let mut result = Unlocked {
            changed: false,
            directory: directory.clone(),
            unlocked: wanted.iter().map(|secret| secret.name.clone()).collect(),
            failed: Vec::new(),
        };
        if status.extra.is_empty() && status.secrets.iter().all(|s| s.state == Lock::Unlocked) {
            return Ok((result, None));
        }
        if wanted.is_empty() {
            Self::discard(&directory)?;
            result.changed = true;
            return Ok((result, None));
        }
        let identity = self.identity()?;
        DirBuilder::new()
            .mode(0o700)
            .create(&staging)
            .map_err(io_error)?;
        let written = (|| {
            let cipher = staging.join(".encrypted");
            for secret in wanted {
                write_new(&cipher, 0o600, &secret.encrypted).map_err(io_error)?;
                // The key comes through the pipe, so the file is the argument.
                let plain = age(
                    age_program(),
                    &[
                        OsStr::new("--decrypt"),
                        OsStr::new("--identity"),
                        OsStr::new("-"),
                        OsStr::new("--"),
                        cipher.as_os_str(),
                    ],
                    Some(&identity),
                    PLAIN_LIMIT,
                );
                fs::remove_file(&cipher).map_err(io_error)?;
                match plain {
                    Some(plain) => {
                        write_new(&staging.join(&secret.name), 0o400, &plain).map_err(io_error)?
                    }
                    None => result.failed.push(secret.name.clone()),
                }
            }
            if !result.failed.is_empty() {
                return Ok(());
            }
            let index = Index {
                schema_version: 1,
                secrets: wanted
                    .iter()
                    .map(|secret| Entry {
                        name: secret.name.clone(),
                        sha256: secret.sha256.clone(),
                    })
                    .collect(),
            };
            let index = serde_json::to_vec(&index).expect("serializable index");
            write_new(&staging.join(INDEX), 0o600, &index).map_err(io_error)?;
            Self::discard(&directory)?;
            fs::rename(&staging, &directory).map_err(io_error)
        })();
        if written.is_err() || !result.failed.is_empty() {
            let _ = fs::remove_dir_all(&staging);
        }
        written?;
        if result.failed.is_empty() {
            result.changed = true;
            Ok((result, None))
        } else {
            result.unlocked.clear();
            Ok((result, Some(decrypt_error())))
        }
    }

    fn discard(directory: &Path) -> Result<bool, Error> {
        match fs::symlink_metadata(directory) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io_error(e)),
            Ok(_) if !private(directory) => Err(unsafe_path()),
            Ok(_) => fs::remove_dir_all(directory)
                .map(|()| true)
                .map_err(io_error),
        }
    }

    /// Remove every unlocked secret. Needs neither the key nor the profile.
    pub fn lock(&self) -> Result<Locked, Error> {
        let runtime = self.runtime()?;
        if fs::symlink_metadata(&runtime).is_err() {
            return Ok(Locked { changed: false });
        }
        create_private(&runtime)?;
        let _lock = Self::lock_file(&runtime)?;
        let interrupted = Self::discard(&runtime.join(STAGING))?;
        Ok(Locked {
            changed: Self::discard(&runtime.join("secrets"))? || interrupted,
        })
    }
}

fn read_secret() -> Result<Vec<u8>, Error> {
    let refuse = || {
        Error::new(
            5,
            "E_SECRETS_INPUT",
            "Pipe the secret into this command; it must not be empty or larger than 64 KiB.",
        )
    };
    let input = io::stdin();
    // Typing it here would show it on the screen.
    if input.is_terminal() {
        return Err(refuse());
    }
    let mut bytes = Vec::new();
    input
        .lock()
        .take(PLAIN_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.is_empty() || bytes.len() as u64 > PLAIN_LIMIT {
        return Err(refuse());
    }
    Ok(bytes)
}

fn value<T: Serialize>(data: &T) -> serde_json::Value {
    serde_json::to_value(data).expect("serializable secrets result")
}

/// `status`, `unlock`, `lock`, `keygen [--passphrase]` and
/// `encrypt DEST [--recipient KEY]...`; `--json` is handled by the caller.
pub fn command(args: &[String]) -> Result<(serde_json::Value, Option<Error>), Error> {
    let args: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--json")
        .collect();
    // No core dump of this process or of age may hold a key or a secret.
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a valid limit structure.
    unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) };
    let store = Store::from_environment;
    let wanted = || sync::Store::from_environment()?.secrets();
    match args.as_slice() {
        ["status"] => Ok((value(&store()?.status(&wanted()?)?), None)),
        ["unlock"] => {
            let (unlocked, refusal) = store()?.unlock(&wanted()?)?;
            Ok((value(&unlocked), refusal))
        }
        ["lock"] => Ok((value(&store()?.lock()?), None)),
        ["keygen"] => Ok((value(&store()?.keygen(false)?), None)),
        ["keygen", "--passphrase"] => Ok((value(&store()?.keygen(true)?), None)),
        ["encrypt", destination, others @ ..]
            if !destination.starts_with('-') && others.len() <= 2 * MAX_RECIPIENTS =>
        {
            let others: Vec<&str> = others
                .chunks(2)
                .map(|pair| match pair {
                    ["--recipient", key] if valid_recipient(key) => Ok(*key),
                    _ => Err(invalid_arguments()),
                })
                .collect::<Result<_, _>>()?;
            let store = store()?;
            let plain = read_secret()?;
            Ok((
                value(&store.encrypt(&plain, Path::new(destination), &others)?),
                None,
            ))
        }
        _ => Err(invalid_arguments()),
    }
}

#[cfg(test)]
#[path = "secrets_tests.rs"]
mod tests;
