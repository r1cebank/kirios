use kirios_preflight::{
    collect_preflight, display_safe, envelope, hardware_probe, invalid_arguments, print_json,
};
use std::io::{self, IsTerminal, Write};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!(
            "Kiri Setup\nkirios-setup [--check [--json]]\nDevelopment installer frontend: diagnostics and network setup only."
        );
        return;
    }
    if !args.is_empty() {
        let json = args.iter().any(|s| s == "--json");
        if args == ["--check"] || args == ["--check", "--json"] {
            match collect_preflight() {
                Ok(report) => {
                    let error = report.error();
                    let exit = error.as_ref().map_or(0, |e| e.exit);
                    if json {
                        print_json(&envelope(Some(report), error));
                    } else {
                        for check in report.checks {
                            println!("{:?}: {} — {}", check.status, check.id, check.message);
                        }
                    }
                    std::process::exit(exit);
                }
                Err(error) => {
                    let exit = error.exit;
                    if json {
                        print_json(&envelope::<()>(None, Some(error)));
                    } else {
                        eprintln!("{}: {}", error.code, error.message);
                    }
                    std::process::exit(exit);
                }
            }
        }
        let error = invalid_arguments();
        if json {
            print_json(&envelope::<()>(None, Some(error)));
        } else {
            eprintln!("{}: {}", error.code, error.message);
        }
        std::process::exit(2);
    }
    loop {
        println!(
            "\nKiri Setup — development preflight\nInstallation is not available. Secure Boot must be disabled.\n1  Check network, clock and pinned source/cache\n2  Configure network / Wi-Fi (NetworkManager)\n3  Inspect hardware and disk exclusions\nq  Return to rescue shell"
        );
        print!("> ");
        io::stdout().flush().ok();
        let mut answer = String::new();
        match io::stdin().read_line(&mut answer) {
            Ok(0) | Err(_) => break,
            _ => (),
        }
        match answer.trim() {
            "1" => match collect_preflight() {
                Ok(report) => {
                    for check in report.checks {
                        println!("{:?}: {} — {}", check.status, check.id, check.message);
                    }
                    println!(
                        "Source assurance: {}. Disk observations do not authorize installation.",
                        report.source_assurance
                    );
                }
                Err(error) => eprintln!("{}: {}", error.code, error.message),
            },
            "2" => {
                if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
                    eprintln!("Network configuration requires an interactive terminal.");
                    continue;
                }
                println!(
                    "Enter Wi-Fi credentials only inside NetworkManager. They are temporary live-system state."
                );
                let nmtui = option_env!("KIRIOS_NMTUI").unwrap_or("/usr/bin/nmtui");
                match std::process::Command::new(nmtui).arg("connect").status() {
                    Ok(status) if status.success() => (),
                    _ => eprintln!(
                        "NetworkManager UI exited unsuccessfully; retry or use the rescue console."
                    ),
                }
            }
            "3" => match hardware_probe() {
                Ok(probe) => {
                    for disk in probe.disks {
                        println!(
                            "{} | {} bytes | {} | model={} serial={} | {}",
                            display_safe(&disk.path),
                            disk.size_bytes,
                            if disk.eligible_for_review {
                                "review candidate"
                            } else {
                                "excluded"
                            },
                            display_safe(disk.model.as_deref().unwrap_or("unknown")),
                            display_safe(disk.serial.as_deref().unwrap_or("unknown")),
                            disk.exclusion_reasons.join(", ")
                        );
                        println!(
                            "  filesystem={} mounts={} by-id={}",
                            display_safe(disk.filesystem.as_deref().unwrap_or("unknown")),
                            display_safe(&disk.mountpoints.join(", ")),
                            display_safe(&disk.by_id.join(", "))
                        );
                    }
                }
                Err(error) => eprintln!("{}: {}", error.code, error.message),
            },
            "q" | "Q" => break,
            _ => eprintln!("Choose 1, 2, 3 or q."),
        }
    }
}
