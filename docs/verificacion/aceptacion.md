# Aceptación por plataforma

Consulta la [hoja de ruta](../../ROADMAP.md) y los [resultados por revisión](resultados.md). En filas compartidas, registra Windows y Android por separado.

Estados: `[ ]` **no verificado end-to-end** (puede haber código ya implementado), `[x]` verificado con evidencia ejecutada. Plataformas: **C** = `ciacco-core` / `cli`, **D** = `ciacco-desktop` (Windows Qt/QML), **M** = `ciacco-devices` (Android Compose).

Anota fecha, commit, entorno, [modo de verificación](../verificacion-v5.md), evidencia y límites. Mantén abierta una fila si solo se ha comprobado una parte. Una marca histórica debe volver a contrastarse con el corte que se va a distribuir.

## Qué volver a comprobar

El [registro de cambios](../cambios.md) recoge las funciones posteriores al
ensayo de diciembre. Repite las rutas afectadas de Inicio, Buscar, Plugins y
cola, incluidas las listas y reacciones de invitado, antes de trasladar una conclusión a otra compilación. Las cifras, fallos
y hashes de cada ensayo permanecen asociados a su revisión.

## Shell y navegación

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Arranque y single-instance | D | Segunda instancia enfoca la primera y encola archivos; un solo proceso (`QLocalServer`) y un solo lock de DB/audio. |
| [ ] | Ventana y titlebar | D | Min/max/cerrar, arrastre (`startSystemMove`), doble clic para maximizar y DPI 100–200 % correctos en Windows 10/11. |
| [ ] | Bandeja del sistema | D | `QSystemTrayIcon`: cerrar a bandeja, menú con reproducir/pausar/siguiente/salir y restauración al hacer clic. |
| [ ] | Navegación desktop | D | Barra amplia y compacta con Buscar, Inicio, Destacados, Plugins, colección, Letras y Ajustes. Volver conserva vista, selección y foco. |
| [ ] | Búsqueda en Ajustes | D | Comprobar consultas sin tildes, flechas, activación y Esc. Abrir un destino sin conceder permisos, iniciar descargas ni buscar actualizaciones. |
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
| [ ] | Detección de cambios | C/D | Desactivada por defecto. Activar, añadir una pista, reiniciar, desconectar una unidad y comprobar que se preservan las referencias. Apagar y verificar el escaneo manual. |
| [ ] | Esquema v5 limpio | C | Nueva SQLite v5 sin migraciones legacy (`dafhi`/`dopamine`) ni importación de `localStorage` WebView2. |
| [ ] | Carpetas | D/M | Archivos locales y Ajustes permiten añadir, navegar, filtrar y reescanear carpetas en Windows. Comprobar `/Music` + `READ_MEDIA_AUDIO` en Android. |
| [ ] | Inicio | D/M | En escritorio, probar recientes, Destacados y los estados sin colección, con fuentes y sin Internet. Revisar también el inicio móvil. |
| [ ] | Biblioteca | D/M | Canciones, Álbumes, Favoritas, Listas y Archivos locales en Windows. Búsqueda, orden y filtros conservan contexto en cada interfaz. |
| [ ] | Artistas | D/M | En Windows, distinguir grafías, conservar miniatura al volver y usar portada acreditada cuando falta un retrato. Revisar biografía y discografía. En móvil, comprobar la pestaña de Biblioteca. |
| [ ] | Géneros | D/M | En Windows, filtrar álbumes y pistas, distinguir «Sin género» de la etiqueta literal y volver del detalle. En móvil, revisar la pestaña de Biblioteca. |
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
| [ ] | Motores de letras | D | Probar [Lite, Turbo y Studio](../producto/windows.md#qué-significa-cada-ejemplo-de-letra). Distinguir alineación con wav2vec2 de la transcripción con Whisper. Comprobar descarga bajo demanda, compatibilidad, cancelación y reparación. |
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
| [ ] | Accesos contextuales | D/M | Comprobar Listas y Favoritas desde la barra de Windows y sus accesos en móvil. Distinguir listas editables, archivos escaneados y colecciones de cuenta. |
| [ ] | Playlists de agente | C | La API/CLI puede leer mood/embeddings y crear o editar playlists con validación del core. |
| [x] | Mood v2 (CLAP ONNX) | C | Evidencia histórica de [CLAP en CPU](../verificacion-v5.md#m6--modelos-onnx-opcional-ci-en-tags-v5). `Xenova/clap-htsat-unfused` cuantizado, vectores de 512 dimensiones, anclas, tempo y tonalidad. Repetir M6 sobre el binario que se proponga distribuir. |
| [ ] | Análisis al importar | C/D | Apagado por defecto, también con preferencia ausente. Probar acción manual, activación explícita, cancelación y reintento sin bloquear audio ni interfaz. |
| [ ] | Delegación al desktop | M | El móvil usa fallback DSP rápido offline y delega Mood v2 ONNX al desktop por LAN; cero nube. |
| [ ] | Similitud | C | `find_similar_tracks` usa embeddings CLAP + features DSP con resultados estables y explicables. |
| [ ] | Badge de análisis | D/M | Muestra dimensiones y etiquetas útiles; se actualiza al terminar el análisis. |
| [ ] | CLI y arranque perezoso | C | CLI habla HTTP si hay `agent.json` vivo; si no, corre one-shot contra SQLite sin abrir audio; `ciacco daemon` toma lock de audio y `agent.json`. |

## Fuentes y cuentas

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Internet | C/D | Apagar durante una operación, confirmar que finalizan las consultas externas y se conserva la reproducción local. Reiniciar y comprobar el ajuste y la independencia de LAN. |
| [ ] | Catálogo e instalación | C/D | Probar caché, ZIP alterado, permisos nuevos y desconexión de un servicio. Distinguir instalación, activación y cuenta. |
| [ ] | Actualización de un plugin | C/D | En Servicios, distinguir instalados de disponibles. Probar catálogo anterior, versión incompatible, consentimiento cancelado y actualización autorizada. Conservar configuración y sesión según el contrato. |
| [ ] | Canciones de un artista | C/D | Buscar un artista con dos fuentes, solicitar la página siguiente y comprobar duplicados, cobertura parcial, error y vuelta a Buscar. |
| [ ] | [Listas y reacciones de invitado](../integraciones/plugins.md#listas-y-reacciones-locales) | C/D | Guardar una referencia, reiniciar y volver a abrirla. Probar IDs que solo difieren en mayúsculas, marcar y quitar preferencias, comprobar sugerencias sin alterar la cola y rechazar persistencia en `sessionOnly`. |
| [ ] | Continuidad de radio | C/D | Pasar entre dos tandas, intercalar una pista manual, cambiar de fuente y descartar respuestas tardías. Probar pista suelta con Repetir todo. |
| [ ] | Consulta de cuenta | C/D | Mostrar la única fuente sin pedir sus listas. Elegir fuente, denegar acceso, fallar la segunda página, reintentar y revocar. Confirmar que consultar no importa ni sobrescribe datos locales. |
| [ ] | Cola de búsqueda | C/D | Elegir un resultado entre dos ocurrencias repetidas. Verificar orden e identidad, fallo de Anterior y pausa durante una respuesta pendiente. Probar la radio por separado. |
| [ ] | Descarga de una pista | C/D | Rechazar la misma transferencia simultánea, reintentar tras error, localizar la copia y distinguir el mismo ID en dos fuentes. |
| [ ] | Escucha integrada | C/D | Verificar una fuente autorizada con su origen, calidad, avance, salto y cola mixta. Probar caída del servicio y recuperación local. |
| [ ] | Importación | C/D | Distinguir referencias y audio, conservar orden y repetidos, reintentar sin duplicar y rechazar persistencia en `sessionOnly`. |

## EQ y audio

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | EQ paramétrico | C | Hasta 32 bandas (`PK`/`LSC`/`HSC`/`LP`/`HP`) con ganancia/frecuencia/Q; sin zipper noise ni denormales. |
| [ ] | Editor de bandas | D/M | Ajustar las 10 bandas en [Windows](../../desktop/qml/views/EqualizerView.qml). En [Android](../../devices/app/src/main/java/io/ciacco/app/ui/Sheets.kt), editar las 8 visibles y comprobar que se conservan las otras dos. |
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
| [ ] | Movimiento reducido | D/M | La preferencia de movimiento reducido desactiva animaciones fuertes sin ocultar información. |
| [ ] | Coherencia visual | D/M | Recorrer la [matriz visual](../producto/diseno.md#revisión-por-pantalla) con evidencias antes y después en ambos tamaños. Evaluar Compose con su propia navegación. |

## Integraciones y release

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Discord | D | Rich Presence desde `desktop-ffi` con portada, técnica, botones y estado idle según `SettingsStore`. |
| [ ] | Updater e instalador Windows | D | Despliegue Qt y NSIS firmado en Windows limpio. Comprobar aviso de actualización manual, coexistencia con v4, salto real entre versiones, desinstalación y retorno con datos intactos. |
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
