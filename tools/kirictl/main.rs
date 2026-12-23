use kirios_preflight::{display_safe, envelope, hardware_probe, invalid_arguments, print_json};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "welcome") {
        let json = args.iter().any(|arg| arg == "--json");
        let result = kirios_preflight::welcome::command(&args[1..]);
        emit(result, json);
        return;
    }
    if args
        .first()
        .is_some_and(|arg| matches!(arg.as_str(), "status" | "doctor"))
    {
        let json = args.iter().any(|arg| arg == "--json");
        let valid = args.len() == 1 || (args.len() == 2 && args[1] == "--json");
        let result = if valid {
            kirios_preflight::desktop_status::collect()
        } else {
            Err(invalid_arguments())
        };
        if args[0] == "doctor" {
            emit(result.map(kirios_preflight::desktop_status::diagnose), json);
        } else {
            emit(result, json);
        }
        return;
    }
    if args.first().is_some_and(|arg| arg == "preferences") {
        let json = args.iter().any(|arg| arg == "--json");
        match kirios_preflight::preferences::command(&args[1..]) {
            Ok(snapshot) => {
                if json {
                    let warnings = if snapshot.source == "defaults-invalid" {
                        vec![
                            "Saved preferences are invalid or unsupported; defaults are active and the file is preserved.",
                        ]
                    } else {
                        Vec::new()
                    };
                    print_json(&envelope(Some(snapshot), None).with_warnings(warnings));
                } else {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&snapshot).expect("serializable preferences")
                    );
                }
            }
            Err(error) => {
                let exit = error.exit;
                if json {
                    print_json(&envelope::<()>(None, Some(error)).with_warnings(Vec::new()));
                } else {
                    eprintln!("{}: {}", error.code, error.message);
                }
                std::process::exit(exit);
            }
        }
        return;
    }
    if args.first().is_some_and(|arg| arg == "tasks") {
        let json = args.iter().any(|arg| arg == "--json");
        match kirios_preflight::tasks::command(&args[1..]) {
            Ok(snapshot) => {
                if json {
                    let warnings = if snapshot.source == "invalid" {
                        vec![
                            "The saved task file is invalid or unsupported; it is shown as empty and preserved.",
                        ]
                    } else {
                        Vec::new()
                    };
                    print_json(&envelope(Some(snapshot), None).with_warnings(warnings));
                } else {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&snapshot).expect("serializable tasks")
                    );
                }
            }
            Err(error) => {
                let exit = error.exit;
                if json {
                    print_json(&envelope::<()>(None, Some(error)).with_warnings(Vec::new()));
                } else {
                    eprintln!("{}: {}", error.code, error.message);
                }
                std::process::exit(exit);
            }
        }
        return;
    }
    if args.first().is_some_and(|arg| arg == "profile") {
        let json = args.iter().any(|arg| arg == "--json");
        let result = kirios_preflight::profile::command(&args[1..]).map(|(outcome, refusal)| {
            let data = match outcome {
                kirios_preflight::profile::Outcome::Report(report) => serde_json::to_value(report),
                kirios_preflight::profile::Outcome::Status(status) => serde_json::to_value(status),
            };
            (data.expect("serializable profile result"), refusal)
        });
        emit_reviewed(result, json);
        return;
    }
    if args.first().is_some_and(|arg| arg == "sync") {
        let json = args.iter().any(|arg| arg == "--json");
        emit_reviewed(kirios_preflight::sync::command(&args[1..]), json);
        return;
    }
    if args.first().is_some_and(|arg| arg == "secrets") {
        let json = args.iter().any(|arg| arg == "--json");
        emit_reviewed(kirios_preflight::secrets::command(&args[1..]), json);
        return;
    }
    if args == ["--help"] {
        println!(
            "kirictl status [--json]\nkirictl doctor [--json]\nRead-only local observations; no fixes or Internet reachability test.\nkirictl welcome get [--json]\nkirictl welcome dismiss skipped|completed [--dry-run] [--json]\nUnprivileged, create-only first-run receipt.\nkirictl hardware probe [--json]\nRead-only Linux hardware and preliminary disk observations.\nkirictl preferences get [--json]\nkirictl preferences init [--dry-run] [--json]\nkirictl preferences set FIELD VALUE [--dry-run] [--json]\nUnprivileged runtime appearance preferences.\nkirictl tasks list [--json]\nkirictl tasks add TITLE [--due YYYY-MM-DD[THH:MM]] [--dry-run] [--json]\nkirictl tasks done|undone|remove ID [--dry-run] [--json]\nUnprivileged personal task list.\nkirictl profile check SOURCE [--host NAME] [--json]\nkirictl profile stage SOURCE DEST [--revision REV] [--host NAME] [--json]\nkirictl profile status [--json]\nRestricted personal profile: validate, stage a copy, show the bound profile.\nkirictl sync init URL [--branch NAME] [--private] [--json]\nkirictl sync pull [--json]\nkirictl sync status|plan [--json]\nkirictl sync backup [--dry-run] [--json]\nkirictl sync stage DEST [--json]\nFetch a profile from Git and preview it; nothing in your home is changed.\nkirictl secrets status|unlock|lock [--json]\nkirictl secrets keygen [--passphrase] [--json]\nkirictl secrets encrypt DEST [--recipient KEY]... [--json]\nDecrypt the profile's age files for this login only, into memory."
        );
        return;
    }
    let json = args.iter().any(|x| x == "--json");
    let valid = args == ["hardware", "probe"] || args == ["hardware", "probe", "--json"];
    let result = if valid {
        hardware_probe()
    } else {
        Err(invalid_arguments())
    };
    match result {
        Ok(probe) => {
            if json {
                print_json(&envelope(Some(probe), None));
            } else {
                println!(
                    "KiriOS hardware: {} | UEFI: {} | Secure Boot: {}",
                    probe.system, probe.uefi, probe.secure_boot
                );
                for disk in &probe.disks {
                    println!(
                        "{} | {} bytes | {} | {}",
                        display_safe(&disk.path),
                        disk.size_bytes,
                        if disk.eligible_for_review {
                            "review candidate"
                        } else {
                            "excluded"
                        },
                        disk.exclusion_reasons.join(", ")
                    );
                }
                println!("Preliminary observations only. Installation is unavailable.");
            }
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

fn emit<T: serde::Serialize>(result: Result<T, kirios_preflight::Error>, json: bool) {
    match result {
        Ok(value) if json => print_json(&envelope(Some(value), None).with_warnings(Vec::new())),
        Ok(value) => println!(
            "{}",
            serde_json::to_string_pretty(&value).expect("serializable local state")
        ),
        Err(error) => {
            let exit = error.exit;
            if json {
                print_json(&envelope::<()>(None, Some(error)).with_warnings(Vec::new()));
            } else {
                eprintln!("{}: {}", error.code, error.message);
            }
            std::process::exit(exit);
        }
    }
}

/// A refusal that still has data to review, such as a problem or conflict
/// list, prints both and exits with the refusal's status.
fn emit_reviewed(
    result: Result<(serde_json::Value, Option<kirios_preflight::Error>), kirios_preflight::Error>,
    json: bool,
) {
    let (data, refusal) = match result {
        Ok(value) => value,
        Err(error) => return emit::<()>(Err(error), json),
    };
    let exit = refusal.as_ref().map(|error| error.exit);
    if json {
        print_json(&envelope(Some(data), refusal).with_warnings(Vec::new()));
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&data).expect("serializable result")
        );
        if let Some(error) = refusal {
            eprintln!("{}: {}", error.code, error.message);
        }
    }
    if let Some(exit) = exit {
        std::process::exit(exit);
    }
}
