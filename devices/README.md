# `ciacco-devices` (Android Jetpack Compose + `android-ffi`)

App Android en Kotlin + Jetpack Compose (`BOM 2026.12.00`, Compose UI `1.13.1`, Material 3 `1.5.0`) sobre `ciacco-core` vía `android-ffi` (`uniffi 0.33.0` + `JNA 5.17.0@aar`).

## Stack fijado

- JDK 21 · Gradle 9.6.0 · AGP 9.4+ (built-in Kotlin; no aplicar `org.jetbrains.kotlin.android`)
- `compileSdk` 37.1 (`minorApiLevel = 1`) · `targetSdk` 36 · `minSdk` 26 · NDK `30.0.16248370` (16 KB)
- CameraX `1.7.0` (`camera-compose`, `camera-mlkit-vision`) + `com.google.mlkit:barcode-scanning:17.3.0`
- Media3 `1.11.1` (`media3-session`)
- Flavors: `github` (APK con updater) y `play` (AAB futuro sin `REQUEST_INSTALL_PACKAGES`)

## Compilar nativo Rust (`arm64-v8a` / `x86_64`)

```powershell
cargo ndk -t arm64-v8a -o devices/app/src/main/jniLibs build -p android-ffi --release
```
