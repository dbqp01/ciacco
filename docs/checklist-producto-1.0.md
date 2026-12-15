# Checklist de producto — Ciacco v5.0

Base: `docs/plan-core-desktop-devices.md` (actualizado al reinicio v5.0 del 2026-12-13). No busca copiar la arquitectura de `4.6.2`; busca un estilo y una experiencia similares o casi idénticos, mejorándolos y añadiendo features nuevas sobre la arquitectura nueva (`ciacco-core` puro + `ciacco-desktop` Qt/QML Windows + `ciacco-devices` Jetpack Compose Android).

Estados: `[ ]` **no verificado end-to-end** (puede haber código ya implementado), `[x]` verificado con evidencia ejecutada. Plataformas: **C** = `ciacco-core` / `cli`, **D** = `ciacco-desktop` (Windows Qt/QML), **M** = `ciacco-devices` (Android Compose).

Este archivo es la única fuente de verdad del estado de producto. El mapa de código actual está en `docs/arquitectura.md`, los comandos y criterios en `docs/verificacion-v5.md`, y las reglas de plugins en `docs/plugins.md`. No marques `[x]` por compilar o por leer código: registra qué modo de verificación se ejecutó, en qué plataforma y con qué límites.

## Shell y navegación

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Arranque y single-instance | D | Segunda instancia enfoca la primera y encola archivos; un solo proceso (`QLocalServer`) y un solo lock de DB/audio. |
| [ ] | Ventana y titlebar | D | Min/max/cerrar, arrastre (`startSystemMove`), doble clic para maximizar y DPI 100–200 % correctos en Windows 10/11. |
| [ ] | Bandeja del sistema | D | `QSystemTrayIcon`: cerrar a bandeja, menú con reproducir/pausar/siguiente/salir y restauración al hacer clic. |
| [ ] | Navegación desktop | D | `Inicio · Biblioteca · Artistas · Géneros · Ajustes`; sin Destacados ni Carpetas en la barra. |
| [ ] | Navegación móvil | M | Barra inferior `Inicio · Biblioteca · Buscar · Ajustes`; Artistas y Géneros como pestañas de Biblioteca. |
| [ ] | Onboarding | D/M | Tour de primera ejecución con la navegación v5; no reaparece tras actualizar. |
| [ ] | Búsqueda global | D/M | Resultados de biblioteca y comandos desde cualquier vista, con teclado y lector de pantalla. |
| [ ] | Atajos y controles multimedia | D/M | Atajos de teclado, SMTC vía `souvlaki` (`HWND` en `desktop-ffi`) y `Media3 1.11.1` / `MediaSession` en Android. |
| [ ] | Archivos abiertos | D/M | Asociación de audio, allowlist en el core (`ensure_library_path` + `opened_paths`), cola de archivos pendientes y `--tray`. |
| [ ] | Diálogos nativos | D | Selector de carpetas, revelar en Explorer y abrir enlace externo sin WebView. |
| [ ] | Ventana flotante | D | Ventana transparente frameless always-on-top en Windows; bounds persistidos, transporte y cierre que no mata la app. |
| [ ] | Mini player y barra | D/M | Barra de reproducción y mini player consumen el mismo `PlayerSnapshot` del core. |

## Biblioteca

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Indexado | C | Carpetas añadidas/eliminadas, escaneo incremental, `AudioHash` y limpieza de pistas ausentes sin bloquear la UI. |
| [ ] | Esquema v5 limpio | C | Nueva SQLite v5 sin migraciones legacy (`dafhi`/`dopamine`) ni importación de `localStorage` WebView2. |
| [ ] | Carpetas | D/M | Viven en Ajustes; picker nativo en Windows y `/Music` + `READ_MEDIA_AUDIO` en Android. |
| [ ] | Inicio | D/M | Recientes, top y playlists; absorbe Destacados sin vista aparte. |
| [ ] | Biblioteca | D/M | Pestañas Canciones y Álbumes, búsqueda local, alternancia lista/cuadrícula y orden/filtro por columna. |
| [ ] | Artistas | D/M | Sección propia con imagen, biografía y discografía; en móvil es pestaña de Biblioteca. |
| [ ] | Géneros | D/M | Sección propia con álbumes y pistas; en móvil es pestaña de Biblioteca. |
| [ ] | Metadatos de uso | C | Rating, love, reproducciones, skips, recientes y más escuchados sobreviven a reindexados y sync. |
| [ ] | Artistas: info externa | D/M | Biografía y fotos con caché, refresco configurable y opción de desactivar; sin bloquear la vista. |
| [ ] | Portadas y paleta | C | Arte embebido/carpeta, caché, portada por álbum y paleta OKLCH extraída en el core. |
| [ ] | Acciones de pista | D/M | Menú contextual, multi-selección, añadir a cola/playlist, revelar archivo y copiar metadatos. |

## Reproducción

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Player en el core | C | Cola, índice, shuffle, repeat, sleep timer, sesión y EOF automático viven en Rust; shells solo dibujan y envían comandos. |
| [ ] | Transporte | C | Play/pause/resume/stop/seek/volumen desde Qt (`cxx`), Android (`UniFFI`) y API agéntica con estado único. |
| [ ] | Now Playing | D/M | Vista completa en desktop; en móvil safe areas y controles táctiles; sin regresiones de fps. |
| [ ] | Cola | D/M | Panel del player; reordenar, quitar, limpiar y ver la pista actual sin salir de Now Playing. |
| [ ] | Sleep timer | D/M | Menú del player, duración restante visible y parada suave al terminar. |
| [ ] | Controles configurables | D/M | El usuario elige qué controles ve; la elección persiste en `SettingsStore` y se sincroniza. |
| [ ] | Letras | D/M | Heurística: palabra si hay alineación, línea si no; scroll, tamaño y contraste AA. |
| [ ] | Lyrics Studio | D/M | Se abre desde Letras/Now Playing, no desde la barra; editar y guardar tiempos sin perder la pista. |
| [ ] | Alineado local (desktop) | D | Lite/Turbo/Studio ONNX (`ort 2.0.0-rc` DirectML/CPU) con descarga bajo demanda, cancelación y reparación. |
| [ ] | Alineado en móvil | M | Sin ONNX en el APK: `.lrc`/LRCLIB local y delegación de Lite/Turbo/Studio al desktop por LAN. |
| [ ] | Gapless y crossfade | C | Gapless real entre pistas y crossfade configurable sin cortes ni clics. |
| [ ] | ReplayGain y loudness | C | Modos track/album/off y loudness ISO 226 dependiente de volumen, sin bombear. |
| [ ] | Salida de audio | D | Selección de dispositivo, persistencia en `SettingsStore` y fallback al predeterminado si desaparece. |
| [ ] | Medidores y modo ambiente | D/M | Medidores lock-free y modo ambiente con volumen persistido en `SettingsStore`. |
| [ ] | Restauración de sesión | C | Pista, posición, cola y modo restaurados tras reiniciar; no se restaura si la pista ya no existe. |

## Playlists, Mood v2 y Agente

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Playlists | C | Crear, renombrar, borrar, añadir/quitar pistas y leer `.m3u8` sin corromper archivos del usuario. |
| [ ] | Accesos contextuales | D/M | Se abren desde Inicio, cabecera de Biblioteca y comandos; no son sección fija de la barra. |
| [ ] | Playlists de agente | C | La API/CLI puede leer mood/embeddings y crear o editar playlists con validación del core. |
| [x] | Mood v2 (CLAP ONNX) | C | `Xenova/clap-htsat-unfused` cuantizado (~34 MB ONNX, Apache-2.0) en desktop: embeddings 512d + anclas (valence, energía, instrumentalidad, etiquetas) + tempo/key DSP. |
| [ ] | Análisis al importar | C | Corre en segundo plano al indexar en desktop, con progreso, cancelación y reintento; sin bloquear UI ni audio. |
| [ ] | Delegación al desktop | M | El móvil usa fallback DSP rápido offline y delega Mood v2 ONNX al desktop por LAN; cero nube. |
| [ ] | Similitud | C | `find_similar_tracks` usa embeddings CLAP + features DSP con resultados estables y explicables. |
| [ ] | Badge de análisis | D/M | Muestra dimensiones y etiquetas útiles; se actualiza al terminar el análisis. |
| [ ] | CLI y arranque perezoso | C | CLI habla HTTP si hay `agent.json` vivo; si no, corre one-shot contra SQLite sin abrir audio; `ciacco daemon` toma lock de audio y `agent.json`. |

## EQ y audio

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | EQ paramétrico | C | Hasta 32 bandas (`PK`/`LSC`/`HSC`/`LP`/`HP`) con ganancia/frecuencia/Q; sin zipper noise ni denormales. |
| [ ] | Editor compacto | D/M | Curva editable y 8 bandas para ajustar lo común sin abrir el editor avanzado. |
| [ ] | Editor avanzado | D | 32 bandas, tipos de filtro y valores numéricos en Qt/QML conservando el lenguaje visual de Ciacco. |
| [ ] | Perfiles por salida | C | Un perfil por dispositivo de salida, con fallback al predeterminado y sin mezclar curvas. |
| [ ] | Override por pista | C | Ajuste manual por pista que no contamina el perfil del dispositivo ni el álbum. |
| [ ] | AutoEQ | C | Importar perfiles y base incluida; buscar, previsualizar y aplicar. |
| [ ] | Compresión multibanda | C | 3 bandas (crossover Linkwitz-Riley) con umbral, ratio, ataque/release y makeup; sin pumping. |
| [ ] | Bass shelf, balance y loudness | C | Controles conservados en la nueva cadena DSP con limitador único al final. |

## Sync

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Servidor LAN | D | Arranque/parada, puerto y token estables; sobrevive reinicios si está activado. |
| [ ] | Emparejamiento | D/M | QR y código manual; cámara Android con **CameraX 1.7.0 + ML Kit 17.3.0 bundled** y código manual de respaldo. |
| [ ] | Espejo completo | C | Archivos, playlists, reproducciones y ajustes; ajustes ligados al dispositivo quedan locales. |
| [ ] | Programación | M | Diaria a hora configurable; se salta sin red o batería baja y se reanuda después. |
| [ ] | Sin espacio y reintentos | M | Pausa y avisa sin borrar datos; tres intentos con backoff y espera a la próxima ejecución. |
| [ ] | Conflicto | C | El desktop manda; el móvil refleja altas y bajas sin resucitar pistas borradas. |
| [ ] | Sesiones y control | D/M | Ver dispositivos conectados y controlar transporte/volumen de forma remota. |
| [ ] | Coste medido | D/M | Tiempo y almacenamiento medidos con la biblioteca real en dispositivo físico. |

## Apariencia y Sinestesia

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Tema y acento | D/M | Dark/light/system, acento manual, seguir portada y fallback; contraste AA en ambos temas. |
| [ ] | Bokeh por instrumentos | D/M | Rediseñado para separar instrumentos en tiempo real por DSP multi-banda + mid-side/transientes/centroide (sin stems ONNX offline). |
| [ ] | Lava y Rorschach | D/M | Lava pulido (más lento, menos saturado) + Rorschach (formas y color desde portada, movimiento desde espectro). |
| [ ] | Intensidad y Lite | D/M | Adaptativa a la energía de la pista (`off`/`sutil`/`intenso` + sensibilidad) y modo Lite para equipos sin GPU. |
| [ ] | Movimiento reducido | D/M | `prefers-reduced-motion` / ajuste de sistema desactiva animaciones fuertes sin ocultar información. |
| [ ] | 80 % estética | D/M | Jerarquía nueva v5, lenguaje visual reconocible y sin trucos web genéricos. |

## Integraciones y release

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Discord | D | Rich Presence desde `desktop-ffi` con portada, técnica, botones y estado idle según `SettingsStore`. |
| [ ] | Updater e instalador Windows | D | Inno Setup o NSIS con `windeployqt --qmldir` + manifiesto `minisign` desde `desktop-ffi` (Authenticode diferido). |
| [ ] | Licencia Qt LGPLv3 | D | Solo módulos LGPLv3 (check CI contra GPLv3-only), DLLs dinámicas reemplazables y avisos/oferta en About. |
| [ ] | MediaSession y FGS Android | M | `Media3 1.11.1` + `PlaybackForegroundService` (`mediaPlayback`) + `SyncForegroundService` (`dataSync`) estables. |
| [ ] | Permisos y almacenamiento | M | `READ_MEDIA_AUDIO`, `POST_NOTIFICATIONS`, `CAMERA` y battery optimization explicados y probados. |
| [ ] | Safe areas y back | M | Edge-to-edge, predictive back, rotación y `onTaskRemoved` sin perder reproducción. |
| [ ] | Identidad y SDKs Android | M | `applicationId` v5 limpio, `compileSdk 37.1`, `targetSdk 36`, `minSdk 26`, NDK r30, `JNA >= 5.16` y 16 KB verificado. |
| [ ] | Canal GitHub APK v5 | M | APK arm64 firmado con updater (`REQUEST_INSTALL_PACKAGES` + `FileProvider`); Play Store AAB en flavor aparte después. |
| [ ] | Físico, no emulador | M | Batería (`batterystats`), temperatura, arranque en frío y 60/120 Hz medidos en teléfono real. |

## Accesibilidad y calidad

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | WCAG AA | D/M | Contraste (`>= 4,5:1` texto / `>= 3:1` controles), foco visible, orden de tabulación y nombres accesibles. |
| [ ] | Lectores de pantalla | D/M | Narrator (UIA/`Accessible` en QML) y TalkBack (semántica Compose) leen controles, listas y estado. |
| [ ] | Teclado y DPI/IME | D/M | Operación completa por teclado, IME en búsqueda y layouts limpios a 125/150/200 % y font scale 200 %. |
| [ ] | CI unificado (`ci.yml`) | C/D/M | `cargo fmt/clippy/test`, build Qt + `QtQuickTest`, build Android Compose + `llvm-readelf`/`zipalign -P 16` en push/PR. |
| [ ] | Gates de rendimiento | D/M | Script local desktop (`PrivateUsage`, `>= 143 fps`, `idle <= 2 fps` con audio real) previo a tag `v5*`; móvil 60 fps + PMF medido en físico. |
| [ ] | Sin P0/P1 | D/M | Cero bloqueantes conocidos en biblioteca, reproducción, sync y estabilidad. |

## Después de v5.0

- Wallpaper Engine bridge (solo Windows).
- Linux TUI sobre `ciacco-core`.
- Google Play Store AAB (flavor aparte sin `REQUEST_INSTALL_PACKAGES` y con Play App Signing).
- Restauración completa de audio (denoise, declick, derumble).
- Autoajuste automático del EQ.
- Android TV: solo con spike o app Compose TV aparte sobre `ciacco-core`.
- Salto de Qt 6.12 LTS a Qt 6.13+ tras `2027-04-01` (asumiendo fin de soporte de Windows 10).
