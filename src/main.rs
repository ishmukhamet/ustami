fn main() {
    if let Err(err) = ustami::cli::run_from_env() {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}
