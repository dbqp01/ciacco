use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn main() {
    cxx_build::bridge("src/lib.rs")
        .std("c++17")
        .compile("ciacco_desktop_ffi_bridge");
    export_desktop_headers().expect("export CXX headers for the native desktop");
    println!("cargo:rerun-if-changed=src/lib.rs");
    println!("cargo:rerun-if-env-changed=CIACCO_DESKTOP_BRIDGE_INCLUDE");
}

fn export_desktop_headers() -> io::Result<()> {
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR"));
    let include = env::var_os("CIACCO_DESKTOP_BRIDGE_INCLUDE")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            // Match the debug/release static library path used by desktop/CMakeLists.txt.
            let manifest =
                PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest path"));
            let profile = env::var_os("PROFILE").expect("Cargo PROFILE");
            manifest
                .join("../../target")
                .join(profile)
                .join("ciacco-ffi/include")
        });

    // CXX's global target/cxxbridge tree is a debugging aid, not a build
    // interface: it can contain reparse points and can change across profiles.
    let bridge = "desktop-ffi/src/lib.rs.h";
    copy_header(
        &out.join("cxxbridge/include").join(bridge),
        &include.join(bridge),
    )?;
    let cxx = PathBuf::from(env::var_os("DEP_CXXBRIDGE1_HEADER").expect("CXX support header"));
    copy_header(&cxx, &include.join("rust/cxx.h"))
}

fn copy_header(source: &Path, destination: &Path) -> io::Result<()> {
    let bytes = fs::read(source)?;
    if fs::read(destination).is_ok_and(|existing| existing == bytes) {
        return Ok(());
    }
    fs::create_dir_all(destination.parent().expect("header directory"))?;
    fs::write(destination, bytes)
}
