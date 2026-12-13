//! Android UniFFI bridge over `ciacco-core`.

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn core_version() -> String {
    ciacco_core::core_version().to_string()
}
