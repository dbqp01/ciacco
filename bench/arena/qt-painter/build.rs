use std::path::PathBuf;

fn main() {
    let qt = PathBuf::from(r"C:\Qt\6.12.1\mingw_64");
    let qt_tools = PathBuf::from(r"C:\Qt\Tools\mingw1510_64");
    let compiler = qt_tools.join(r"bin\g++.exe");
    assert!(
        compiler.is_file(),
        "Qt MinGW 15.1 compiler not found at {}",
        compiler.display()
    );

    let include = qt.join("include");
    let lib = qt.join("lib");
    assert!(
        include.join(r"QtGui\QPainter").is_file(),
        "Qt 6.12.1 headers not found at {}",
        include.display()
    );
    assert!(
        lib.join("libQt6Gui.a").is_file() && lib.join("libQt6Core.a").is_file(),
        "Qt 6.12.1 MinGW import libraries not found at {}",
        lib.display()
    );

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/qt_wrapper.cpp");

    cc::Build::new()
        .cpp(true)
        .compiler(&compiler)
        .std("c++17")
        .include(&include)
        .include(include.join("QtGui"))
        .include(include.join("QtCore"))
        .define("QT_GUI_LIB", None)
        .define("QT_CORE_LIB", None)
        .file("src/qt_wrapper.cpp")
        .compile("qt_painter_wrapper");

    println!("cargo:rustc-link-search=native={}", lib.display());
    println!("cargo:rustc-link-lib=Qt6Gui");
    println!("cargo:rustc-link-lib=Qt6Core");
}
