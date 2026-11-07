use crate::{Error, command_result, output};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDevice {
    pub name: String,
    pub path: String,
    pub kind: String,
    pub parent: Option<String>,
    pub major_minor: String,
    pub size_bytes: u64,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub filesystem: Option<String>,
    pub read_only: bool,
    pub removable: bool,
    pub mountpoints: Vec<String>,
    pub by_id: Vec<String>,
    pub holders: Vec<String>,
    pub eligible_for_review: bool,
    pub exclusion_reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProbe {
    pub system: String,
    pub uefi: bool,
    pub secure_boot: String,
    pub virtual_machine: Option<String>,
    pub container: bool,
    pub disks: Vec<BlockDevice>,
    pub install_allowed: bool,
}

#[derive(Deserialize)]
struct Lsblk {
    blockdevices: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    kname: String,
    #[serde(rename = "type")]
    kind: String,
    pkname: Option<String>,
    #[serde(rename = "maj:min")]
    major_minor: String,
    size: u64,
    model: Option<String>,
    serial: Option<String>,
    fstype: Option<String>,
    ro: bool,
    rm: bool,
    mountpoints: Vec<Option<String>>,
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-!.".contains(&c))
        && name != "."
        && name != ".."
}

fn backend() -> Error {
    Error::new(
        9,
        "E_PROBE_UNAVAILABLE",
        "Block-device observations are incomplete; no disk is eligible.",
    )
}

pub fn hardware_probe() -> Result<HardwareProbe, Error> {
    if std::env::consts::OS != "linux" || !["x86_64", "aarch64"].contains(&std::env::consts::ARCH) {
        return Err(Error::new(
            3,
            "E_UNSUPPORTED",
            "Hardware probing requires x86_64 or aarch64 Linux.",
        ));
    }
    let lsblk = option_env!("KIRIOS_LSBLK").unwrap_or("/usr/bin/lsblk");
    let text = output(
        lsblk,
        &[
            "--json",
            "--bytes",
            "--list",
            "--output",
            "KNAME,TYPE,PKNAME,MAJ:MIN,SIZE,MODEL,SERIAL,FSTYPE,RO,RM,MOUNTPOINTS",
        ],
    )
    .ok_or_else(backend)?;
    let rows: Lsblk = serde_json::from_str(&text).map_err(|_| backend())?;
    let mounts = fs::read_to_string("/proc/self/mountinfo").map_err(|_| backend())?;
    let swaps = fs::read_to_string("/proc/swaps").map_err(|_| backend())?;
    let mounted: BTreeSet<_> = mounts
        .lines()
        .filter_map(|line| line.split_whitespace().nth(2))
        .collect();
    let swap_paths: BTreeSet<_> = swaps
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    let mut identities: BTreeMap<String, Vec<String>> = BTreeMap::new();
    match fs::read_dir("/dev/disk/by-id") {
        Ok(entries) => {
            for entry in entries {
                let entry = entry.map_err(|_| backend())?;
                let resolved = fs::canonicalize(entry.path()).map_err(|_| backend())?;
                let name = resolved
                    .file_name()
                    .and_then(|x| x.to_str())
                    .ok_or_else(backend)?;
                identities
                    .entry(name.to_owned())
                    .or_default()
                    .push(entry.path().to_string_lossy().into_owned());
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (),
        Err(_) => return Err(backend()),
    }
    let mut disks = Vec::new();
    for row in rows.blockdevices {
        if !valid_name(&row.kname) || row.pkname.as_ref().is_some_and(|name| !valid_name(name)) {
            return Err(backend());
        }
        let holders = fs::read_dir(format!("/sys/class/block/{}/holders", row.kname))
            .map_err(|_| backend())?
            .map(|entry| entry.map(|x| x.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| backend())?;
        let mut points: Vec<String> = row
            .mountpoints
            .into_iter()
            .flatten()
            .filter(|x| !x.is_empty())
            .collect();
        if mounted.contains(row.major_minor.as_str()) && points.is_empty() {
            points.push("[mounted]".into());
        }
        let path = format!("/dev/{}", row.kname);
        if swap_paths.contains(path.as_str()) {
            points.push("[SWAP]".into());
        }
        let mut by_id = identities.remove(&row.kname).unwrap_or_default();
        by_id.sort();
        disks.push(BlockDevice {
            path,
            name: row.kname,
            kind: row.kind,
            parent: row.pkname,
            major_minor: row.major_minor,
            size_bytes: row.size,
            model: row.model,
            serial: row.serial,
            filesystem: row.fstype,
            read_only: row.ro,
            removable: row.rm,
            mountpoints: points,
            by_id,
            holders,
            eligible_for_review: false,
            exclusion_reasons: Vec::new(),
        });
    }
    assess_disks(&mut disks);
    let detect = option_env!("KIRIOS_DETECT_VIRT").unwrap_or("/usr/bin/systemd-detect-virt");
    let container = match command_result(detect, &["--container"]) {
        Some((0, name)) if !name.trim().is_empty() && name.trim() != "none" => true,
        Some((1, name)) if name.trim() == "none" => false,
        _ => return Err(backend()),
    };
    if container {
        for disk in &mut disks {
            disk.eligible_for_review = false;
            disk.exclusion_reasons.push("container-device-view".into());
        }
    }
    let secure_boot = if !Path::new("/sys/firmware/efi").is_dir() {
        "not-uefi".into()
    } else {
        fs::read_dir("/sys/firmware/efi/efivars")
            .ok()
            .and_then(|entries| {
                entries.filter_map(Result::ok).find(|entry| {
                    entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("SecureBoot-")
                })
            })
            .and_then(|entry| fs::read(entry.path()).ok())
            .and_then(|bytes| bytes.get(4).copied())
            .map(|value| if value == 1 { "enabled" } else { "disabled" }.to_owned())
            .unwrap_or("unknown".into())
    };
    Ok(HardwareProbe {
        system: format!("{}-linux", std::env::consts::ARCH),
        uefi: Path::new("/sys/firmware/efi").is_dir(),
        secure_boot,
        virtual_machine: output(detect, &[]).map(|s| s.trim().to_owned()),
        container,
        disks,
        install_allowed: false,
    })
}

/// Conservative review candidates only. This is not executor authorization.
pub fn assess_disks(disks: &mut [BlockDevice]) {
    let names: BTreeSet<_> = disks.iter().map(|d| d.name.clone()).collect();
    let identities: BTreeSet<_> = disks.iter().map(|d| d.major_minor.as_str()).collect();
    let graph_incomplete = names.len() != disks.len()
        || identities.len() != disks.len()
        || disks.iter().any(|d| {
            d.parent.as_ref().is_some_and(|p| !names.contains(p))
                || d.holders.iter().any(|h| !names.contains(h))
                || d.major_minor.split_once(':').is_none_or(|(a, b)| {
                    a.is_empty()
                        || b.is_empty()
                        || !a.bytes().all(|c| c.is_ascii_digit())
                        || !b.bytes().all(|c| c.is_ascii_digit())
                })
        });
    let mut unsafe_nodes: BTreeSet<String> = disks
        .iter()
        .filter(|d| !d.mountpoints.is_empty() || !d.holders.is_empty())
        .map(|d| d.name.clone())
        .collect();
    loop {
        let before = unsafe_nodes.len();
        for device in disks.iter() {
            if unsafe_nodes.contains(&device.name)
                && let Some(parent) = &device.parent
            {
                unsafe_nodes.insert(parent.clone());
            }
        }
        if unsafe_nodes.len() == before {
            break;
        }
    }
    let mut serials = BTreeMap::<&str, usize>::new();
    for disk in disks.iter().filter(|d| d.kind == "disk") {
        if let Some(serial) = &disk.serial {
            *serials.entry(serial.trim()).or_default() += 1;
        }
    }
    let reasons: Vec<Vec<String>> = disks
        .iter()
        .map(|disk| {
            let mut reasons = Vec::new();
            let mut reject = |condition, reason: &str| {
                if condition {
                    reasons.push(reason.to_owned());
                }
            };
            reject(disk.kind != "disk", "not-whole-disk");
            reject(disk.read_only, "read-only");
            reject(disk.removable, "removable-media");
            reject(
                disk.size_bytes < 16 * 1024 * 1024 * 1024,
                "below-review-minimum-16gib",
            );
            reject(
                unsafe_nodes.contains(&disk.name),
                "mounted-swap-or-held-device-tree",
            );
            reject(graph_incomplete, "incomplete-device-graph");
            reject(
                disk.serial.as_ref().is_none_or(|s| s.trim().is_empty())
                    || disk.model.as_ref().is_none_or(|s| s.trim().is_empty()),
                "missing-model-or-serial",
            );
            reject(
                disk.serial
                    .as_ref()
                    .is_some_and(|s| serials.get(s.trim()).copied().unwrap_or(0) > 1),
                "ambiguous-serial",
            );
            reject(disk.by_id.is_empty(), "missing-stable-by-id");
            reject(disk.parent.is_some(), "has-parent");
            reasons
        })
        .collect();
    for (disk, reasons) in disks.iter_mut().zip(reasons) {
        disk.eligible_for_review = reasons.is_empty();
        disk.exclusion_reasons = reasons;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn disk(name: &str) -> BlockDevice {
        BlockDevice {
            name: name.into(),
            path: format!("/dev/{name}"),
            kind: "disk".into(),
            parent: None,
            major_minor: format!("8:{}", name.bytes().map(u32::from).sum::<u32>()),
            size_bytes: 32 << 30,
            model: Some("VM disk".into()),
            serial: Some(name.into()),
            filesystem: None,
            read_only: false,
            removable: false,
            mountpoints: vec![],
            by_id: vec![format!("/dev/disk/by-id/scsi-{name}")],
            holders: vec![],
            eligible_for_review: false,
            exclusion_reasons: vec![],
        }
    }
    #[test]
    fn mounted_child_excludes_its_whole_disk() {
        let mut child = disk("sda1");
        child.kind = "part".into();
        child.parent = Some("sda".into());
        child.mountpoints.push("/iso".into());
        let mut devices = vec![disk("sda"), child, disk("sdb")];
        assess_disks(&mut devices);
        assert!(!devices[0].eligible_for_review);
        assert!(devices[2].eligible_for_review);
    }
    #[test]
    fn unknown_parent_fails_closed_for_all_candidates() {
        let mut child = disk("sda1");
        child.parent = Some("missing".into());
        let mut devices = vec![disk("sdb"), child];
        assess_disks(&mut devices);
        assert!(devices.iter().all(|d| !d.eligible_for_review));
    }
    #[test]
    fn identity_swap_holder_and_media_fail_closed() {
        for reason in [
            "serial",
            "model",
            "by-id",
            "swap",
            "holder",
            "readonly",
            "removable",
            "small",
            "loop",
        ] {
            let mut d = disk("sda");
            match reason {
                "serial" => d.serial = None,
                "model" => d.model = None,
                "by-id" => d.by_id.clear(),
                "swap" => d.mountpoints.push("[SWAP]".into()),
                "holder" => d.holders.push("dm-0".into()),
                "readonly" => d.read_only = true,
                "removable" => d.removable = true,
                "small" => d.size_bytes = 1,
                "loop" => d.kind = "loop".into(),
                _ => unreachable!(),
            }
            assess_disks(std::slice::from_mut(&mut d));
            assert!(!d.eligible_for_review, "{reason}");
        }
    }
    #[test]
    fn duplicate_serials_exclude_both() {
        let mut devices = vec![disk("sda"), disk("sdb")];
        devices[1].serial = devices[0].serial.clone();
        assess_disks(&mut devices);
        assert!(devices.iter().all(|d| !d.eligible_for_review));
    }
}
