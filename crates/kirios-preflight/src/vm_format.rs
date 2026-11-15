//! Internal fixed-layout VM executor. Never accepts a command, path or token.
use crate::install_journal::{self, Stage};
use crate::install_plan::{
    MAX_PLAN_BYTES, ReviewSession, collect_review, parse_plan, verified_source,
};
use crate::{BlockDevice, Error, HardwareProbe, hardware_probe, invalid_arguments};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{IsTerminal, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const RUNTIME: &str = "/run/kirios-installer";
const TARGET: &str = "/dev/sda";
const BY_ID: &str = "/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01";
const SIZE: u64 = 16 << 30;

fn unsupported() -> Error {
    Error::new(
        3,
        "E_UNSUPPORTED",
        "Execution is limited to the fixed disposable x86_64/aarch64 KVM ISO disk and supported profile.",
    )
}
fn permission() -> Error {
    Error::new(
        4,
        "E_PERMISSION_DENIED",
        "Use Kiri Setup from the live nixos user's terminal through the fixed sudo boundary.",
    )
}
fn disk_changed() -> Error {
    Error::new(
        5,
        "E_DISK_CHANGED",
        "The fixed VM disk, empty layout or final device-open identity does not match.",
    )
}
fn consent() -> Error {
    Error::new(
        7,
        "E_CONFIRMATION_REQUIRED",
        "Formatting requires an exact live terminal phrase within three minutes.",
    )
}
fn busy() -> Error {
    Error::new(
        11,
        "E_INSTALL_BUSY",
        "Formatting is locked or was already attempted this boot. No automatic retry is allowed.",
    )
}
fn failed() -> Error {
    Error::new(
        10,
        "E_FORMAT_FAILED",
        "VM formatting or verification failed; do not retry. Root diagnostics: /run/kirios-installer/format.log.",
    )
}

/// Poll every read against one deadline; hostile pipes/raw terminals cannot hold
/// a privileged request indefinitely. No input bytes appear in error messages.
fn read_bounded(
    fd: RawFd,
    maximum: usize,
    lifetime: Duration,
    line: bool,
) -> Result<Vec<u8>, Error> {
    let deadline = Instant::now() + lifetime;
    let mut bytes = Vec::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(consent());
        }
        let mut poll = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // fd is borrowed from a live stdin/terminal object; poll/read do not own it.
        let ready = unsafe {
            libc::poll(
                &mut poll,
                1,
                remaining.as_millis().min(i32::MAX as u128) as i32,
            )
        };
        if ready < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        if ready <= 0 {
            return Err(consent());
        }
        let mut buffer = [0u8; 1024];
        let count = unsafe { libc::read(fd, buffer.as_mut_ptr().cast(), buffer.len()) };
        if count < 0 {
            return Err(consent());
        }
        if count == 0 {
            return if line { Err(consent()) } else { Ok(bytes) };
        }
        bytes.extend_from_slice(&buffer[..count as usize]);
        if bytes.len() > maximum && line {
            return Err(consent());
        }
        if bytes.len() > maximum {
            return Err(Error::new(
                8,
                "E_PLAN_INVALID",
                "Request or consent input exceeds its fixed bound.",
            ));
        }
        if line && bytes.contains(&b'\n') {
            if bytes.pop() != Some(b'\n') || bytes.contains(&b'\n') {
                return Err(consent());
            }
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
            return Ok(bytes);
        }
    }
}

fn vm_disk(disk: &BlockDevice, descendants: bool) -> Result<(), Error> {
    if disk.path != TARGET
        || disk.name != "sda"
        || disk.major_minor != "8:0"
        || disk.model.as_deref() != Some("QEMU HARDDISK")
        || disk.serial.as_deref() != Some("KIRIOS_TARGET_01")
        || disk.size_bytes != SIZE
        || disk.by_id != [BY_ID]
        || disk.filesystem.is_some()
        || descendants
        || !disk.eligible_for_review
        || !disk.exclusion_reasons.is_empty()
        || disk.kind != "disk"
        || disk.parent.is_some()
        || disk.read_only
        || disk.removable
        || !disk.mountpoints.is_empty()
        || !disk.holders.is_empty()
    {
        return Err(disk_changed());
    }
    Ok(())
}

fn private_directory(path: &Path) -> Result<(), Error> {
    let m = fs::symlink_metadata(path).map_err(|_| permission())?;
    if !m.is_dir() || m.uid() != 0 || m.mode() & 0o077 != 0 {
        return Err(permission());
    }
    Ok(())
}

fn lock(path: &Path) -> Result<File, Error> {
    let f = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| busy())?;
    let m = f.metadata().map_err(|_| busy())?;
    if !m.is_file()
        || m.uid() != unsafe { libc::geteuid() }
        || m.nlink() != 1
        || m.mode() & 0o077 != 0
    {
        return Err(busy());
    }
    // The descriptor stays alive through child completion; no stale PID lock.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err(busy());
    }
    Ok(f)
}

#[cfg(target_os = "linux")]
fn live_iso() -> Result<(), Error> {
    for (path, expected, read_only) in [("/", 0x01021994, false), ("/iso", 0x9660, true)] {
        let c = std::ffi::CString::new(path).expect("fixed path");
        let mut info = std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe { libc::statfs(c.as_ptr(), info.as_mut_ptr()) } != 0 {
            return Err(unsupported());
        }
        let info = unsafe { info.assume_init() };
        if info.f_type != expected {
            return Err(unsupported());
        }
        if read_only {
            let mut mount = std::mem::MaybeUninit::<libc::statvfs>::uninit();
            if unsafe { libc::statvfs(c.as_ptr(), mount.as_mut_ptr()) } != 0
                || unsafe { mount.assume_init() }.f_flag & libc::ST_RDONLY == 0
            {
                return Err(unsupported());
            }
        }
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn live_iso() -> Result<(), Error> {
    Err(unsupported())
}

fn open_disk(disk: &BlockDevice) -> Result<File, Error> {
    // An exclusive open checks kernel users just before the final observation.
    // It is closed before Disko's temporary Btrfs mounts. This is deliberately
    // VM-only, not an atomic path-to-FD handoff or physical hotplug guarantee.
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_EXCL | libc::O_CLOEXEC)
        .open(TARGET)
        .map_err(|_| disk_changed())?;
    let m = f.metadata().map_err(|_| disk_changed())?;
    let mut size = 0u64;
    #[cfg(target_os = "linux")]
    let valid = m.file_type().is_block_device()
        && libc::major(m.rdev()) == 8
        && libc::minor(m.rdev()) == 0
        && unsafe { libc::ioctl(f.as_raw_fd(), 0x80081272 as libc::c_ulong, &mut size) } == 0
        && size == disk.size_bytes;
    #[cfg(not(target_os = "linux"))]
    let valid = {
        let _ = (m.file_type().is_block_device(), &mut size, disk);
        false
    };
    if !valid || fs::canonicalize(BY_ID).map_err(|_| disk_changed())? != Path::new(TARGET) {
        return Err(disk_changed());
    }
    Ok(f)
}

fn script_bytes(path: &str) -> Result<Vec<u8>, Error> {
    let p = fs::canonicalize(path).map_err(|_| unsupported())?;
    if !p.starts_with("/nix/store") {
        return Err(unsupported());
    }
    let bytes = fs::read(p).map_err(|_| unsupported())?;
    if bytes.len() > 64 * 1024 || bytes.is_empty() || std::str::from_utf8(&bytes).is_err() {
        return Err(unsupported());
    }
    Ok(bytes)
}

fn phrase(session: &ReviewSession, script_hash: &str) -> String {
    let p = session.preview();
    format!(
        "FORMAT-VM {} {} {} {}",
        session
            .selected_disk()
            .serial
            .as_deref()
            .expect("validated serial"),
        p.plan_sha256,
        p.disk_observation_sha256,
        script_hash
    )
}

fn verify_layout(before: &BlockDevice, hardware: &HardwareProbe) -> Result<(), Error> {
    let whole = hardware
        .disks
        .iter()
        .find(|d| d.path == TARGET)
        .ok_or_else(failed)?;
    if whole.serial != before.serial
        || whole.model != before.model
        || whole.size_bytes != before.size_bytes
        || whole.major_minor != before.major_minor
    {
        return Err(failed());
    }
    let children: Vec<_> = hardware
        .disks
        .iter()
        .filter(|d| d.parent.as_deref() == Some("sda"))
        .collect();
    if children.len() != 2 {
        return Err(failed());
    }
    for (name, fs, expected_size) in [("sda1", "vfat", Some(1 << 30)), ("sda2", "btrfs", None)] {
        let d = children
            .iter()
            .find(|d| d.name == name)
            .ok_or_else(failed)?;
        if d.filesystem.as_deref() != Some(fs)
            || !d.mountpoints.is_empty()
            || !d.holders.is_empty()
            || d.read_only
            || expected_size.is_some_and(|size| d.size_bytes != size)
        {
            return Err(failed());
        }
    }
    Ok(())
}

/// Only the internal executable calls this entrypoint. It has no flags. The
/// public frontend reads user files before sudo and forwards bounded plan bytes.
pub fn run() -> Result<(), Error> {
    run_mode(false)
}

pub fn run_install() -> Result<(), Error> {
    run_mode(true)
}

struct Secret(Vec<u8>);
impl Drop for Secret {
    fn drop(&mut self) {
        // Prevent ordinary dead-store elimination of the retained credential.
        for byte in &mut self.0 {
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
    }
}
struct EchoGuard {
    fd: RawFd,
    original: libc::termios,
}
impl Drop for EchoGuard {
    fn drop(&mut self) {
        unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.original) };
    }
}
fn password(tty: &mut File) -> Result<Secret, Error> {
    let mut original = std::mem::MaybeUninit::<libc::termios>::uninit();
    if unsafe { libc::tcgetattr(tty.as_raw_fd(), original.as_mut_ptr()) } != 0 {
        return Err(consent());
    }
    let original = unsafe { original.assume_init() };
    let mut hidden = original;
    hidden.c_lflag &= !(libc::ECHO | libc::ECHONL);
    if unsafe { libc::tcsetattr(tty.as_raw_fd(), libc::TCSANOW, &hidden) } != 0 {
        return Err(consent());
    }
    let _guard = EchoGuard {
        fd: tty.as_raw_fd(),
        original,
    };
    write!(
        tty,
        "New kirios password (12–128 printable ASCII characters; hidden): "
    )
    .map_err(|_| consent())?;
    tty.flush().map_err(|_| consent())?;
    let first = Secret(read_bounded(
        tty.as_raw_fd(),
        129,
        Duration::from_secs(60),
        true,
    )?);
    if !valid_password(&first.0) {
        return Err(consent());
    }
    write!(tty, "\nRepeat password (hidden): ").map_err(|_| consent())?;
    tty.flush().map_err(|_| consent())?;
    let second = Secret(read_bounded(
        tty.as_raw_fd(),
        129,
        Duration::from_secs(60),
        true,
    )?);
    writeln!(tty).map_err(|_| consent())?;
    if first.0 != second.0 {
        return Err(consent());
    }
    Ok(first)
}
fn valid_password(bytes: &[u8]) -> bool {
    (12..=128).contains(&bytes.len())
        && bytes
            .iter()
            .all(|b| (b' '..=b'~').contains(b) && *b != b':')
}

fn stage(script: &str, phase: &str, secret: Option<&Secret>, log: &File) -> Result<(), Error> {
    let mut child = Command::new(option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout"))
        .args(["--signal=TERM", "--kill-after=5s", "600s", script, phase])
        .env_clear()
        .env("PATH", "/run/current-system/sw/bin")
        .env("HOME", "/var/empty")
        .env("LC_ALL", "C")
        .env("NIX_USER_CONF_FILES", "/dev/null")
        .env("TMPDIR", RUNTIME)
        .current_dir("/")
        .stdin(if secret.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::from(log.try_clone().map_err(|_| failed())?))
        .stderr(Stdio::from(log.try_clone().map_err(|_| failed())?))
        .spawn()
        .map_err(|_| failed())?;
    let written = if let Some(secret) = secret {
        let mut input = child.stdin.take().expect("private pipe");
        input
            .write_all(b"kirios:")
            .and_then(|_| input.write_all(&secret.0))
            .and_then(|_| input.write_all(b"\n"))
    } else {
        Ok(())
    };
    let result = child.wait().map_err(|_| failed())?;
    if written.is_err() || !result.success() {
        return Err(Error::new(
            12,
            "E_INSTALL_FAILED",
            "VM installation failed; no automatic retry. Root diagnostics: /run/kirios-installer/install.log.",
        ));
    }
    Ok(())
}

fn run_mode(install: bool) -> Result<(), Error> {
    if std::env::args_os().len() != 1 {
        return Err(invalid_arguments());
    }
    if std::env::consts::OS != "linux" || !["x86_64", "aarch64"].contains(&std::env::consts::ARCH) {
        return Err(unsupported());
    }
    if unsafe { libc::geteuid() } != 0
        || std::env::var("SUDO_USER").as_deref() != Ok("nixos")
        || std::env::var("SUDO_UID").as_deref() != Ok("1000")
    {
        return Err(permission());
    }
    if !std::io::stdout().is_terminal() || !std::io::stderr().is_terminal() {
        return Err(consent());
    }
    let limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    if unsafe { libc::setrlimit(libc::RLIMIT_CORE, &limit) } != 0 {
        return Err(permission());
    }
    let script = option_env!("KIRIOS_DISKO_FORMAT").ok_or_else(unsupported)?;
    let bytes = read_bounded(
        std::io::stdin().as_raw_fd(),
        MAX_PLAN_BYTES,
        Duration::from_secs(10),
        false,
    )?;
    live_iso()?;
    private_directory(Path::new(RUNTIME))?;
    let _lock = lock(&Path::new(RUNTIME).join("format.lock"))?;
    if Path::new(RUNTIME)
        .join("format-attempted.json")
        .try_exists()
        .map_err(|_| busy())?
    {
        return Err(busy());
    }
    note(install, Stage::RequestStarted)?;
    let result: Result<(), Error> = (|| {
        let install_script = if install {
            Some(option_env!("KIRIOS_VM_INSTALL").ok_or_else(unsupported)?)
        } else {
            None
        };
        let install_log = if install {
            Some(
                OpenOptions::new()
                    .append(true)
                    .create(true)
                    .mode(0o600)
                    .custom_flags(libc::O_NOFOLLOW)
                    .open(Path::new(RUNTIME).join("install.log"))
                    .map_err(|_| busy())?,
            )
        } else {
            None
        };
        if let Some(log) = &install_log {
            let m = log.metadata().map_err(|_| permission())?;
            if !m.is_file() || m.uid() != 0 || m.nlink() != 1 || m.mode() & 0o077 != 0 {
                return Err(permission());
            }
        }
        // The media fixes the installed closures. A plan cannot switch them or
        // silently request a desktop from the accepted console-only image.
        if !parse_plan(&bytes)?
            .fixed_media_profile(option_env!("KIRIOS_VM_DESKTOP") == Some("true"))
        {
            return Err(unsupported());
        }
        // Full target verification is performed before the timed destructive review.
        if let Some(script) = install_script {
            println!("Verifying complete offline VM system closures before review...");
            note(install, Stage::ClosuresVerificationStarted)?;
            stage(script, "prepare", None, install_log.as_ref().expect("log"))?;
            note(install, Stage::ClosuresVerified)?;
        }
        let session = collect_review(&bytes)?;
        if install && !session.fixed_install_account() {
            return Err(unsupported());
        }
        vm_disk(session.selected_disk(), session.has_descendants())?;
        let before = session.selected_disk().clone();
        let operations = script_bytes(script)?;
        let script_hash = format!("{:x}", Sha256::digest(&operations));
        let install_operations = install_script.map(script_bytes).transpose()?;
        let install_hash = install_operations
            .as_ref()
            .map(|b| format!("{:x}", Sha256::digest(b)));
        let expected = if let Some(hash) = &install_hash {
            format!(
                "INSTALL-VM {} {}",
                phrase(&session, &script_hash)
                    .strip_prefix("FORMAT-VM ")
                    .expect("phrase"),
                hash
            )
        } else {
            phrase(&session, &script_hash)
        };
        if let Some(hash) = &install_hash {
            install_journal::event(
                Stage::ReviewStarted,
                Some(session.journal_binding(script_hash.clone(), hash.clone())),
                None,
            )?;
        }
        let mut preview = session.preview();
        preview.confirmation_phrase = expected.clone();
        preview.data_loss_warning = "Formatting will ERASE ALL DATA on the selected VM disk after exact consent. No OS is installed by this command.";
        preview.layout_preview = [
            "GPT with 1 GiB FAT32 ESP; reserved for later Limine installation.",
            "Remaining space Btrfs with @root, @home and @nix subvolumes.",
            "Pinned Disko format stage only; no destroy, persistent mount or OS install stage.",
        ];
        if install {
            preview.data_loss_warning = "Installation ERASES ALL DATA on the selected fixed VM disk, then installs the prebuilt KiriOS system and Limine.";
            preview.layout_preview[0] =
                "GPT with 1 GiB FAT32 ESP containing the installed Limine bootloader.";
            preview.layout_preview[2] = "Install the prebuilt current and initial recovery systems, with protected runtime account input.";
        }
        let mut tty = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open("/dev/tty")
            .map_err(|_| consent())?;
        if !tty.is_terminal() {
            return Err(consent());
        }
        writeln!(tty, "Kiri Setup — DESTRUCTIVE disposable-VM operation\n{}\nExact pinned Disko format script (SHA-256 {}):\n{}\nWARNING: ERASES THE SELECTED VM DISK.\nType exactly: {}\n{}", serde_json::to_string_pretty(&preview).expect("preview"), script_hash, std::str::from_utf8(&operations).expect("checked script"), expected, if install { "Runtime account input follows; destructive confirmation is requested afterward." } else { "VM format confirmation (3 minutes; Enter cancels):" }).map_err(|_| consent())?;
        let credential = if install {
            writeln!(tty, "INSTALL MODE: after formatting, install the prebuilt current and initial recovery generations, set the local account, and install Limine.\nExact fixed installation script (SHA-256 {}):\n{}", install_hash.as_ref().expect("hash"), std::str::from_utf8(install_operations.as_ref().expect("script")).expect("UTF-8")).map_err(|_| consent())?;
            let credential = password(&mut tty)?;
            writeln!(tty, "WARNING: ERASES ALL DATA on the selected VM disk and installs KiriOS.\nType exactly: {}\nVM install confirmation (3 minutes; Enter cancels):", expected).map_err(|_| consent())?;
            Some(credential)
        } else {
            None
        };
        tty.flush().map_err(|_| consent())?;
        let response = read_bounded(tty.as_raw_fd(), 512, Duration::from_secs(180), true)?;
        if response != expected.as_bytes() {
            return Err(consent());
        }
        let source = verified_source(&format!("{}-linux", std::env::consts::ARCH))?;
        let opened = open_disk(&before)?;
        let fresh = hardware_probe()?;
        let old_phrase = session.preview().confirmation_phrase;
        let checked = session.complete(&bytes, &source, &fresh, &old_phrase, true)?;
        if script_bytes(script)? != operations {
            return Err(unsupported());
        }
        if install_script.map(script_bytes).transpose()? != install_operations {
            return Err(unsupported());
        }
        // No existing layout can be overwritten, even after correct consent.
        let final_disk = fresh
            .disks
            .iter()
            .find(|d| d.path == TARGET)
            .ok_or_else(disk_changed)?;
        vm_disk(
            final_disk,
            fresh
                .disks
                .iter()
                .any(|d| d.parent.as_deref() == Some("sda")),
        )?;
        note(install, Stage::ConsentVerified)?;
        let mut marker = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(Path::new(RUNTIME).join("format-attempted.json"))
            .map_err(|_| busy())?;
        writeln!(marker, "{}", serde_json::json!({"schemaVersion":1,"planSha256":checked.plan_sha256,"scriptSha256":script_hash,"stage":"format-attempted","operation":if install { "install" } else { "format" },"installScriptSha256":install_hash,"automaticRetryAllowed":false})).map_err(|_| failed())?;
        marker.sync_all().map_err(|_| failed())?;
        let log = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(Path::new(RUNTIME).join("format.log"))
            .map_err(|_| failed())?;
        if install {
            let mut plan = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW)
                .open(Path::new(RUNTIME).join("install-plan.json"))
                .map_err(|_| failed())?;
            plan.write_all(&bytes).map_err(|_| failed())?;
            plan.sync_all().map_err(|_| failed())?;
        }
        note(install, Stage::FormatStarted)?;
        drop(opened);
        let status = Command::new(option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout"))
            .args(["--signal=TERM", "--kill-after=5s", "180s", script])
            .env_clear()
            .env("PATH", "/run/current-system/sw/bin")
            .env("HOME", "/var/empty")
            .env("LC_ALL", "C")
            .env("TMPDIR", RUNTIME)
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone().map_err(|_| failed())?))
            .stderr(Stdio::from(log))
            .status()
            .map_err(|_| failed())?;
        if !status.success() {
            return Err(failed());
        }
        verify_layout(&before, &hardware_probe()?)?;
        note(install, Stage::FormatVerified)?;
        if let Some(script) = install_script {
            note(install, Stage::InstallStarted)?;
            stage(
                script,
                "install",
                credential.as_ref(),
                install_log.as_ref().expect("log"),
            )?;
            println!(
                "VM installation verified; Limine current and initial recovery generations are ready. Remove the ISO before reboot. Automatic retry is disabled."
            );
            return Ok(());
        }
        println!(
            "VM layout formatted and verified. No OS installed; installation remains unavailable. Automatic retry is disabled."
        );
        Ok(())
    })();
    if install {
        match &result {
            Ok(()) => install_journal::event(Stage::Completed, None, None)?,
            Err(error) => install_journal::event(Stage::Failed, None, Some(error.exit))?,
        }
    }
    result
}

fn note(install: bool, stage: Stage) -> Result<(), Error> {
    if install {
        install_journal::event(stage, None, None)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    #[test]
    fn credential_policy_rejects_control_delimiters_short_and_oversized_input() {
        assert!(valid_password(b"long runtime passphrase"));
        for bytes in [
            b"short".as_slice(),
            b"long:password",
            b"long\npassword",
            b"long\0password",
            &[b'x'; 129],
        ] {
            assert!(!valid_password(bytes));
        }
    }

    #[test]
    fn fixed_vm_policy_rejects_foreign_existing_and_in_use_disks() {
        let base: BlockDevice = serde_json::from_str(include_str!(
            "../../../tests/fixtures/hardware/qemu-target.json"
        ))
        .unwrap();
        assert!(vm_disk(&base, false).is_ok());
        assert_eq!(vm_disk(&base, true).unwrap_err().exit, 5);
        for field in [
            "path",
            "serial",
            "model",
            "size",
            "address",
            "byId",
            "filesystem",
            "mount",
            "holder",
            "readonly",
            "removable",
            "parent",
        ] {
            let mut disk = base.clone();
            match field {
                "path" => disk.path = "/dev/sdb".into(),
                "serial" => disk.serial = Some("foreign".into()),
                "model" => disk.model = Some("physical disk".into()),
                "size" => disk.size_bytes += 512,
                "address" => disk.major_minor = "8:16".into(),
                "byId" => disk.by_id.clear(),
                "filesystem" => disk.filesystem = Some("ext4".into()),
                "mount" => disk.mountpoints.push("/mounted".into()),
                "holder" => disk.holders.push("dm-0".into()),
                "readonly" => disk.read_only = true,
                "removable" => disk.removable = true,
                "parent" => disk.parent = Some("sdb".into()),
                _ => unreachable!(),
            }
            assert_eq!(vm_disk(&disk, false).unwrap_err().exit, 5, "{field}");
        }
    }

    #[test]
    fn post_format_verification_rejects_wrong_filesystems_mounts_and_replacement() {
        let base: BlockDevice = serde_json::from_str(include_str!(
            "../../../tests/fixtures/hardware/qemu-target.json"
        ))
        .unwrap();
        let children: Vec<_> = [("sda1", "vfat", 1 << 30), ("sda2", "btrfs", 15 << 30)]
            .into_iter()
            .map(|(name, format, size)| {
                let mut d = base.clone();
                d.name = name.into();
                d.path = format!("/dev/{name}");
                d.parent = Some("sda".into());
                d.kind = "part".into();
                d.filesystem = Some(format.into());
                d.size_bytes = size;
                d
            })
            .collect();
        let mut probe = HardwareProbe {
            system: "x86_64-linux".into(),
            uefi: true,
            secure_boot: "disabled".into(),
            virtual_machine: Some("kvm".into()),
            container: false,
            disks: vec![base.clone()],
            install_allowed: false,
        };
        probe.disks.extend(children);
        assert!(verify_layout(&base, &probe).is_ok());
        probe.disks[1].filesystem = Some("ext4".into());
        assert_eq!(verify_layout(&base, &probe).unwrap_err().exit, 10);
        probe.disks[1].filesystem = Some("vfat".into());
        probe.disks[2].mountpoints.push("/unexpected".into());
        assert_eq!(verify_layout(&base, &probe).unwrap_err().exit, 10);
        probe.disks[2].mountpoints.clear();
        probe.disks[0].serial = Some("replacement".into());
        assert_eq!(verify_layout(&base, &probe).unwrap_err().exit, 10);
    }

    #[test]
    fn bounded_requests_timeout_and_reject_oversize_and_multiline_consent() {
        let (reader, mut writer) = UnixStream::pair().unwrap();
        assert_eq!(
            read_bounded(reader.as_raw_fd(), 20, Duration::from_millis(10), false)
                .unwrap_err()
                .exit,
            7
        );
        writer.write_all(b"12345").unwrap();
        assert_eq!(
            read_bounded(reader.as_raw_fd(), 4, Duration::from_secs(1), false)
                .unwrap_err()
                .exit,
            8
        );
        writer.write_all(b"yes\nextra\n").unwrap();
        assert_eq!(
            read_bounded(reader.as_raw_fd(), 100, Duration::from_secs(1), true)
                .unwrap_err()
                .exit,
            7
        );
    }

    #[test]
    fn process_lock_and_symlink_rejection_do_not_allow_reentry() {
        let root = std::env::temp_dir().join(format!("kirios-lock-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let first = lock(&root.join("lock")).unwrap();
        assert_eq!(lock(&root.join("lock")).unwrap_err().exit, 11);
        drop(first);
        assert!(lock(&root.join("lock")).is_ok());
        std::os::unix::fs::symlink("lock", root.join("symlink")).unwrap();
        assert_eq!(lock(&root.join("symlink")).unwrap_err().exit, 11);
        fs::remove_dir_all(root).unwrap();
    }
}
