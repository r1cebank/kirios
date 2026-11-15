//! Read-only InstallPlan v2 validation. No serialized value authorizes writes.
use crate::preflight::{is_hex_digest, is_sha256_sri};
use crate::{BlockDevice, Error, HardwareProbe, hardware_probe, validate_metadata};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Take};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

pub const MAX_PLAN_BYTES: usize = 32768;
const REVIEW_LIFETIME: Duration = Duration::from_secs(180);
const SOURCE_ROOT: &str = "/etc/kirios/install-source";
const SOURCE_ASSURANCE: &str = "iso-pinned-development-source-verified; unsigned";

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InstallPlan {
    schema_version: u8,
    release: Release,
    target: Target,
    disk: Disk,
    account: Account,
    features: Features,
}

impl InstallPlan {
    pub(crate) fn fixed_media_profile(&self, desktop: bool) -> bool {
        self.features.desktop == desktop
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Release {
    source_nar_hash: String,
    flake_lock_sha256: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Target {
    host_profile: String,
    architecture: String,
    uefi: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Disk {
    by_id_path: String,
    model: String,
    serial: String,
    size_bytes: u64,
    erase: bool,
    layout: String,
    filesystem: String,
    encryption: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Account {
    username: String,
    hostname: String,
    locale: String,
    timezone: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Features {
    desktop: bool,
    developer: bool,
    gaming: bool,
}

fn invalid_plan() -> Error {
    Error::new(
        8,
        "E_PLAN_INVALID",
        "Plan is malformed or requests unsupported fields or choices.",
    )
}
fn invalid_source() -> Error {
    Error::new(
        8,
        "E_SOURCE_INVALID",
        "Development source, lock or ISO trust metadata does not match.",
    )
}
fn changed_disk() -> Error {
    Error::new(
        5,
        "E_DISK_CHANGED",
        "Selected disk is missing, ambiguous, unsafe or differs from the reviewed identity.",
    )
}
fn confirmation() -> Error {
    Error::new(
        7,
        "E_CONFIRMATION_REQUIRED",
        "Consent requires a live terminal, an exact phrase and an unexpired unchanged review.",
    )
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value.as_bytes()[0].is_ascii_lowercase()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
}

fn username(value: &str) -> bool {
    identifier(value)
        && !value.starts_with("systemd-")
        && !value.starts_with("nixbld")
        && ![
            "root",
            "nixos",
            "nobody",
            "daemon",
            "bin",
            "sys",
            "sync",
            "games",
            "man",
            "lp",
            "mail",
            "news",
            "uucp",
            "proxy",
            "www-data",
            "backup",
            "list",
            "irc",
            "gnats",
            "dbus",
            "sshd",
            "polkituser",
            "networkmanager",
        ]
        .contains(&value)
}

fn hostname(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 63
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value.as_bytes()[value.len() - 1].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !["localhost", "kirios-live"].contains(&value)
}

fn label(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.trim() == value
        && value.bytes().all(|b| (b' '..=b'~').contains(&b))
}

fn by_id(value: &str) -> bool {
    value.strip_prefix("/dev/disk/by-id/").is_some_and(|name| {
        !name.is_empty()
            && name.len() <= 200
            && name != "."
            && name != ".."
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_+:.=-".contains(&b))
            && !name.rsplit_once("-part").is_some_and(|(_, suffix)| {
                !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
            })
    })
}

pub fn parse_plan(bytes: &[u8]) -> Result<InstallPlan, Error> {
    if bytes.len() > MAX_PLAN_BYTES {
        return Err(invalid_plan());
    }
    // Typed deserialization rejects duplicate keys as well as unknown fields.
    let plan: InstallPlan = serde_json::from_slice(bytes).map_err(|_| invalid_plan())?;
    let matching_profile = matches!(
        (
            plan.target.host_profile.as_str(),
            plan.target.architecture.as_str(),
            plan.features.desktop
        ),
        ("vm-test", "x86_64-linux", false)
            | ("arm-vm", "aarch64-linux", false)
            | ("vm-desktop", "x86_64-linux", true)
    );
    if plan.schema_version != 2
        || !matching_profile
        || !plan.target.uefi
        || !is_sha256_sri(&plan.release.source_nar_hash)
        || !is_hex_digest(&plan.release.flake_lock_sha256, 64)
        || !by_id(&plan.disk.by_id_path)
        || !label(&plan.disk.model)
        || !label(&plan.disk.serial)
        || !(16 * 1024_u64.pow(3)..=9_007_199_254_740_991).contains(&plan.disk.size_bytes)
        || !plan.disk.erase
        || plan.disk.layout != "gpt-esp1g-btrfs-v1"
        || plan.disk.filesystem != "btrfs"
        || plan.disk.encryption != "none"
        || !username(&plan.account.username)
        || !hostname(&plan.account.hostname)
        || plan.account.locale != "en_US.UTF-8"
        || !["UTC", "Asia/Tokyo"].contains(&plan.account.timezone.as_str())
        || plan.features.developer
        || plan.features.gaming
    {
        return Err(invalid_plan());
    }
    Ok(plan)
}

/// User input is a bounded regular file, opened without following symlinks or
/// blocking on a substituted FIFO. No input contents or paths enter errors.
pub fn read_plan(path: &Path) -> Result<Vec<u8>, Error> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| invalid_plan())?;
    if !file.metadata().map_err(|_| invalid_plan())?.is_file() {
        return Err(invalid_plan());
    }
    bounded(file, MAX_PLAN_BYTES).map_err(|_| invalid_plan())
}

fn bounded(file: File, maximum: usize) -> std::io::Result<Vec<u8>> {
    let mut reader: Take<File> = file.take((maximum + 1) as u64);
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    if bytes.len() > maximum {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

/// Only the collector constructs this trust anchor. Never deserialize one from
/// user input, a preview or an untrusted release manifest.
pub struct VerifiedSource {
    source_nar_hash: String,
    lock_sha256: String,
}

impl VerifiedSource {
    fn from_observations(
        metadata: &[u8],
        lock: &[u8],
        system: &str,
        actual_nar: &str,
    ) -> Result<Self, Error> {
        let meta = validate_metadata(metadata, lock, system).map_err(|_| invalid_source())?;
        if meta.source_nar_hash != actual_nar {
            return Err(invalid_source());
        }
        Ok(Self {
            source_nar_hash: meta.source_nar_hash,
            lock_sha256: meta.lock_sha256,
        })
    }
}

pub fn verified_source(system: &str) -> Result<VerifiedSource, Error> {
    // Fixed root-owned ISO paths only. This hashes files; it never evaluates Nix
    // expressions, downloads sources or builds a target. Clear user Nix config.
    let read = |path, maximum| {
        File::open(path)
            .and_then(|file| bounded(file, maximum))
            .map_err(|_| invalid_source())
    };
    let metadata = read("/etc/kirios/installer-source.json", 16384)?;
    let lock = read("/etc/kirios/installer-flake.lock", 1024 * 1024)?;
    let source = fs::canonicalize(SOURCE_ROOT).map_err(|_| invalid_source())?;
    if source.parent() != Some(Path::new("/nix/store")) || !source.is_dir() {
        return Err(invalid_source());
    }
    let source_lock = File::open(source.join("flake.lock"))
        .and_then(|file| bounded(file, 1024 * 1024))
        .map_err(|_| invalid_source())?;
    if source_lock != lock {
        return Err(invalid_source());
    }
    let source_path = source.to_str().ok_or_else(invalid_source)?;
    let result = Command::new(option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout"))
        .args([
            "--signal=TERM",
            "--kill-after=2s",
            "12s",
            option_env!("KIRIOS_NIX").unwrap_or("/usr/bin/nix"),
        ])
        .args([
            "--extra-experimental-features",
            "nix-command",
            "--offline",
            "hash",
            "path",
            "--type",
            "sha256",
            "--sri",
            source_path,
        ])
        .env_clear()
        .env("LC_ALL", "C")
        .env("HOME", "/var/empty")
        .env("NIX_USER_CONF_FILES", "/dev/null")
        .output()
        .map_err(|_| invalid_source())?;
    if !result.status.success() || result.stdout.len() > 128 {
        return Err(invalid_source());
    }
    let hash = String::from_utf8(result.stdout).map_err(|_| invalid_source())?;
    VerifiedSource::from_observations(&metadata, &lock, system, hash.trim())
}

fn fingerprint(domain: &[u8], value: &impl Serialize) -> String {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update([0]);
    hash.update(serde_json::to_vec(value).expect("fixed typed JSON model"));
    format!("{:x}", hash.finalize())
}

fn validate<'a>(
    plan: &InstallPlan,
    source: &VerifiedSource,
    hardware: &'a HardwareProbe,
) -> Result<&'a BlockDevice, Error> {
    if plan.release.source_nar_hash != source.source_nar_hash
        || plan.release.flake_lock_sha256 != source.lock_sha256
    {
        return Err(invalid_source());
    }
    if hardware.system != plan.target.architecture
        || !["x86_64-linux", "aarch64-linux"].contains(&hardware.system.as_str())
        || hardware.virtual_machine.as_deref() != Some("kvm")
        || hardware.container
        || !hardware.uefi
        || hardware.secure_boot == "enabled"
    {
        return Err(Error::new(
            3,
            "E_UNSUPPORTED",
            "Plan review is limited to x86_64 or aarch64 KVM/UEFI; enabled Secure Boot is unsupported.",
        ));
    }
    let mut matches = hardware
        .disks
        .iter()
        .filter(|d| d.by_id.contains(&plan.disk.by_id_path));
    let disk = matches.next().ok_or_else(changed_disk)?;
    if matches.next().is_some()
        || !disk.eligible_for_review
        || !disk.exclusion_reasons.is_empty()
        || disk.model.as_deref() != Some(&plan.disk.model)
        || disk.serial.as_deref() != Some(&plan.disk.serial)
        || disk.size_bytes != plan.disk.size_bytes
        || disk.kind != "disk"
        || disk.parent.is_some()
        || disk.read_only
        || disk.removable
        || !disk.mountpoints.is_empty()
        || !disk.holders.is_empty()
    {
        return Err(changed_disk());
    }
    Ok(disk)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanPreview<'a> {
    pub plan: &'a InstallPlan,
    pub plan_sha256: &'a str,
    pub disk_observation_sha256: &'a str,
    pub disk_observation: &'a DiskObservation,
    pub confirmation_phrase: String,
    pub layout_preview: [&'static str; 3],
    pub data_loss_warning: &'static str,
    pub source_assurance: &'static str,
    pub install_allowed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskObservation {
    selected: BlockDevice,
    descendants: Vec<BlockDevice>,
}

fn observation(disk: &BlockDevice, hardware: &HardwareProbe) -> DiskObservation {
    let mut names = BTreeSet::from([disk.name.clone()]);
    loop {
        let before = names.len();
        for device in &hardware.disks {
            if device.parent.as_ref().is_some_and(|p| names.contains(p)) {
                names.insert(device.name.clone());
            }
        }
        if names.len() == before {
            break;
        }
    }
    let mut descendants: Vec<_> = hardware
        .disks
        .iter()
        .filter(|d| d.name != disk.name && names.contains(&d.name))
        .cloned()
        .collect();
    descendants.sort_by(|a, b| a.name.cmp(&b.name));
    DiskObservation {
        selected: disk.clone(),
        descendants,
    }
}

/// Private state cannot be reconstructed from preview JSON. Consuming complete
/// invalidates the session even after a failed attempt; there is no token file.
pub struct ReviewSession {
    plan: InstallPlan,
    plan_sha256: String,
    disk_observation_sha256: String,
    observation: DiskObservation,
    started: Instant,
}

impl ReviewSession {
    pub(crate) fn journal_binding(
        &self,
        format: String,
        install: String,
    ) -> crate::install_journal::Binding {
        crate::install_journal::Binding {
            plan_sha256: self.plan_sha256.clone(),
            source_nar_hash: self.plan.release.source_nar_hash.clone(),
            lock_sha256: self.plan.release.flake_lock_sha256.clone(),
            format_script_sha256: format,
            install_script_sha256: install,
        }
    }
    pub(crate) fn fixed_install_account(&self) -> bool {
        self.plan.account.username == "kirios"
            && self.plan.account.hostname == "kirios-vm"
            && self.plan.account.locale == "en_US.UTF-8"
            && self.plan.account.timezone == "UTC"
    }

    pub(crate) fn selected_disk(&self) -> &BlockDevice {
        &self.observation.selected
    }

    pub(crate) fn has_descendants(&self) -> bool {
        !self.observation.descendants.is_empty()
    }

    pub fn begin(
        bytes: &[u8],
        source: &VerifiedSource,
        hardware: &HardwareProbe,
    ) -> Result<Self, Error> {
        let plan = parse_plan(bytes)?;
        let disk = validate(&plan, source, hardware)?;
        let observation = observation(disk, hardware);
        Ok(Self {
            plan_sha256: fingerprint(b"kirios-install-plan-v2", &plan),
            disk_observation_sha256: fingerprint(b"kirios-disk-observation-v1", &observation),
            observation,
            plan,
            started: Instant::now(),
        })
    }

    pub fn preview(&self) -> PlanPreview<'_> {
        PlanPreview {
            plan: &self.plan,
            plan_sha256: &self.plan_sha256,
            disk_observation_sha256: &self.disk_observation_sha256,
            disk_observation: &self.observation,
            confirmation_phrase: format!(
                "ERASE {} {}",
                self.plan
                    .disk
                    .by_id_path
                    .strip_prefix("/dev/disk/by-id/")
                    .expect("validated by-id"),
                self.plan_sha256
            ),
            layout_preview: [
                "Proposed: replace partition table with GPT.",
                "Proposed: 1 GiB FAT32 EFI System Partition for Limine.",
                "Proposed: remaining space Btrfs; no encryption. Disko diff pending M1-04.",
            ],
            data_loss_warning: "A future installation would ERASE ALL DATA on this disk. This review writes nothing and grants no installation permission.",
            source_assurance: SOURCE_ASSURANCE,
            install_allowed: false,
        }
    }

    pub fn complete(
        self,
        bytes: &[u8],
        source: &VerifiedSource,
        hardware: &HardwareProbe,
        phrase: &str,
        terminal: bool,
    ) -> Result<ConsentChecked, Error> {
        self.complete_at(bytes, source, hardware, phrase, terminal, Instant::now())
    }

    fn complete_at(
        self,
        bytes: &[u8],
        source: &VerifiedSource,
        hardware: &HardwareProbe,
        phrase: &str,
        terminal: bool,
        now: Instant,
    ) -> Result<ConsentChecked, Error> {
        if !terminal
            || now
                .checked_duration_since(self.started)
                .is_none_or(|age| age >= REVIEW_LIFETIME)
            || phrase != self.preview().confirmation_phrase
        {
            return Err(confirmation());
        }
        let plan = parse_plan(bytes)?;
        if fingerprint(b"kirios-install-plan-v2", &plan) != self.plan_sha256 {
            return Err(confirmation());
        }
        let disk = validate(&plan, source, hardware)?;
        if fingerprint(b"kirios-disk-observation-v1", &observation(disk, hardware))
            != self.disk_observation_sha256
        {
            return Err(changed_disk());
        }
        Ok(ConsentChecked {
            plan_sha256: self.plan_sha256,
            consent_checked: true,
            install_allowed: false,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentChecked {
    pub plan_sha256: String,
    pub consent_checked: bool,
    pub install_allowed: bool,
}

pub fn collect_review(bytes: &[u8]) -> Result<ReviewSession, Error> {
    parse_plan(bytes)?;
    let hardware = hardware_probe()?;
    let source = verified_source(&hardware.system)?;
    ReviewSession::begin(bytes, &source, &hardware)
}

#[cfg(test)]
#[path = "install_plan_tests.rs"]
mod tests;
