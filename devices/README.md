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


## Puente de streaming Android opcional

El APK con el puente comunitario incorpora dos ejecutables PIE de Android,
construidos localmente en el repositorio GPL-3.0-or-later
[ciacco-ytm-bridge](https://github.com/dbqp01/ciacco-ytm-bridge). No se enlazan
al núcleo MIT ni se cargan mediante JNI. Las copias exactas, ya construidas
con el NDK y alineadas a 16 KiB, deben estar en:

- `app/src/main/jniLibs/arm64-v8a/libciacco_ytm_bridge.so`
- `app/src/main/jniLibs/x86_64/libciacco_ytm_bridge.so`

El nombre `lib*.so` permite instalar el ejecutable en `nativeLibraryDir`,
de solo lectura; el empaquetado legacy de AGP hace que Android extraiga las
bibliotecas. No se ejecuta código copiado a directorios de datos escribibles
(Android 10+). El ejecutable escucha en loopback y se comunica por HTTP
con el host, sin descargas de binarios de PC. Si no se incluye ningún puente,
el APK de núcleo mantiene su empaquetado habitual.

Tras compilar ambos PIE desde el mismo commit limpio del puente y copiarlos,
genera el descriptor HTTP (sin instalador de escritorio), licencia, NOTICE y
huellas del código/binaries antes de ensamblar:

```powershell
$bridge = 'ruta/al/repositorio/ciacco-ytm-bridge'
$revision = git -C $bridge rev-parse HEAD
python -I devices/tools/prepare-ytm-bridge.py $bridge --revision $revision
$env:CIACCO_REQUIRE_YTM_BRIDGE = '1'
.\devices\gradlew.bat -p devices :app:assembleGithubDebug
python -I scripts/check-apk.py devices/app/build/outputs/apk/github/debug/app-github-debug.apk `
  --require-ytm-bridge `
  --readelf "$env:ANDROID_NDK_HOME\toolchains\llvm\prebuilt\windows-x86_64\bin\llvm-readelf.exe" `
  --zipalign "$env:ANDROID_HOME\build-tools\36.0.0\zipalign.exe" `
  --aapt2 "$env:ANDROID_HOME\build-tools\36.0.0\aapt2.exe"
```

El comprobador exige ambos ABI, ZIP comprimido, flag de extracción en el
manifiesto **ensamblado**, ELF PIE para el ABI correcto, intérprete Bionic,
segmentos LOAD de 16 KiB y SHA-256 exacto de los ejecutables; conserva la
comprobación existente de todas las bibliotecas JNI y sus símbolos. Su fixture
sintético se ejecuta con `python -I devices/tools/test-check-apk.py`.
Para un build local excepcional desde el árbol de trabajo, usa
`--working-tree --patch-sha256 <SHA-256>` además de `--revision`. El hash
debe coincidir con los bytes exactos de `git diff --binary --full-index
--no-ext-diff --no-textconv --no-color HEAD --` registrados al construir
ambos ejecutables, sin conversiones de codificación ni finales de línea.
Se rechazan archivos no rastreados y cambios fuera de fuentes Rust bajo
`src/`; el APK incluye el parche y su SHA-256 junto al commit base,
sin atribuir los binarios a un commit limpio inexistente.

Los metadatos generados y los binarios quedan ignorados por Git. La huella
de un commit local no supone que su código ya sea público: antes de distribuir
el APK se debe proporcionar el código fuente correspondiente exacto, las
dependencias y los avisos de licencia aplicables de GPL (no basta un enlace
genérico al repositorio). El build y la comprobación del APK no demuestran
por sí solos el arranque físico en un teléfono o Android TV.
