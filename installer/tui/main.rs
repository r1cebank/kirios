use kirios_preflight::install_plan::{collect_review, read_plan, verified_source};
use kirios_preflight::{
    Error, collect_preflight, display_safe, envelope, hardware_probe, invalid_arguments, print_json,
};
use std::io::{self, BufRead, IsTerminal, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

fn execute_vm(args: &[String]) -> Result<i32, Error> {
    if args.len() != 2 || args[1].is_empty() || args[1].starts_with('-') {
        return Err(invalid_arguments());
    }
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() || !io::stderr().is_terminal() {
        return Err(Error::new(
            7,
            "E_CONFIRMATION_REQUIRED",
            "VM formatting requires an interactive terminal.",
        ));
    }
    let install = args[0] == "--install-vm-plan";
    if option_env!("KIRIOS_DISKO_FORMAT").is_none()
        || (install && option_env!("KIRIOS_VM_INSTALL").is_none())
    {
        return Err(Error::new(
            3,
            "E_UNSUPPORTED",
            "This package has no VM format executor.",
        ));
    }
    let bytes = read_plan(Path::new(&args[1]))?;
    // No user filename or argument crosses sudo; root validates its own bounded
    // request and conducts a separate terminal review, never an approval token.
    let executable = std::env::current_exe().map_err(|_| invalid_arguments())?;
    let helper = executable
        .parent()
        .and_then(Path::parent)
        .ok_or_else(invalid_arguments)?
        .join(if install {
            "libexec/kirios-vm-install"
        } else {
            "libexec/kirios-vm-format"
        });
    let mut child = Command::new("/run/wrappers/bin/sudo")
        .arg("-n")
        .arg("--")
        .arg(helper)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| {
            Error::new(
                4,
                "E_PERMISSION_DENIED",
                "The fixed sudo executor is unavailable.",
            )
        })?;
    if child
        .stdin
        .take()
        .expect("piped request")
        .write_all(&bytes)
        .is_err()
    {
        let status = child.wait().map_err(|_| invalid_arguments())?;
        return Ok(status.code().unwrap_or(10));
    }
    Ok(child
        .wait()
        .map_err(|_| invalid_arguments())?
        .code()
        .unwrap_or(10))
}

fn fail(error: Error, json: bool) -> ! {
    let exit = error.exit;
    if json {
        print_json(&envelope::<()>(None, Some(error)));
    } else {
        eprintln!("{}: {}", error.code, error.message);
    }
    std::process::exit(exit)
}

fn plan_command(args: &[String]) -> Result<(), Error> {
    let json = args.last().is_some_and(|arg| arg == "--json");
    let review = args[0] == "--review-plan";
    if !(args.len() == 2 || (!review && args.len() == 3 && json)) {
        return Err(invalid_arguments());
    }
    if args[1].is_empty() || args[1].starts_with('-') {
        return Err(invalid_arguments());
    }
    let terminal = io::stdin().is_terminal() && io::stdout().is_terminal();
    if review && !terminal {
        return Err(Error::new(
            7,
            "E_CONFIRMATION_REQUIRED",
            "Plan review requires an interactive terminal; no consent was checked.",
        ));
    }
    let path = Path::new(&args[1]);
    let bytes = read_plan(path)?;
    let session = collect_review(&bytes)?;
    if !review {
        if json {
            print_json(&envelope(Some(session.preview()), None));
        } else {
            println!(
                "{}",
                serde_json::to_string_pretty(&session.preview()).expect("typed plan preview")
            );
        }
        return Ok(());
    }
    println!(
        "Kiri Setup — read-only plan review\n{}",
        serde_json::to_string_pretty(&session.preview()).expect("typed plan preview")
    );
    print!("Type the exact confirmation phrase within 3 minutes, or press Enter to cancel: ");
    io::stdout()
        .flush()
        .map_err(|_| Error::new(7, "E_CONFIRMATION_REQUIRED", "Review output unavailable."))?;
    let mut response = Vec::new();
    io::stdin()
        .lock()
        .take(514)
        .read_until(b'\n', &mut response)
        .map_err(|_| Error::new(7, "E_CONFIRMATION_REQUIRED", "Consent input unavailable."))?;
    if response.len() > 512 || response.pop() != Some(b'\n') {
        return Err(Error::new(
            7,
            "E_CONFIRMATION_REQUIRED",
            "Consent input is incomplete or too long.",
        ));
    }
    if response.last() == Some(&b'\r') {
        response.pop();
    }
    let phrase = std::str::from_utf8(&response)
        .map_err(|_| Error::new(7, "E_CONFIRMATION_REQUIRED", "Consent input is invalid."))?;
    let fresh_bytes = read_plan(path)?;
    let hardware = hardware_probe()?;
    let source = verified_source(&hardware.system)?;
    let checked = session.complete(&fresh_bytes, &source, &hardware, phrase, terminal)?;
    println!(
        "Consent checked for plan {}. No writes performed; installation remains unavailable.",
        checked.plan_sha256
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!(
            "Kiri Setup\nkirios-setup [--check [--json]]\nkirios-setup --validate-plan FILE [--json]\nkirios-setup --review-plan FILE"
        );
        if option_env!("KIRIOS_DISKO_FORMAT").is_some() {
            println!("kirios-setup --format-vm-plan FILE");
        }
        if option_env!("KIRIOS_VM_INSTALL").is_some() {
            println!("kirios-setup --install-vm-plan FILE");
        }
        println!("{}. Secure Boot is unsupported.", installation_status());
        return;
    }
    if args
        .first()
        .is_some_and(|arg| ["--format-vm-plan", "--install-vm-plan"].contains(&arg.as_str()))
    {
        match execute_vm(&args) {
            Ok(exit) => std::process::exit(exit),
            Err(error) => fail(error, args.iter().any(|arg| arg == "--json")),
        }
    }
    if args
        .first()
        .is_some_and(|arg| ["--validate-plan", "--review-plan"].contains(&arg.as_str()))
    {
        if let Err(error) = plan_command(&args) {
            fail(error, args.iter().any(|arg| arg == "--json"));
        }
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
            "\nKiri Setup — development preflight\n{}. Secure Boot must be disabled.\n1  Check network, clock and pinned source/cache\n2  Configure network / Wi-Fi (NetworkManager)\n3  Inspect hardware and disk exclusions\nq  Return to rescue shell",
            installation_status()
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

fn installation_status() -> &'static str {
    if option_env!("KIRIOS_VM_INSTALL").is_some() {
        "Fixed disposable VM installation is available through --install-vm-plan FILE"
    } else {
        "Diagnostics; plan review requires supported native KVM/UEFI; no installation executor"
    }
}
