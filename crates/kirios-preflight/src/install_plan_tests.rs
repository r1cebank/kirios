use super::*;
use crate::assess_disks;
use serde_json::{Value, json};

fn fixture() -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/install-plan/valid-x86.json"),
    )
    .unwrap()
}

fn source() -> VerifiedSource {
    VerifiedSource {
        source_nar_hash: "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
        lock_sha256: "9b0a26060b9d85b58a0665fc61b406027afaf740950ff44263b441a36310e9a6".into(),
    }
}

fn hardware() -> HardwareProbe {
    let mut disks = vec![BlockDevice {
        name: "sda".into(),
        path: "/dev/sda".into(),
        kind: "disk".into(),
        parent: None,
        major_minor: "8:0".into(),
        size_bytes: 16 << 30,
        model: Some("QEMU HARDDISK".into()),
        serial: Some("KIRIOS_TARGET_01".into()),
        filesystem: None,
        read_only: false,
        removable: false,
        mountpoints: vec![],
        by_id: vec!["/dev/disk/by-id/scsi-0QEMU_QEMU_HARDDISK_KIRIOS_TARGET_01".into()],
        holders: vec![],
        eligible_for_review: false,
        exclusion_reasons: vec![],
    }];
    assess_disks(&mut disks);
    HardwareProbe {
        system: "x86_64-linux".into(),
        uefi: true,
        secure_boot: "disabled".into(),
        virtual_machine: Some("kvm".into()),
        container: false,
        disks,
        install_allowed: false,
    }
}

#[test]
fn schema_fixture_catalog_matches_strict_typed_parser() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/install-plan");
    let cases: Vec<Value> =
        serde_json::from_slice(&fs::read(root.join("cases.json")).unwrap()).unwrap();
    for case in cases {
        let name = case["file"].as_str().unwrap();
        let result = parse_plan(&fs::read(root.join(name)).unwrap());
        assert_eq!(result.is_ok(), case["valid"].as_bool().unwrap(), "{name}");
        if let Err(error) = result {
            assert_eq!((error.exit, error.code), (8, "E_PLAN_INVALID"));
        }
    }
}

#[test]
fn plan_identity_ignores_key_order_but_not_semantics() {
    let bytes = fixture();
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    let reordered = serde_json::to_vec(&value).unwrap();
    let first = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
    let other = ReviewSession::begin(&reordered, &source(), &hardware()).unwrap();
    assert_eq!(first.plan_sha256, other.plan_sha256);
    // A frozen protocol vector independently computed from typed field order.
    assert_eq!(
        first.plan_sha256,
        include_str!("../../../tests/fixtures/install-plan/valid-x86.sha256").trim()
    );
    let phrase = first.preview().confirmation_phrase;
    let result = first
        .complete(&reordered, &source(), &hardware(), &phrase, true)
        .unwrap();
    assert!(result.consent_checked);
    assert!(!result.install_allowed);
}

#[test]
fn source_mismatch_and_untrusted_manifests_fail_closed() {
    let bytes = fixture();
    for altered in [
        VerifiedSource {
            source_nar_hash: "sha256-BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBA=".into(),
            ..source()
        },
        VerifiedSource {
            lock_sha256: "0".repeat(64),
            ..source()
        },
    ] {
        assert_eq!(
            ReviewSession::begin(&bytes, &altered, &hardware())
                .err()
                .unwrap()
                .code,
            "E_SOURCE_INVALID"
        );
    }
    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    value["release"]["signedManifest"] = json!({"signature":"untrusted-canary"});
    assert_eq!(
        parse_plan(&serde_json::to_vec(&value).unwrap())
            .unwrap_err()
            .code,
        "E_PLAN_INVALID"
    );

    let lock = include_bytes!("../../../flake.lock");
    let locked: Value = serde_json::from_slice(lock).unwrap();
    let inputs: std::collections::BTreeMap<_, _> = ["nixpkgs", "home-manager", "disko"]
        .into_iter()
        .map(|name| (name, locked["nodes"][name]["locked"]["rev"].clone()))
        .collect();
    let metadata = json!({"schemaVersion":1,"developmentImage":true,"system":"x86_64-linux",
        "sourceNarHash":source().source_nar_hash,"lockSha256":source().lock_sha256,
        "nixpkgsFlakeSha256":"a".repeat(64),"inputs":inputs,"liveBootloader":"upstream-grub-efi",
        "installedBootloader":"limine","secureBootSupported":false,"installerStage":"M1-06-vm-journal"});
    let encoded = serde_json::to_vec(&metadata).unwrap();
    assert!(
        VerifiedSource::from_observations(
            &encoded,
            lock,
            "x86_64-linux",
            &source().source_nar_hash
        )
        .is_ok()
    );
    assert_eq!(
        VerifiedSource::from_observations(&encoded, lock, "x86_64-linux", "wrong-nar")
            .err()
            .unwrap()
            .code,
        "E_SOURCE_INVALID"
    );
    assert!(
        VerifiedSource::from_observations(
            &encoded,
            b"{}",
            "x86_64-linux",
            &source().source_nar_hash
        )
        .is_err()
    );
    let mut altered = metadata;
    altered["inputs"]["nixpkgs"] = json!("b".repeat(40));
    assert!(
        VerifiedSource::from_observations(
            &serde_json::to_vec(&altered).unwrap(),
            lock,
            "x86_64-linux",
            &source().source_nar_hash
        )
        .is_err()
    );
}

#[test]
fn wrong_nonterminal_expired_and_changed_plan_consent_are_rejected() {
    let bytes = fixture();
    for phrase in ["", "ERASE", " ERASE target", "ERASE target\n"] {
        let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
        assert_eq!(
            session
                .complete(&bytes, &source(), &hardware(), phrase, true)
                .unwrap_err()
                .exit,
            7
        );
    }
    let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
    let phrase = session.preview().confirmation_phrase;
    assert_eq!(
        session
            .complete(&bytes, &source(), &hardware(), &phrase, false)
            .unwrap_err()
            .exit,
        7
    );
    let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
    let phrase = session.preview().confirmation_phrase;
    let deadline = session.started + REVIEW_LIFETIME;
    assert_eq!(
        session
            .complete_at(&bytes, &source(), &hardware(), &phrase, true, deadline)
            .unwrap_err()
            .exit,
        7
    );
    let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
    let phrase = session.preview().confirmation_phrase;
    let mut value: Value = serde_json::from_slice(&bytes).unwrap();
    value["account"]["hostname"] = json!("changed-host");
    assert_eq!(
        session
            .complete(
                &serde_json::to_vec(&value).unwrap(),
                &source(),
                &hardware(),
                &phrase,
                true
            )
            .unwrap_err()
            .exit,
        7
    );
}

#[test]
fn changed_source_after_preview_invalidates_consent() {
    let bytes = fixture();
    let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
    let phrase = session.preview().confirmation_phrase;
    let changed = VerifiedSource {
        lock_sha256: "0".repeat(64),
        ..source()
    };
    assert_eq!(
        session
            .complete(&bytes, &changed, &hardware(), &phrase, true)
            .unwrap_err()
            .code,
        "E_SOURCE_INVALID"
    );
}

#[test]
fn consent_rejects_replaced_readdressed_mounted_and_changed_filesystem_disks() {
    let bytes = fixture();
    for change in 0..11 {
        let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
        let phrase = session.preview().confirmation_phrase;
        let mut fresh = hardware();
        let disk = &mut fresh.disks[0];
        match change {
            0 => disk.serial = Some("replacement".into()),
            1 => disk.model = Some("replacement".into()),
            2 => disk.size_bytes += 4096,
            3 => disk.major_minor = "8:16".into(),
            4 => disk.path = "/dev/sdb".into(),
            5 => disk.filesystem = Some("ext4".into()),
            6 => disk.mountpoints.push("/mounted".into()),
            7 => disk.holders.push("dm-0".into()),
            8 => disk.read_only = true,
            9 => disk.by_id.clear(),
            _ => disk.removable = true,
        }
        assess_disks(&mut fresh.disks);
        assert_eq!(
            session
                .complete(&bytes, &source(), &fresh, &phrase, true)
                .unwrap_err()
                .code,
            "E_DISK_CHANGED",
            "case {change}"
        );
    }
}

#[test]
fn partition_changes_duplicate_identity_and_mounted_children_invalidate_review() {
    let bytes = fixture();
    for change in 0..4 {
        let session = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
        let phrase = session.preview().confirmation_phrase;
        let mut fresh = hardware();
        let mut child = fresh.disks[0].clone();
        child.name = "sda1".into();
        child.path = "/dev/sda1".into();
        child.major_minor = "8:1".into();
        if change < 2 {
            child.kind = "part".into();
            child.parent = Some("sda".into());
            child.by_id.clear();
            if change == 1 {
                child.mountpoints.push("/mounted-child".into());
            }
        } else if change == 2 {
            child.serial = Some("other".into());
        }
        fresh.disks.push(child);
        assess_disks(&mut fresh.disks);
        assert_eq!(
            session
                .complete(&bytes, &source(), &fresh, &phrase, true)
                .unwrap_err()
                .code,
            "E_DISK_CHANGED"
        );
    }
}

#[test]
fn physical_cross_arch_container_and_platform_changes_are_not_runtime_qualified() {
    let bytes = fixture();
    for change in 0..5 {
        let mut probe = hardware();
        match change {
            0 => probe.virtual_machine = None,
            1 => probe.container = true,
            2 => probe.system = "aarch64-linux".into(),
            3 => probe.uefi = false,
            _ => probe.secure_boot = "enabled".into(),
        }
        assert_eq!(
            ReviewSession::begin(&bytes, &source(), &probe)
                .err()
                .unwrap()
                .exit,
            3
        );
    }
}

#[test]
fn matching_arm_plan_requires_native_kvm_uefi_and_revalidates_architecture() {
    let bytes = include_bytes!("../../../tests/fixtures/install-plan/valid-arm.json");
    let mut probe = hardware();
    probe.system = "aarch64-linux".into();
    let session = ReviewSession::begin(bytes, &source(), &probe).unwrap();
    let phrase = session.preview().confirmation_phrase;
    assert!(
        session
            .complete(bytes, &source(), &probe, &phrase, true)
            .unwrap()
            .consent_checked
    );
    for change in 0..5 {
        let mut altered = hardware();
        altered.system = "aarch64-linux".into();
        match change {
            0 => altered.system = "x86_64-linux".into(),
            1 => altered.virtual_machine = None,
            2 => altered.container = true,
            3 => altered.uefi = false,
            _ => altered.secure_boot = "enabled".into(),
        }
        assert_eq!(
            ReviewSession::begin(bytes, &source(), &altered)
                .err()
                .unwrap()
                .exit,
            3
        );
    }
}

#[test]
fn unsafe_file_inputs_are_bounded_and_redacted() {
    use std::os::unix::fs::symlink;
    let root = std::env::temp_dir().join(format!(
        "kirios-plan-test-{}-{:?}",
        std::process::id(),
        Instant::now()
    ));
    fs::create_dir(&root).unwrap();
    let path = root.join("plan.json");
    fs::write(&path, fixture()).unwrap();
    assert_eq!(read_plan(&path).unwrap(), fixture());
    fs::write(&path, vec![b' '; MAX_PLAN_BYTES + 1]).unwrap();
    assert!(read_plan(&path).is_err());
    assert!(parse_plan(&vec![b' '; MAX_PLAN_BYTES + 1]).is_err());
    assert!(read_plan(&root).is_err());
    let link = root.join("link");
    symlink(&path, &link).unwrap();
    assert!(read_plan(&link).is_err());
    let fifo = root.join("fifo");
    let name = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    // Local test scratch only; never a device path.
    assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
    assert!(read_plan(&fifo).is_err());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn prebuilt_vm_account_policy_does_not_silently_ignore_other_valid_plans() {
    assert!(
        ReviewSession::begin(&fixture(), &source(), &hardware())
            .unwrap()
            .fixed_install_account()
    );
    for (field, value) in [
        ("username", "alice"),
        ("hostname", "another-vm"),
        ("timezone", "Asia/Tokyo"),
    ] {
        let mut plan: Value = serde_json::from_slice(&fixture()).unwrap();
        plan["account"][field] = json!(value);
        let bytes = serde_json::to_vec(&plan).unwrap();
        let reviewed = ReviewSession::begin(&bytes, &source(), &hardware()).unwrap();
        assert!(!reviewed.fixed_install_account());
    }
}

#[test]
fn fixed_media_profiles_cannot_silently_select_different_prebuilt_systems() {
    let console = parse_plan(&fixture()).unwrap();
    assert!(console.fixed_media_profile(false));
    assert!(!console.fixed_media_profile(true));
    let bytes = include_bytes!("../../../tests/fixtures/install-plan/valid-desktop.json");
    let desktop = parse_plan(bytes).unwrap();
    assert!(
        ReviewSession::begin(bytes, &source(), &hardware())
            .unwrap()
            .fixed_install_account()
    );
    assert!(desktop.fixed_media_profile(true));
    assert!(!desktop.fixed_media_profile(false));
}
