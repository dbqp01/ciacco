# Ciacco móvil: prototipo QML en Android

Misma UI QML que `bench/mock` (Store/Theme/Data y portadas reales), rearmada para
pantalla táctil vertical. Sirve para validar que la ruta Qt Quick funciona en
Android antes de comprometer la app móvil, y para medir consumo con un APK
Release real.

## Toolchain (instalado en espacio de usuario)

| Pieza | Versión | Ruta |
|-------|---------|------|
| JDK | Temurin 21 | `C:\Android\jdk21` |
| SDK cmdline-tools | 10.0 | `C:\Android\sdk\cmdline-tools\latest` |
| Platform compile | android-36 | `C:\Android\sdk\platforms\android-36` |
| Platform target | android-35 | `C:\Android\sdk\platforms\android-35` |
| Build-tools | 35.0.0 | `C:\Android\sdk\build-tools\35.0.0` |
| NDK | 30.0.16248370 (r30) | `C:\Android\sdk\ndk\30.0.16248370` |
| Emulador | API 35 default x86_64 | `C:\Android\sdk\emulator` |
| Qt Android | 6.12.1 x86_64 + qtimageformats | `C:\Qt\6.12.1\android_x86_64` |
| Qt host tools | 6.12.1 mingw_64 | `C:\Qt\6.12.1\mingw_64` |

El kit Android se instaló con `aqt install-qt all_os android 6.12.1
android_x86_64` (el target `all_os` es el que publica Qt 6.12) y el módulo
`qtimageformats` aporta el plugin WebP. Sin él, las portadas `.webp` se ven
negras en Android.

AVD `ciacco`: Pixel 4a, Android 15, 1080×2340 @ 440 dpi (393×851 dp), 60 Hz.
WHPX está disponible (`emulator -accel-check` → usable).

## Compilar e instalar

```bash
export JAVA_HOME=/c/Android/jdk21
export ANDROID_SDK_ROOT=/c/Android/sdk
export PATH="/c/Android/jdk21/bin:/c/Qt/6.12.1/mingw_64/bin:$PATH"

/c/Qt/6.12.1/android_x86_64/bin/qt-cmake.bat -S bench/mobile -B bench/mobile/build-android \
  -G Ninja -DANDROID_ABI=x86_64 -DANDROID_PLATFORM=android-28 \
  -DCMAKE_BUILD_TYPE=Release -DQT_HOST_PATH=C:/Qt/6.12.1/mingw_64
cmake --build bench/mobile/build-android --parallel
```

`compileSdk` va en 36 porque AGP 9 (el que trae el template de Qt 6.12.1) lo
exige por `androidx.core:1.17`; `targetSdk` sigue en 35 y `minSdk` en 28.

Gradle deja el APK sin firmar. Para el emulador se firma con un keystore de
prueba (`ciacco-test.keystore`, contraseña `android`, **no commitear**):

```bash
zipalign -f -p 4 build-android/android-build/build/outputs/apk/release/android-build-release-unsigned.apk build-android/ciacco-mobile-aligned.apk
apksigner sign --ks ciacco-test.keystore --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias ciacco --out build-android/ciacco-mobile.apk build-android/ciacco-mobile-aligned.apk
adb install -r build-android/ciacco-mobile.apk
```

Arrancar: `adb shell am start -W -n io.ciacco.mobilemock/org.qtproject.qt.android.bindings.QtActivity`.

## Estructura

- `qml/Mobile.qml` — ventana, ticker de 16 ms, mini player + nav inferior, HUD de fps.
- `qml/MobileHome.qml`, `MobileAlbums.qml`, `MobileNowPlaying.qml` — vistas.
- `qml/MobileAlbumTile.qml`, `MobileIconButton.qml`, `NavButton.qml`, `TransportIcon.qml` — piezas.
- `qml/Store.qml`, `Theme.qml`, `Data.qml` — copia del mock (fuentes Android: Roboto / Noto Serif).
- `assets/` — 15 portadas reales del mock, embebidas en qrc `/assets`.

Los iconos de transporte (play, pausa, anterior, siguiente, repetir, chevron) se
dibujan en `TransportIcon.qml` con Canvas: los codepoints multimedia caen en
tofu o en emoji a color con el fallback de fuentes del emulador.

## Medición (2026-12-13, emulador, APK Release)

Método: CPU desde `/proc/<pid>/stat` (USER_HZ 100) en una ventana de 12 s; RAM
con `dumpsys meminfo`; fps con el HUD de la app, que cuenta `Window.frameSwapped`
sin pedir frames (por eso el idle puede marcar 0–1 fps).

| Estado | fps | CPU (% de 1 núcleo) | PSS | RSS |
|--------|-----|---------------------|-----|-----|
| Now Playing, reproduciendo, HUD on | 60 | 14,8 % | 85,7 MB | 214 MB |
| Now Playing, reproduciendo, HUD off | 60 | 14,6 % | — | — |
| Inicio en pausa, HUD on | 0–1 | 0,2 % | — | — |

Caveats: es un emulador x86_64 con WHPX sobre un i5-12450HX + RTX 3050; la
pantalla es de 60 Hz, así que el techo de fps es 60. Los números no predicen
batería ni temperatura en un teléfono real. Solo se probó tema oscuro y el ABIs
x86_64; un dispositivo físico necesita el kit arm64-v8a y un APK firmado propio.

Capturas del emulador: `shot-home.png`, `shot-albums.png`, `shot-nowplaying.png`
y `shot-idle.png` (pausa, 1 fps).

## Pendiente para la app real

- Empaquetar accesos a archivos/audio (este prototipo solo usa datos de maqueta).
- Kit arm64-v8a y prueba en dispositivo físico.
- Status bar del sistema: el tema claro de Android deja la barra blanca sobre la
  app oscura; se ajusta con un `themes.xml` propio en el manifest.
- Las portadas quedan cuadradas: `Rectangle.clip` no recorta en radios; si se
  quiere radio real hará falta máscara (`MultiEffect`) o assets ya redondeados.
