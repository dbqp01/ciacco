#![windows_subsystem = "windows"]

fn main() {
    if let Err(error) = ciacco_rust_shell::app::run() {
        eprintln!("ciacco-rust-shell: {error}");
        std::process::exit(1);
    }
}
