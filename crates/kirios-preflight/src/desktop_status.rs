//! Local observations only: no network probes, activation or service starts.
use crate::{Error, preferences};
use serde::Serialize;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    system: String,
    nixos_release: Option<String>,
    kernel_release: Option<String>,
    current_system: Option<String>,
    uefi: bool,
    secure_boot: &'static str,
    pub network: &'static str,
    pub graphical_session: &'static str,
    pub shell: &'static str,
    pub audio: &'static str,
    pub preferences: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    id: &'static str,
    status: &'static str,
    message: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Doctor {
    pub healthy: bool,
    pub checks: Vec<Finding>,
    pub observed: Status,
    scope: &'static str,
}

fn bounded(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(16385)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= 16384).then_some(bytes)
}

fn text(path: &str) -> Option<String> {
    String::from_utf8(bounded(Path::new(path))?).ok()
}

fn release(contents: &str) -> Option<String> {
    let field = |name: &str| contents.lines().find_map(|line| line.strip_prefix(name));
    if field("ID=")?.trim_matches('"') != "nixos" {
        return None;
    }
    let value = field("VERSION_ID=")?.trim_matches('"');
    (!value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c)))
    .then(|| value.into())
}

fn network(value: Option<&str>) -> &'static str {
    match value.map(str::trim) {
        Some("connected") => "connected-local",
        Some("connected (local only)") => "connected-local",
        Some("connected (site only)") => "connected-local",
        Some("connecting") => "connecting",
        Some("disconnected" | "asleep" | "network off") => "offline",
        _ => "unavailable",
    }
}

fn unit_states(value: Option<&str>) -> [&'static str; 3] {
    let mut states = ["unavailable"; 3];
    for block in value.unwrap_or("").split("\n\n") {
        let field = |prefix: &str| block.lines().find_map(|line| line.strip_prefix(prefix));
        let index = match field("Id=") {
            Some("graphical-session.target") => 0,
            Some("kirios-shell.service") => 1,
            Some("pipewire.service") => 2,
            _ => continue,
        };
        states[index] = match field("ActiveState=") {
            Some("active") => "active",
            Some("inactive") => "inactive",
            Some("failed") => "failed",
            Some("activating" | "deactivating" | "reloading") => "transitioning",
            _ => "unavailable",
        };
    }
    states
}

fn user_units() -> Option<String> {
    let runtime = format!("/run/user/{}", unsafe { libc::geteuid() });
    // Query this caller's manager even in a TTY. Never inherit a different
    // user's bus address or synthesize a graphical login/session.
    if !Path::new(&runtime).join("bus").exists() {
        return None;
    }
    let output = Command::new(option_env!("KIRIOS_TIMEOUT").unwrap_or("/usr/bin/timeout"))
        .args([
            "--signal=TERM",
            "--kill-after=1s",
            "5s",
            option_env!("KIRIOS_SYSTEMCTL").unwrap_or("/usr/bin/systemctl"),
        ])
        .args([
            "--user",
            "show",
            "--property=Id",
            "--property=ActiveState",
            "graphical-session.target",
            "kirios-shell.service",
            "pipewire.service",
        ])
        .env_clear()
        .env("LC_ALL", "C")
        .env("XDG_RUNTIME_DIR", &runtime)
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            format!("unix:path={runtime}/bus"),
        )
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.len() > 16384 {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

pub fn collect() -> Result<Status, Error> {
    if !cfg!(target_os = "linux") {
        return Err(Error::new(
            3,
            "E_UNSUPPORTED",
            "Local desktop diagnostics require Linux.",
        ));
    }
    let states = unit_states(user_units().as_deref());
    let net = crate::output(
        option_env!("KIRIOS_NMCLI").unwrap_or("/usr/bin/nmcli"),
        &["--terse", "--fields", "STATE", "general"],
    );
    let secure_boot = bounded(Path::new(
        "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c",
    ));
    Ok(Status {
        system: format!("{}-linux", std::env::consts::ARCH),
        nixos_release: text("/etc/os-release").and_then(|v| release(&v)),
        kernel_release: text("/proc/sys/kernel/osrelease").map(|v| crate::display_safe(v.trim())),
        current_system: std::fs::read_link("/run/current-system")
            .ok()
            .and_then(|p| {
                let value = p.to_str()?;
                (value.starts_with("/nix/store/")
                    && value.len() < 512
                    && !value.chars().any(char::is_control))
                .then(|| value.into())
            }),
        uefi: Path::new("/sys/firmware/efi").is_dir(),
        secure_boot: match secure_boot.as_deref() {
            Some([_, _, _, _, 0]) => "disabled",
            Some([_, _, _, _, 1]) => "enabled",
            _ => "unavailable",
        },
        network: network(net.as_deref()),
        graphical_session: states[0],
        shell: states[1],
        audio: states[2],
        preferences: preferences::Store::from_environment()
            .and_then(|s| s.read())
            .map(|s| s.source)
            .unwrap_or("unavailable"),
    })
}

pub fn diagnose(observed: Status) -> Doctor {
    let mut checks = Vec::new();
    let mut add = |id, pass, message| {
        checks.push(Finding {
            id,
            status: if pass { "pass" } else { "warn" },
            message: if pass { "Observed locally." } else { message },
        })
    };
    // An offline/TTY report is a successful diagnostic operation, not a
    // claim that the desktop or Internet is usable. Fixes are never attempted.
    add(
        "nixos",
        observed.nixos_release.is_some(),
        "NixOS release unavailable; this may be another Linux system.",
    );
    add(
        "network",
        observed.network == "connected-local",
        "No connected NetworkManager state observed. Offline use and skipping Welcome remain available; Internet reachability is not tested.",
    );
    add(
        "session",
        observed.graphical_session == "active",
        "No active graphical session observed for this user. Console diagnostics remain available.",
    );
    add(
        "shell",
        observed.shell == "active",
        "Kiri Shell is not observed active. Use the existing desktop or TTY recovery path.",
    );
    add(
        "audio",
        observed.audio == "active",
        "PipeWire is not observed active. Physical audio playback is not tested.",
    );
    add(
        "preferences",
        matches!(observed.preferences, "user" | "defaults-missing"),
        "Saved preferences are invalid or unavailable. Preserve the original file and inspect its ownership/schema.",
    );
    add(
        "secure-boot",
        observed.secure_boot == "disabled",
        "Secure Boot is enabled or unavailable. Current KiriOS images have no qualified Secure Boot path.",
    );
    Doctor {
        healthy: checks.iter().all(|c| c.status == "pass"),
        checks,
        observed,
        scope: "local-observations-only; no Internet, physical hardware, installation or release qualification",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_and_malformed_observations_never_become_success() {
        assert_eq!(network(None), "unavailable");
        assert_eq!(network(Some("connected; synthetic-canary")), "unavailable");
        assert_eq!(network(Some("connected\n")), "connected-local");
        assert_eq!(network(Some("asleep")), "offline");
        assert_eq!(network(Some("network off\n")), "offline");
        assert_eq!(unit_states(None), ["unavailable"; 3]);
        assert_eq!(
            unit_states(Some(
                "Id=kirios-shell.service\nActiveState=failed\n\nId=graphical-session.target\nActiveState=inactive\n"
            )),
            ["inactive", "failed", "unavailable"]
        );
        assert_eq!(
            release("ID=nixos\nVERSION_ID=\"26.05\"\n"),
            Some("26.05".into())
        );
        assert_eq!(release("ID=other\nVERSION_ID=26.05\n"), None);
        assert_eq!(release("ID=nixos\nVERSION_ID=bad secret\n"), None);
    }
}
