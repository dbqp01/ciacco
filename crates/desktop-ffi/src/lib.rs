//! Windows desktop FFI crate (`cxx` bridge + `souvlaki`/Discord/updater host).

#[cxx::bridge]
mod ffi {
    extern "Rust" {
        fn core_version() -> String;
    }
}

fn core_version() -> String {
    ciacco_core::core_version().to_string()
}
