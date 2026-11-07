use kirios_preflight::{display_safe, envelope, hardware_probe, invalid_arguments, print_json};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!(
            "kirictl hardware probe [--json]\nRead-only Linux hardware and preliminary disk observations."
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
