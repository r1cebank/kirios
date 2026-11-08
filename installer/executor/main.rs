fn main() {
    if let Err(error) = kirios_preflight::vm_format::run() {
        eprintln!("{}: {}", error.code, error.message);
        std::process::exit(error.exit);
    }
}
