use std::path::PathBuf;

fn main() {
    let qt = PathBuf::from(r"C:\Qt\6.12.1\mingw_64");
    let mingw = PathBuf::from(r"C:\Qt\Tools\mingw1510_64");
    let compiler = mingw.join(r"bin\g++.exe");
    let include = qt.join("include");
    let lib = qt.join("lib");
    assert!(
        compiler.is_file(),
        "compilador MinGW del kit Qt no encontrado"
    );
    assert!(include.join(r"QtQuick\QQuickWindow").is_file());
    assert!(lib.join("libQt6Quick.a").is_file());

    println!("cargo:rerun-if-changed=src/qtquick_item.cpp");
    println!("cargo:rerun-if-changed=build.rs");

    cc::Build::new()
        .cpp(true)
        .compiler(&compiler)
        .std("c++17")
        .include(&include)
        .include(include.join("QtCore"))
        .include(include.join("QtGui"))
        .include(include.join("QtQml"))
        .include(include.join("QtQuick"))
        .include(include.join("QtNetwork"))
        .include(include.join("QtOpenGL"))
        .define("QT_NO_KEYWORDS", None)
        .file("src/qtquick_item.cpp")
        .compile("qtquick_item_wrapper");

    println!("cargo:rustc-link-search=native={}", lib.display());
    for dependency in [
        "Qt6Quick",
        "Qt6Qml",
        "Qt6Network",
        "Qt6OpenGL",
        "Qt6Gui",
        "Qt6Core",
        "d3d11",
        "dxgi",
        "d2d1",
        "user32",
        "gdi32",
    ] {
        println!("cargo:rustc-link-lib={dependency}");
    }
}
