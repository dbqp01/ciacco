# Aceptación por plataforma

Consulta la [hoja de ruta](../../ROADMAP.md) y los [resultados por revisión](resultados.md). En filas compartidas, registra Windows y Android por separado.

Estados: `[ ]` **no verificado end-to-end** (puede haber código ya implementado), `[x]` verificado con evidencia ejecutada. Plataformas: **C** = `ciacco-core` / `cli`, **D** = `ciacco-desktop-ui` (Windows Rust nativo), **M** = `ciacco-devices` (Android Compose).

Anota fecha, commit, entorno, [modo de verificación](../verificacion-v5.md), evidencia y límites. Mantén abierta una fila si solo se ha comprobado una parte. Qt se retiró del árbol; toda prueba que menciona ese renderer constituye evidencia histórica exclusivamente. Una marca histórica debe volver a contrastarse con el corte que se va a distribuir.

## Qué volver a comprobar

El [CI del 22 de diciembre de 2026](https://github.com/dbqp01/ciacco/actions/runs/50983169065) corresponde a `main` en `3bdf0a13`; el [instalador v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) a `e25d1ed4`. Para la siguiente entrega, repetir en Windows visible las rutas de Buscar, Artista, cola, letras y atajos sobre el candidato exacto. Una prueba de Qt o un despliegue aislado no comprueban la salida de audio, las teclas físicas ni Narrator. Los [cambios por corte](../cambios.md) y las cifras del [ensayo anterior](resultados.md) no son intercambiables.

### Salida física de Windows · Ola 5

22 de diciembre de 2026, Release `b117be9a` (SHA-256 en [rendimiento de Ola 5](rendimiento-ola5.md)). Se usó la salida WASAPI predeterminada, sin cambiar el volumen del sistema, en un escritorio privado con perfiles y tonos sintéticos. Este es el binario posterior a los arreglos de audio de Ola 2 y anterior a los cambios de fuentes de Ola 5.

| Recorrido | Evidencia | Límite |
|---|---|---|
| Transición de 440 Hz (4 s) a 660 Hz (24 s) sin fundido, y con fundido de 1 s | En cada modo: 7 s, 13 cambios de foco y 449 lecturas del medidor WASAPI del proceso; ninguna con pico ≤ 0,00001. | El medidor no es una captura PCM ni una escucha. No descarta microcortes entre muestras ni prueba cómo suena el fundido. |
| Seek desde la barra de transporte | Clic al 64 % de la pista de 24 s: el reloj pasó de 853 a 15 335 ms. Se observó el cambio en 172 ms, incluido el gesto y la sonda. | No es tiempo hasta el primer sonido. |
| Reabrir la misma salida desde Ajustes → Audio | Dos idas de la predeterminada al mismo endpoint explícito (422 y 375 ms hasta observar la preferencia) y dos vueltas (63 y 46 ms). Después de cada cambio avanzó el reloj y se midió señal. | No mide la duración del corte; no se cambió entre dos dispositivos ni se desconectó uno. |

La aceptación de escucha sigue abierta: faltan contraste con señal continua bajo carga de otra aplicación y escucha en el equipo afectado. No se reprodujo el escenario de chat de voz de un juego.

### Continuidad digital durante foco y seek — Ola 6

22 de diciembre de 2026, Windows x64, Release de la base `4116cbfe` (SHA-256 `AA52B4EBBED2D039755F4A19A1878DA342D5DDF5DBCB8C5A00FB30104A575805`). Se lanzó el escritorio real en perfiles temporales sin red, con WASAPI predeterminado y dos WAV mono de 48 kHz: 440 Hz durante 4 s y 660 Hz durante 24 s (amplitudes máximas 256 y 128 sobre 32 768; volumen de la aplicación al 75 %). No se cambió el volumen del sistema.

Se usó [loopback exclusivo del árbol del proceso](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/) para analizar el canal izquierdo PCM16 a 44,1 kHz. En cada pase, dos trabajadores sintéticos alternaron 35 ms de CPU con 15 ms de reposo; se alternó la ventana del reproductor con una ventana de prueba del escritorio privado y luego se pulsó al 64 % de la segunda pista. Se confirmó la ventana activa y el foco con `GetGUIThreadInfo`. Se contaron secuencias de al menos 2 ms con amplitud absoluta ≤5 entre la primera y la última muestra por encima de ese umbral.

| Ajuste | Captura (frames / paquetes) | Focos confirmados | Tramos bajo umbral en foco y transición | Tramos bajo umbral tras seek | Posición antes/después del seek |
|---|---:|---:|---:|---:|---:|
| Gapless, sin fundido | 396 300 / 897 | 16/16 | 0 | 6,94 ms y 6,64 ms | 1 374 → 15 620 ms |
| Fundido de 1 s | 393 653 / 891 | 16/16 | 0 | 7,05 ms | 2 424 → 15 666 ms |

En ambos pases la sesión del PID mostró señal en la salida predeterminada, la frecuencia pasó de 440 a 660 Hz y ningún paquete indicó discontinuidad o error de timestamp. Los tramos medidos en el salto **sí** aparecen en las muestras aun sin bandera de error. La captura del proceso se hace antes de la salida física: no demuestra ausencia de chasquidos, no mide el DAC ni reproduce el chat de voz de un juego. Tampoco prueba la carga dinámica de una cola remota. No se modificó el motor de audio.

## Shell y navegación

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Arranque y single-instance | D | Segunda instancia enfoca la primera y encola archivos; un solo proceso  y un solo lock de DB/audio. |
| [ ] | Ventana y titlebar | D | Min/max/cerrar, arrastre , doble clic para maximizar y DPI 100–200 % correctos en Windows 10/11. |
| [ ] | Bandeja del sistema | D | cerrar a bandeja, menú con reproducir/pausar/siguiente/salir y restauración al hacer clic. |
| [ ] | Navegación desktop | D | Barra amplia y compacta con Buscar, Inicio, Destacados, Plugins, colección, Letras y Ajustes. Volver conserva vista, selección y foco. |
| [ ] | Búsqueda en Ajustes | D | Comprobar consultas sin tildes, flechas, activación y Esc. Abrir un destino sin conceder permisos, iniciar descargas ni buscar actualizaciones. |
| [ ] | Navegación móvil | M | Barra inferior `Inicio · Biblioteca · Buscar · Ajustes`; Artistas y Géneros como pestañas de Biblioteca. |
| [ ] | Onboarding | D/M | Tour de primera ejecución con la navegación v5; no reaparece tras actualizar. |
| [ ] | Búsqueda global | D/M | Resultados de biblioteca y comandos desde cualquier vista, con teclado y lector de pantalla. |
| [ ] | Atajos y controles multimedia | D/M | En la ventana principal Windows, Tab y Mayús+Tab no seleccionan controles; Espacio tras clicar Letra/Cola pausa o reanuda una vez y en Buscar escribe un espacio. Contrastar la [regresión Qt](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_shortcuts.qml) con la ventana visible y la tecla física de reproducir/pausar (SMTC). En Android probar MediaSession por separado. |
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
| [ ] | Artistas | D/M | El [banco Windows de Artistas](rendimiento-ola5.md#flujo-de-artista) comprobó que se ve la portada en el mosaico y abre la ficha local con fuente lenta, con fallo y sin conexión; con la fuente lenta comprobó además biografía y paginación. Cotejar también una [identidad híbrida](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_artist_hybrid.qml) y un homónimo sin corroborar al abrir desde Buscar y Biblioteca. Distinguir portada de álbum de foto del artista. En móvil, comprobar la pestaña de Biblioteca. |
| [ ] | Géneros | D/M | En Windows, filtrar álbumes y pistas, distinguir «Sin género» de la etiqueta literal y volver del detalle. En móvil, revisar la pestaña de Biblioteca. |
| [x] | Metadatos de uso | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. En `cargo test --workspace --locked -j 1`, `db::tests` y `sync::tests` ejercitaron `records_plays_skips`, `full_scan_rereads_sidecars_without_resetting_usage`, `keeps_tracks_of_missing_folder_and_restores_stats_on_reinsert`, `stats_follow_the_audio_hash_when_a_folder_is_renamed` y `sync_stats_merge_keeps_local_progress`: rating, love, reproducciones y skips sobreviven a reindexado, renombrado de carpeta, reinserción y mezcla de sync. Son pruebas de core; no cubren la interfaz ni Android. |
| [ ] | Artistas: info externa | D/M | Biografía y fotos con caché, refresco configurable y opción de desactivar; sin bloquear la vista. |
| [ ] | Portadas y paleta | C | Arte embebido/carpeta, caché, portada por álbum y paleta OKLCH extraída en el core. |
| [ ] | Acciones de pista | D/M | Menú contextual, multi-selección, añadir a cola/playlist, revelar archivo y copiar metadatos. |

## Reproducción

| | Función | Plat. | Criterio |
|---|---|---|---|
| [x] | Player en el core | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. En `cargo test --workspace --locked -j 1`, `player::tests` y `audio::tests` ejercitaron `eof_advances_queue_and_records_play_stats`, `repeat_one_all_and_off_behave_accurately_on_eof`, `sleep_timer_end_of_track_stops_on_eof_and_resets`, `session_save_and_missing_file_restore_guard`, cola, shuffle, reordenado y promoción gapless/crossfade. Son pruebas del core; no acreditan la salida física ni los shells Android/Qt. |
| [ ] | Transporte | C | Play/pause/resume/stop/seek/volumen desde el shell Rust, Android (`UniFFI`) y API agéntica con estado único. |
| [ ] | Now Playing | D/M | Vista completa en desktop; en móvil safe areas y controles táctiles; sin regresiones de fps. |
| [ ] | Cola | D/M | Reordenar, quitar y limpiar desde el player. En Windows verificar que la pista suelta desde Biblioteca o Buscar puede continuar sin perder inserciones manuales; «solo esta pista» no activa la radio. Comparar con la [prueba local](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_local_queue_continuation.qml); validar el proveedor por separado. |
| [ ] | Sleep timer | D/M | Menú del player, duración restante visible y parada suave al terminar. |
| [ ] | Controles configurables | D/M | El usuario elige qué controles ve; la elección persiste en `SettingsStore` y se sincroniza. |
| [ ] | Letras | D/M | Heurística: palabra si hay alineación, línea si no; scroll, tamaño y contraste AA. |
| [ ] | Lyrics Studio | D/M | Se abre desde Letras/Now Playing, no desde la barra; editar y guardar tiempos sin perder la pista. |
| [ ] | Motores de letras | D | Probar [Lite, Turbo y Studio](../producto/windows.md#qué-significa-cada-ejemplo-de-letra). Distinguir alineación con wav2vec2 de la transcripción con Whisper. Comprobar descarga bajo demanda, compatibilidad, cancelación y reparación. |
| [ ] | Alineado en móvil | M | Sin ONNX en el APK: `.lrc`/LRCLIB local y delegación de Lite/Turbo/Studio al desktop por LAN. |
| [ ] | Gapless y crossfade audibles | C/D | Las [tres pruebas obligatorias en Windows](https://github.com/dbqp01/ciacco/blob/473bc137/scripts/windows/test-ci-rust.py) verifican la transición y la reanudación de seek sobre PCM en memoria. Escuchar dos pistas distinguibles en salida física, con y sin crossfade, al cambiar de app y mientras carga la cola. |
| [ ] | ReplayGain y loudness | C | Modos track/album/off y loudness ISO 226 dependiente de volumen, sin bombear. |
| [ ] | Salida de audio | D | Selección de dispositivo, persistencia en `SettingsStore` y fallback al predeterminado si desaparece. |
| [ ] | Medidores y modo ambiente | D/M | Medidores lock-free y modo ambiente con volumen persistido en `SettingsStore`. |
| [ ] | Restauración de sesión | C | Pista, posición, cola y modo restaurados tras reiniciar; no se restaura si la pista ya no existe. |

## Playlists, Mood v2 y Agente

| | Función | Plat. | Criterio |
|---|---|---|---|
| [x] | Playlists | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. `cargo test --workspace --locked -j 1` pasó `db::tests` (62 pruebas, incluidas creación, renombrado, borrado, añadir/quitar pistas, M3U/EXTINF, codificación ANSI, contención de rutas y enlaces simbólicos/junctions en la carpeta gestionada). No prueba listas de usuario corruptas ni la interfaz de escritorio o Android. |
| [ ] | Accesos contextuales | D/M | Comprobar Listas y Favoritas desde la barra de Windows y sus accesos en móvil. Distinguir listas editables, archivos escaneados y colecciones de cuenta. |
| [ ] | Playlists de agente | C | La API/CLI puede leer mood/embeddings y crear o editar playlists con validación del core. |
| [x] | Inferencia CLAP del core en Windows | C | La [prueba ONNX del tag v5.0.1](https://github.com/dbqp01/ciacco/actions/runs/50976087505) calculó un vector normalizado de 512 dimensiones a partir de un tono sintético. No mide calidad de recomendaciones, tempo ni tonalidad. Repetir [M6](../verificacion-v5.md#m6--modelos-onnx-opcional-ci-en-tags-v5) en el próximo corte. |
| [ ] | Análisis al importar | C/D | Apagado por defecto, también con preferencia ausente. Probar acción manual, activación explícita, cancelación y reintento sin bloquear audio ni interfaz. |
| [ ] | Delegación al desktop | M | El móvil usa fallback DSP rápido offline y delega Mood v2 ONNX al desktop por LAN; cero nube. |
| [x] | Similitud | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. `ml::tests` de `cargo test --workspace --locked -j 1`: `find_similar_tracks_scored_orders_by_clap_and_dsp_descending` y `stores_analyses_by_hash_and_ranks_similar_tracks`. Usa vectores y análisis sintéticos; no mide calidad de recomendaciones ni ejecuta ONNX con audio real. |
| [ ] | Badge de análisis | D/M | Muestra dimensiones y etiquetas útiles; se actualiza al terminar el análisis. |
| [ ] | CLI y arranque perezoso | C | Con perfil aislado probar consulta por HTTP a un agente vivo y, sin agente, lectura local en modo one-shot. Para transporte, comprobar arranque del escritorio o rechazo con `--no-launch`; probar daemon aparte. Ver [modos de la CLI](../../cli/README.md). |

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
| [ ] | Ediciones locales y de proveedores | C/D | Ola 6, sobre `4116cbfe` + parche. La [prueba Qt con biblioteca y dos fuentes](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_unified_library.qml) ejercitó reproducción mixta con prioridad por copia exacta, duplicados de la lista, años conocidos, resultados parciales y funcionamiento sin conexión. El guardado se inició explícitamente. Son fixtures locales; queda comprobar catálogos cambiantes de proveedores reales y persistencia en un perfil de uso prolongado. |
| [ ] | Descarga de una pista | C/D | Rechazar la misma transferencia simultánea, reintentar tras error, localizar la copia y distinguir el mismo ID en dos fuentes. |
| [ ] | Escucha integrada | C/D | Verificar una fuente autorizada con su origen, calidad, avance, salto y cola mixta. Probar caída del servicio y recuperación local. |
| [ ] | Importación | C/D | Distinguir referencias y audio, conservar orden y repetidos, reintentar sin duplicar y rechazar persistencia en `sessionOnly`. |

## EQ y audio

| | Función | Plat. | Criterio |
|---|---|---|---|
| [x] | EQ paramétrico | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. En `audio::tests` (`cargo test --workspace --locked -j 1`), `parametric_32_bands_support_all_five_filter_kinds` y `biquad_flushes_denormals_and_smooths_parameter_jumps` cubren los cinco tipos, 32 bandas, denormales y saltos suavizados. No mide respuesta audible con micrófono ni prueba los editores de interfaz. |
| [ ] | Editor de bandas | D/M | Ajustar las 10 bandas en [Windows](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/EqualizerView.qml). En Android, editar las bandas visibles y comprobar que se conservan las otras dos. |
| [ ] | Editor avanzado | D | 32 bandas, tipos de filtro y valores numéricos en el shell Rust conservando el lenguaje visual de Ciacco. |
| [x] | Perfiles por salida | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. `eq_patches_target_default_and_active_device_profiles` y `device_eq_profiles_fall_back_to_default` pasaron en `cargo test --workspace --locked -j 1`: cada dispositivo conserva su curva, el parche por defecto se aplica donde falta perfil y la curva activa no se mezcla. No prueba cambio de dispositivo WASAPI real. |
| [x] | Override por pista | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. `eq_device_profiles_and_track_overrides_roundtrip`, `per_track_override_survives_unrelated_settings_sync` y `recycled_queue_id_cannot_apply_another_recording_equalizer` pasaron en `cargo test --workspace --locked -j 1`: el ajuste manual por pista no contamina el perfil del dispositivo y no se reaplica a otra grabación. Son pruebas de core, no de la interfaz. |
| [ ] | AutoEQ | C | Importar perfiles locales y buscar perfiles bajo demanda con red (el árbol de resultados no se empaqueta); previsualizar y aplicar. |
| [ ] | Compresión multibanda | C | 3 bandas (crossover Linkwitz-Riley) con umbral, ratio, ataque/release y makeup; sin pumping. |
| [x] | Bass shelf, balance y loudness | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. `bass_shelf_and_preamp_shape_low_end_as_configured`, `balance_attenuates_only_the_opposite_channel`, `loudness_shelves_follow_volume_curve` y `linear_processing_keeps_headroom_for_post_volume_limiting` pasaron en `cargo test --workspace --locked -j 1`. Son pruebas de DSP en memoria; no miden salida física ni pumping con música real. |

## Sync

| | Función | Plat. | Criterio |
|---|---|---|---|
| [ ] | Servidor LAN | D | Arranque/parada, puerto y token estables; sobrevive reinicios si está activado. |
| [ ] | Emparejamiento | D/M | QR y código manual; cámara Android con **CameraX 1.7.0 + ML Kit 17.3.0 bundled** y código manual de respaldo. |
| [x] | Listas LAN homónimas con extensiones distintas | C | Ola 6, base `4116cbfe` + parche. Las [dos regresiones](../../crates/ciacco-core/src/sync/tests.rs) fallaron antes del arreglo y pasaron en Windows con el módulo `sync::tests` (18/18). El manifiesto conserva los IDs de `Mix.m3u` y `Mix.m3u8`: reordenar/reintentar no crea copias, borrar una en el PC conserva la otra y no modifica una lista propia del receptor. Se probó la migración de un marcador previo y el rechazo de IDs repetidos. Es una prueba de archivos sintéticos, no una prueba en teléfono. |
| [x] | Espejo completo | C | Ola 10, 23 dic 2026, Windows, base `93f77cba` + parche. `localhost_e2e_sync_range_resume_cancellation_and_incremental_prune` (módulo `sync::tests`, `cargo test --workspace --locked -j 1`, servidor LAN local con archivos sintéticos) comprobó archivos, listas, reproducciones, letras y ajustes espejados; `theme`, acento y volumen viajan, mientras `sync_token` y `output_device` quedan locales. No es una prueba en teléfono ni valida el protocolo contra una versión anterior. |
| [x] | Cancelar una letra lateral mientras se esperan sus cabeceras | C | Ola 5 sobre `b117be9a` + parche local. En la [regresión LAN con servidor de prueba](../../crates/ciacco-core/src/sync/tests.rs), el cliente canceló en menos de 2 s sin esperar el timeout de lectura de 60 s; audio y `.lrc` anteriores intactos, sin temporal residual. No acredita la sincronización completa en un teléfono. |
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
| [ ] | Discord | D | Rich Presence desde la integración del escritorio Rust (pendiente de conectar/verificar) con portada, técnica, botones y estado idle según `SettingsStore`. |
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
| [ ] | Contraste y semántica accesible | D/M | Medir contraste (objetivo: ≥ 4,5:1 texto y ≥ 3:1 controles), nombres, roles y estados. En Windows respetar Tab inerte; no añadir recorrido ni anillo por tabulación. Esto no certifica conformidad WCAG AA. |
| [ ] | Lectores de pantalla | D/M | Narrator (UIA/`Accessible` en QML) y TalkBack (semántica Compose) leen controles, listas y estado. |
| [ ] | Teclado y DPI/IME | D/M | Comprobar atajos explícitos e IME en escritura sin asumir navegación por Tab en Windows; verificar escalado a 100/125/150/200 %. Probar tamaño de fuente al 200 % en Android. |
| [x] | CI nativo del push a main | C/D/M | [`3bdf0a13`](https://github.com/dbqp01/ciacco/actions/runs/50983169065): Rust core/CLI en Linux, FFI y transiciones de audio en Windows, suites de escritorio, controles QML y despliegue aislado; Android compiló el APK debug y comprobó la alineación de 16 KB. Sin CLAP de tag, publicación, escucha ni teléfono físico. |
| [ ] | Presupuestos de rendimiento | D/M | Medir [objetivos de escritorio y móvil](rendimiento.md#presupuestos-de-rendimiento) con Release visible y equipo identificado. Separar CPU, cuadros y memoria privada en Windows; PMF en teléfono físico. No son gates automáticos del tag. |
| [ ] | Sin P0/P1 | D/M | Cero bloqueantes conocidos en biblioteca, reproducción, sync y estabilidad. |
