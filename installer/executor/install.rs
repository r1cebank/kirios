fn main() {
    if let Err(error) = kirios_preflight::vm_format::run_install() {
        eprintln!("{}: {}", error.code, error.message);
        std::process::exit(error.exit);
    }
}
