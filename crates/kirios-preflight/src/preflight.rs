use crate::{Error, HardwareProbe, hardware_probe, output};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pass,
    Fail,
    Unknown,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: &'static str,
    pub status: CheckStatus,
    pub message: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preflight {
    pub hardware: HardwareProbe,
    pub checks: Vec<Check>,
    pub checks_passed: bool,
    pub install_allowed: bool,
    pub source_assurance: &'static str,
}

impl Preflight {
    pub fn error(&self) -> Option<Error> {
        let failed = |name| {
            self.checks
                .iter()
                .any(|c| c.id == name && c.status != CheckStatus::Pass)
        };
        if failed("sourceMetadata") {
            Some(Error::new(
                8,
                "E_SOURCE_INVALID",
                "Embedded source metadata/lock validation failed.",
            ))
        } else if failed("uefi") || failed("architecture") {
            Some(Error::new(
                3,
                "E_UNSUPPORTED",
                "This installer requires a supported architecture and UEFI.",
            ))
        } else if failed("disks") {
            Some(Error::new(
                8,
                "E_NO_REVIEW_DISK",
                "No disk passes the preliminary review policy.",
            ))
        } else if !self.checks_passed {
            Some(Error::new(
                6,
                "E_PREFLIGHT_BLOCKED",
                "Network, source, cache or synchronized-clock checks are unavailable.",
            ))
        } else {
            None
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Metadata {
    schema_version: u8,
    development_image: bool,
    pub(crate) source_nar_hash: String,
    pub(crate) lock_sha256: String,
    nixpkgs_flake_sha256: String,
    inputs: BTreeMap<String, String>,
    system: String,
    live_bootloader: String,
    installed_bootloader: String,
    secure_boot_supported: bool,
    installer_stage: String,
}

fn source_error() -> Error {
    Error::new(
        8,
        "E_SOURCE_INVALID",
        "Embedded source metadata/lock validation failed.",
    )
}
fn is_revision(value: &str) -> bool {
    is_hex_digest(value, 40)
}

pub(crate) fn is_hex_digest(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn is_sha256_sri(value: &str) -> bool {
    value.strip_prefix("sha256-").is_some_and(|sri| {
        sri.len() == 44
            && sri.ends_with('=')
            && sri.as_bytes()[..42]
                .iter()
                .all(|b| b.is_ascii_alphanumeric() || b"+/".contains(b))
            && b"AEIMQUYcgkosw048".contains(&sri.as_bytes()[42])
    })
}

pub fn validate_metadata(metadata: &[u8], lock: &[u8], system: &str) -> Result<Metadata, Error> {
    if metadata.len() > 16384 || lock.len() > 1024 * 1024 {
        return Err(source_error());
    }
    let meta: Metadata = serde_json::from_slice(metadata).map_err(|_| source_error())?;
    let locked: serde_json::Value = serde_json::from_slice(lock).map_err(|_| source_error())?;
    if meta.schema_version != 1
        || !meta.development_image
        || meta.system != system
        || !matches!(
            (system, meta.installer_stage.as_str()),
            ("x86_64-linux", "M1-06-vm-journal" | "M2-desktop-vm")
                | ("aarch64-linux", "M1-07-arm-vm-journal")
        )
        || meta.secure_boot_supported
        || meta.live_bootloader != "upstream-grub-efi"
        || meta.installed_bootloader != "limine"
        || !is_sha256_sri(&meta.source_nar_hash)
        || meta.lock_sha256 != format!("{:x}", Sha256::digest(lock))
        || !is_hex_digest(&meta.nixpkgs_flake_sha256, 64)
        || meta.inputs.len() != 3
    {
        return Err(source_error());
    }
    for name in ["nixpkgs", "home-manager", "disko"] {
        let revision = meta.inputs.get(name).ok_or_else(source_error)?;
        if !is_revision(revision)
            || locked["nodes"][name]["locked"]["rev"].as_str() != Some(revision.as_str())
        {
            return Err(source_error());
        }
    }
    Ok(meta)
}

pub trait Transport {
    fn network_connected(&self) -> Option<bool>;
    fn clock_synchronized(&self) -> Option<bool>;
    fn dns(&self, hostname: &str) -> bool;
    fn https(&self, url: &str) -> Option<String>;
}

struct SystemTransport;
impl Transport for SystemTransport {
    fn network_connected(&self) -> Option<bool> {
        output(
            option_env!("KIRIOS_NMCLI").unwrap_or("/usr/bin/nmcli"),
            &["-t", "-f", "STATE", "general"],
        )
        .map(|s| s.trim() == "connected")
    }
    fn clock_synchronized(&self) -> Option<bool> {
        output(
            option_env!("KIRIOS_TIMEDATECTL").unwrap_or("/usr/bin/timedatectl"),
            &["show", "--property=NTPSynchronized", "--value"],
        )
        .and_then(|s| match s.trim() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        })
    }
    fn dns(&self, hostname: &str) -> bool {
        output(
            option_env!("KIRIOS_GETENT").unwrap_or("/usr/bin/getent"),
            &["ahosts", hostname],
        )
        .is_some_and(|s| !s.trim().is_empty())
    }
    fn https(&self, url: &str) -> Option<String> {
        output(
            option_env!("KIRIOS_CURL").unwrap_or("/usr/bin/curl"),
            &[
                "--disable",
                "--silent",
                "--show-error",
                "--fail",
                "--proto",
                "=https",
                "--tlsv1.2",
                "--connect-timeout",
                "4",
                "--max-time",
                "8",
                "--max-filesize",
                "131072",
                url,
            ],
        )
    }
}

fn check(
    id: &'static str,
    value: Option<bool>,
    success: &'static str,
    failure: &'static str,
) -> Check {
    Check {
        id,
        status: match value {
            Some(true) => CheckStatus::Pass,
            Some(false) => CheckStatus::Fail,
            None => CheckStatus::Unknown,
        },
        message: if value == Some(true) {
            success
        } else {
            failure
        },
    }
}

pub fn run_preflight(
    hardware: HardwareProbe,
    metadata: &[u8],
    lock: &[u8],
    transport: &impl Transport,
) -> Preflight {
    let source = validate_metadata(metadata, lock, &hardware.system);
    let network = transport.network_connected();
    let dns = network == Some(true)
        && transport.dns("cache.nixos.org")
        && transport.dns("raw.githubusercontent.com");
    let cache = if dns {
        transport
            .https("https://cache.nixos.org/nix-cache-info")
            .is_some_and(|body| body.lines().any(|line| line == "StoreDir: /nix/store"))
    } else {
        false
    };
    let source_https = if dns {
        source.as_ref().is_ok_and(|meta| {
            let url = format!(
                "https://raw.githubusercontent.com/NixOS/nixpkgs/{}/flake.nix",
                meta.inputs["nixpkgs"]
            );
            transport.https(&url).is_some_and(|body| {
                format!("{:x}", Sha256::digest(body.as_bytes())) == meta.nixpkgs_flake_sha256
            })
        })
    } else {
        false
    };
    let checks = vec![
        check(
            "architecture",
            Some(["x86_64-linux", "aarch64-linux"].contains(&hardware.system.as_str())),
            "Supported Linux architecture.",
            "Unsupported Linux architecture.",
        ),
        check(
            "uefi",
            Some(hardware.uefi),
            "Booted with UEFI.",
            "UEFI is required.",
        ),
        check(
            "sourceMetadata",
            Some(source.is_ok()),
            "Embedded lock and input revisions match; provenance only.",
            "Embedded metadata is missing or inconsistent.",
        ),
        check(
            "network",
            network,
            "NetworkManager reports connected.",
            "NetworkManager is disconnected or unavailable.",
        ),
        check(
            "clock",
            transport.clock_synchronized(),
            "System clock is synchronized.",
            "Clock synchronization is required; inspect timedatectl.",
        ),
        check(
            "dns",
            Some(dns),
            "Cache and source hostnames resolve.",
            "Cache/source DNS unavailable or network disconnected.",
        ),
        check(
            "cacheHttps",
            Some(cache),
            "Cache metadata available over verified HTTPS.",
            "Cache HTTPS or cache metadata validation failed.",
        ),
        check(
            "sourceHttps",
            Some(source_https),
            "Pinned Nixpkgs flake file matches over verified HTTPS.",
            "Pinned Nixpkgs HTTPS fetch or file fingerprint failed.",
        ),
        check(
            "disks",
            Some(hardware.disks.iter().any(|d| d.eligible_for_review)),
            "A disk is available for later explicit review.",
            "No disk passes preliminary review; inspect exclusions.",
        ),
    ];
    let checks_passed = checks.iter().all(|c| c.status == CheckStatus::Pass);
    Preflight {
        hardware,
        checks,
        checks_passed,
        install_allowed: false,
        source_assurance: "development-provenance-only; full source verification requires plan validation",
    }
}

pub fn collect_preflight() -> Result<Preflight, Error> {
    let hardware = hardware_probe()?;
    let metadata = fs::read("/etc/kirios/installer-source.json").unwrap_or_default();
    let lock = fs::read("/etc/kirios/installer-flake.lock").unwrap_or_default();
    Ok(run_preflight(hardware, &metadata, &lock, &SystemTransport))
}

#[cfg(test)]
mod tests {
    use super::*;
    // Nixpkgs legitimately has comments before its opening attribute set.
    const SOURCE_FLAKE: &str = "# Nixpkgs flake fixture\n# Comment before the expression.\n{ }\n";
    struct Fake {
        online: bool,
        clock: Option<bool>,
        tls: bool,
    }
    impl Transport for Fake {
        fn network_connected(&self) -> Option<bool> {
            Some(self.online)
        }
        fn clock_synchronized(&self) -> Option<bool> {
            self.clock
        }
        fn dns(&self, _: &str) -> bool {
            self.online
        }
        fn https(&self, url: &str) -> Option<String> {
            if !self.tls {
                None
            } else if url.ends_with("nix-cache-info") {
                Some("StoreDir: /nix/store\n".into())
            } else {
                Some(SOURCE_FLAKE.into())
            }
        }
    }
    fn inputs() -> (Vec<u8>, Vec<u8>) {
        let lock = include_bytes!("../../../flake.lock").to_vec();
        let locked: serde_json::Value = serde_json::from_slice(&lock).unwrap();
        let inputs: BTreeMap<_, _> = ["nixpkgs", "home-manager", "disko"]
            .iter()
            .map(|n| {
                (
                    (*n).to_owned(),
                    locked["nodes"][n]["locked"]["rev"]
                        .as_str()
                        .unwrap()
                        .to_owned(),
                )
            })
            .collect();
        let metadata = serde_json::json!({"schemaVersion":1,"developmentImage":true,"system":"x86_64-linux","installerStage":"M1-06-vm-journal","liveBootloader":"upstream-grub-efi","installedBootloader":"limine","secureBootSupported":false,"sourceNarHash":"sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=","lockSha256":format!("{:x}",Sha256::digest(&lock)),"nixpkgsFlakeSha256":format!("{:x}",Sha256::digest(SOURCE_FLAKE.as_bytes())),"inputs":inputs});
        (serde_json::to_vec(&metadata).unwrap(), lock)
    }
    fn hardware() -> HardwareProbe {
        HardwareProbe {
            system: "x86_64-linux".into(),
            uefi: true,
            secure_boot: "disabled".into(),
            virtual_machine: Some("kvm".into()),
            container: false,
            disks: vec![crate::BlockDevice {
                name: "sda".into(),
                path: "/dev/sda".into(),
                kind: "disk".into(),
                parent: None,
                major_minor: "8:0".into(),
                size_bytes: 32 << 30,
                model: Some("VM".into()),
                serial: Some("target".into()),
                filesystem: None,
                read_only: false,
                removable: false,
                mountpoints: vec![],
                by_id: vec!["/dev/disk/by-id/scsi-target".into()],
                holders: vec![],
                eligible_for_review: true,
                exclusion_reasons: vec![],
            }],
            install_allowed: false,
        }
    }
    #[test]
    fn positive_checks_never_authorize_installation() {
        let (m, l) = inputs();
        let report = run_preflight(
            hardware(),
            &m,
            &l,
            &Fake {
                online: true,
                clock: Some(true),
                tls: true,
            },
        );
        assert!(report.checks_passed);
        assert!(report.error().is_none());
        assert!(!report.install_allowed);
    }

    #[test]
    fn source_https_requires_exact_pinned_bytes_including_comments() {
        struct SourceResponse(Option<&'static str>);
        impl Transport for SourceResponse {
            fn network_connected(&self) -> Option<bool> {
                Some(true)
            }
            fn clock_synchronized(&self) -> Option<bool> {
                Some(true)
            }
            fn dns(&self, _: &str) -> bool {
                true
            }
            fn https(&self, url: &str) -> Option<String> {
                if url.ends_with("nix-cache-info") {
                    Some("StoreDir: /nix/store\n".into())
                } else {
                    self.0.map(str::to_owned)
                }
            }
        }
        let (metadata, lock) = inputs();
        for (body, expected) in [
            (Some(SOURCE_FLAKE), true),
            (Some(""), false),
            (Some("<html>error</html>"), false),
            (Some("{ altered = true; }"), false),
            (None, false),
        ] {
            let result = run_preflight(hardware(), &metadata, &lock, &SourceResponse(body));
            assert_eq!(result.checks_passed, expected);
            assert_eq!(result.error().map(|e| e.exit), (!expected).then_some(6));
            assert!(!result.install_allowed);
        }
    }
    #[test]
    fn offline_tls_and_unknown_clock_block_without_raw_diagnostics() {
        let (m, l) = inputs();
        for transport in [
            Fake {
                online: false,
                clock: Some(true),
                tls: true,
            },
            Fake {
                online: true,
                clock: Some(true),
                tls: false,
            },
            Fake {
                online: true,
                clock: None,
                tls: true,
            },
        ] {
            let report = run_preflight(hardware(), &m, &l, &transport);
            assert!(!report.checks_passed);
            assert_eq!(report.error().unwrap().exit, 6);
            assert!(!report.install_allowed);
        }
    }
    #[test]
    fn arm_metadata_requires_its_matching_vm_stage() {
        let (m, lock) = inputs();
        let mut metadata: serde_json::Value = serde_json::from_slice(&m).unwrap();
        metadata["system"] = serde_json::json!("aarch64-linux");
        let encode = |value: &serde_json::Value| serde_json::to_vec(value).unwrap();
        assert!(validate_metadata(&encode(&metadata), &lock, "aarch64-linux").is_err());
        metadata["installerStage"] = serde_json::json!("M1-07-arm-vm-journal");
        assert!(validate_metadata(&encode(&metadata), &lock, "aarch64-linux").is_ok());
        assert!(validate_metadata(&encode(&metadata), &lock, "x86_64-linux").is_err());
        metadata["system"] = serde_json::json!("riscv64-linux");
        assert!(validate_metadata(&encode(&metadata), &lock, "riscv64-linux").is_err());
    }

    #[test]
    fn desktop_media_stage_is_x86_only_and_does_not_weaken_metadata_validation() {
        let (bytes, lock) = inputs();
        let mut metadata: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        metadata["installerStage"] = serde_json::json!("M2-desktop-vm");
        assert!(
            validate_metadata(
                &serde_json::to_vec(&metadata).unwrap(),
                &lock,
                "x86_64-linux"
            )
            .is_ok()
        );
        metadata["system"] = serde_json::json!("aarch64-linux");
        assert!(
            validate_metadata(
                &serde_json::to_vec(&metadata).unwrap(),
                &lock,
                "aarch64-linux"
            )
            .is_err()
        );
        metadata["system"] = serde_json::json!("x86_64-linux");
        metadata["command"] = serde_json::json!("synthetic-canary");
        assert!(
            validate_metadata(
                &serde_json::to_vec(&metadata).unwrap(),
                &lock,
                "x86_64-linux"
            )
            .is_err()
        );
    }

    #[test]
    fn changed_lock_revision_schema_or_secret_field_rejected() {
        let (m, l) = inputs();
        assert!(validate_metadata(&m, &l, "x86_64-linux").is_ok());
        assert!(validate_metadata(&m, b"{}", "x86_64-linux").is_err());
        for (key, value) in [
            ("schemaVersion", serde_json::json!(2)),
            ("nixpkgsFlakeSha256", serde_json::json!("not-a-fingerprint")),
            ("wifiPassword", serde_json::json!("synthetic-secret-canary")),
            ("system", serde_json::json!("aarch64-linux")),
        ] {
            let mut metadata: serde_json::Value = serde_json::from_slice(&m).unwrap();
            metadata[key] = value;
            assert!(
                validate_metadata(&serde_json::to_vec(&metadata).unwrap(), &l, "x86_64-linux")
                    .is_err()
            );
        }
        let mut metadata: serde_json::Value = serde_json::from_slice(&m).unwrap();
        metadata["inputs"]["nixpkgs"] = serde_json::json!("main");
        assert!(
            validate_metadata(&serde_json::to_vec(&metadata).unwrap(), &l, "x86_64-linux").is_err()
        );
    }
}
