#[cfg(target_os = "windows")]
fn main() {
    if let Err(error) = ciacco_desktop_ui::app::run() {
        eprintln!("ciacco-desktop-rs: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("ciacco-desktop-rs: el renderer nativo está implementado para Windows");
    std::process::exit(1);
}
