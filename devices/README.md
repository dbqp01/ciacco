# `ciacco-devices` (Android Jetpack Compose + `android-ffi`)

App Android en Kotlin + Jetpack Compose (`BOM 2026.12.00`) sobre `ciacco-core` vía `android-ffi` (`uniffi 0.33.0` + `JNA 5.17.0@aar`).

La aceptación en teléfono es independiente de la de Windows; consulta
[M7](../docs/verificacion-v5.md#m7--android) y el [alcance](../ROADMAP.md).

## Stack fijado

- JDK 21 · Gradle 9.6.0 · AGP 9.4 (Kotlin integrado; no aplicar `org.jetbrains.kotlin.android`)
- `compileSdk` 37.1 (`minorApiLevel = 1`) · `targetSdk` 36 · `minSdk` 26 · NDK `30.0.16248370` (16 KB)
- CameraX `1.7.0` (`camera-compose`, `camera-mlkit-vision`) + `com.google.mlkit:barcode-scanning:17.3.0`
- Media3 `1.11.1` (`media3-session`)
- Flavors: `github` (APK con updater) y `play` (AAB futuro sin `REQUEST_INSTALL_PACKAGES`)

## Compilar desde la raíz con Bash (Windows con Git Bash o Linux)

Requisitos: JDK 21, Android SDK con `platforms;android-37.1`, `build-tools;36.0.0` y
`ndk;30.0.16248370`, Rust con `aarch64-linux-android` + `x86_64-linux-android`, y
`cargo-ndk` (CI usa 4.1.2).

```bash
export JAVA_HOME="C:/Android/jdk21"
export ANDROID_HOME="C:/Android/sdk"
export ANDROID_NDK_HOME="C:/Android/sdk/ndk/30.0.16248370"

# 1. Nativos arm64 + x86_64 (16 KB alineados) -> app/src/main/jniLibs
bash devices/tools/build-native.sh --release

# 2. Bindings Kotlin (solo si cambia la interfaz UniFFI; el .kt generado se versiona)
bash devices/tools/generate-bindings.sh

# 3. APK
bash devices/gradlew -p devices :app:testGithubDebugUnitTest :app:assembleGithubDebug
# salida: devices/app/build/outputs/apk/github/debug/app-github-debug.apk
```

En PowerShell, con las variables de JDK, SDK y NDK ya configuradas:

```powershell
.\devices\tools\build-native.ps1 --release
if ($LASTEXITCODE) { throw 'Falló el puente Android' }
.\devices\gradlew.bat -p devices :app:testGithubDebugUnitTest :app:assembleGithubDebug
if ($LASTEXITCODE) { throw 'Falló Gradle' }
$apk = Get-Item 'devices/app/build/outputs/apk/github/debug/app-github-debug.apk'
python -I scripts/check-apk.py $apk.FullName `
  --readelf "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-readelf.exe" `
  --zipalign "$env:ANDROID_HOME\build-tools\36.0.0\zipalign.exe"
```

Si cambia UniFFI, regenera los bindings con el segundo paso de Bash y revisa el
diff del [Kotlin generado](app/src/main/java/io/ciacco/app/ffi/ciacco_android_ffi.kt).
La comprobación inspecciona segmentos ELF, alineación ZIP y símbolos UniFFI y
del arranque JNI de audio; no ejecuta el arranque en un dispositivo.

`sdk.dir` no se versiona: Gradle usa `ANDROID_HOME`/`ANDROID_SDK_ROOT`. El build
falla en `checkNativeLibs` si falta alguna ABI.

## CI

El job `android` de `.github/workflows/ci.yml` instala JDK 21, el SDK/NDK de
arriba, ambos targets Rust y `cargo-ndk`, ejecuta este mismo
`devices/tools/build-native.sh`, `:app:testGithubDebugUnitTest`,
`:app:assembleGithubDebug` y verifica la alineación de 16 KB con
`scripts/check-apk.py`. Este job no ejecuta la app en un teléfono ni publica un APK en la release de Windows.

Para una release firmada, el flujo equivalente es
`bash devices/tools/build-native.sh --release` y después
`bash devices/gradlew -p devices :app:assembleGithubRelease` con
`ANDROID_KEYSTORE_PATH`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` y
`ANDROID_KEY_PASSWORD`; sin esas variables el APK sale sin firmar. Comprobar que
el APK incluye `lib/arm64-v8a/libciacco_android_ffi.so` y
`lib/arm64-v8a/libc++_shared.so`.
