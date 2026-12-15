# Auditoría del plan core/desktop/devices (2026-12-13)

> [!NOTE]
> **Auditoría histórica previa a la ejecución v5.** Los hallazgos documentan riesgos
> del momento; el estado actual está en `docs/checklist-producto-1.0.md` y la
> arquitectura vigente en `docs/arquitectura.md`.

46 hallazgos confirmados por un workflow de 8 agentes (4 auditores + 4 verificadores adversariales) contra el código real y los planes. Cada hallazgo cita archivos y líneas; las rutas se muestran relativas al repo.

## Riesgo alto (17)

### API agéntica

agent_api.rs no se puede mover tal cual: usa tauri::async_runtime::spawn, helpers de lib.rs (now_playing_snapshot, align_track_local, analysis_job_active/pending_analysis_tracks/start_analysis_job) y next/previous solo emiten un evento que depende de la cola de la UI. Su contexto no incluye settings ni sync, así que lee ajustes de la DB y no ve el estado LAN. El volumen lo escribe solo en la DB y el motor, sin el Mutex de settings ni aviso a la UI. Además agent.json se escribe y borra desde el ciclo de vida Tauri (solo desktop); en headless no hay dueño definido de puerto, token ni borrado.

Evidencia: src-tauri/src/agent_api.rs:35-43,97,461,600,623,648-660,686-706,808,815,867-881,896-904; src-tauri/src/lib.rs:2325-2345,2546-2552; docs/reglas-uso-agentico.md:69-70; docs/plan-core-desktop-devices.md:216-217

Pregunta abierta: En modo headless, ¿el CLI levanta también la API loopback y escribe agent.json, o solo enlaza el core y habla con la app? Si app y CLI corren a la vez, ¿quién posee agent.json, el puerto y el token?

Cómo cerrarlo: Mover la API al core con runtime Tokio propio y EventSink; exponer next/previous sobre el Player del core; un único dueño de agent.json (lock y borrado en Drop/exit); incluir settings/sync en el contexto; mantener el contrato HTTP y no exponer el token en /settings; test app+CLI concurrentes.

### Android: JNI, paquete y ndk_context

Los módulos que se mueven contienen puentes JNI a clases Kotlin del proyecto Tauri, con paquete fijo com.dbqp01.dafhi y símbolos JNI exportados con ese nombre; el contexto nativo lo inicializa tao (ndk_context). Un shell Qt no trae TauriActivity, ni esas clases, ni inicializa ese contexto: MediaSession/FGS (shell), sync en background (core) y la instalación de APK quedan desconectados. Si devices cambia de applicationId, además cambia el directorio de datos y se pierden biblioteca/ajustes existentes.

Evidencia: src-tauri/src/audio/media_controls.rs:1-7,317,483-520; src-tauri/src/sync/background_android.rs:14,128-132,206; src-tauri/src/sync/discovery.rs:207,226-228,249-268; src-tauri/src/integrations/updater.rs:716,741-783; scripts/patch-android-project.mjs:6-9,226-238,868,882,889,1414-1419; .github/workflows/android-apk.yml:62-70; docs/plan-core-desktop-devices.md:142-149; docs/plan-rust-nativo.md:245

Pregunta abierta: ¿devices conserva el applicationId com.dbqp01.dafhi y los nombres de clases/servicios para heredar datos, o usa paquete nuevo con migración y nuevos símbolos JNI? ¿Quién inicializa ndk_context (o su sustituto) en QtActivity y dónde viven Kotlin/JNI: crate Rust android dentro de devices, o C++?

Cómo cerrarlo: Decidir paquete e inicialización nativa en Fase 0/1; escribir los stubs Kotlin (Activity, PlaybackForegroundService, SyncForegroundService, setMulticastLock, installApk) y el arranque de contexto fuera de scripts/patch-android-project.mjs; probar en CI Android un arranque Qt con sync y reproducción.

### Android: identidad, firma, minSdk y distribución

El plan vigente no fija package, firma ni canal de distribución. Android hoy usa com.dbqp01.dafhi, hardcodeado en JNI, keep rules y AUMID, y el core asume ese mismo package para migrar Dafhi.db; el prototipo Qt usa io.ciacco.mobilemock. Si cambia el package o la clave, no hay actualización in-place y los datos app-private (DB, playlists, letras) quedan huérfanos. Qt 6.12 exige API 28 mientras Tauri admite APIs anteriores; el CI actual solo produce APK, no AAB, y Play exige targetSdk 36 desde 2026-08-31, mientras docs/estandares fija 35.

Evidencia: src-tauri/tauri.conf.json:5 (identifier com.dbqp01.dafhi). src-tauri/src/audio/media_controls.rs:3,247,483 (clase JNI y símbolo Java_com_dbqp01_dafhi_...). src-tauri/src/lib.rs:2145-2154 (AUMID com.dbqp01.dafhi) y 2097-2104 (app_data_dir Android). scripts/patch-android-project.mjs:1414-1419 (keep rules com.dbqp01.dafhi). src-tauri/src/db/mod.rs:234 (el core asume el mismo package para migrar Dafhi.db). bench/mobile/README.md:43-44,56 (targetSdk 35, minSdk 28; io.ciacco.mobilemock). .github/workflows/android-apk.yml:108-120 (--apk, no AAB). docs/estandares-skills-por-capa.md:119-121 (targetSdk 35). docs/plan-core-desktop-devices.md:143-150 (Fase 3: 'APK arm64 firmado', sin package ni canal) y 205-206 (Play targetSdk 36+ desde 2026-08-31). Verificado en el código de Tauri 2.13.0: app_data_dir = data_dir + bundle_identifier (C:/Users/akimi/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tauri-2.13.0/src/path/android.rs:150-152).

Pregunta abierta: ¿Se mantienen com.dbqp01.dafhi y la keystore de release para actualizar in-place, o se planifica migración de datos? ¿Play (AAB y Play App Signing) o solo GitHub APK? ¿Se acepta perder las APIs anteriores a 28?

Cómo cerrarlo: ADR Android: package y signing key inmutables, minSdk 28 documentado, targetSdk 36, decisión Play/AAB y prueba en dispositivo real de 'APK Tauri 4.6.2 → APK/AAB Qt conserva datos'; actualizar docs/estandares (target 35→36).

### CI de Qt desktop y Android: toolchain y ABI

No existe workflow Qt. El bench exige Qt 6.12.1 MinGW/mingw1510_64 local; el release actual compila Rust para x86_64-pc-windows-msvc. La elección MinGW vs MSVC (y por tanto el ABI de cxx/staticlib del core) no está tomada. Tampoco hay plan de instalación/caché de Qt ni del kit Android (JDK 21, NDK r30, Gradle 9.5.1/AGP 9.2.1) en Actions; CLAUDE.md dice que no hay toolchain Android local, contradiciendo bench/mobile.

Evidencia: bench/native/README.md:11-16 (Qt 6.12.1 MinGW, toolchain mingw1510_64). .github/workflows/desktop-release.yml:19-36 (Rust target x86_64-pc-windows-msvc; sin Qt). src-tauri/Cargo.toml:9-12 (crate-type rlib; comentario del límite de 65.535 exports de MinGW). bench/mobile/README.md:8-25 (JDK 21, SDK 36/35, NDK r30, Qt Android 6.12.1 local). docs/estandares-skills-por-capa.md:117-133 (toolchain Qt/Android y CI futuro). CLAUDE.md:9 ('localmente no hay JDK/SDK/NDK').

Pregunta abierta: ¿MSVC o MinGW para el shell C++/Qt y con qué target Rust se compila el core? ¿Cómo se instala y cachea Qt y el kit Android en CI?

Cómo cerrarlo: Elegir compilador y fijarlo en presets CMake y en el target Rust; workflow desktop con aqtinstall o caché de Qt + windeployqt + instalador; workflow Android Qt arm64 con JDK 21/NDK r30 y caché de Gradle; medir tiempos y alinear el bench al mismo compilador.

### CI: tests y checks de release

Los dos workflows solo compilan y publican; ninguno ejecuta npm test, npm run check, cargo test/clippy/fmt ni check-versions. plan-v47 ya reconoce 'sin tests Rust en CI'. El único gate es el checklist manual del skill de release, así que un tag puede publicar código sin pasar tests ni validar que tag y versiones coincidan.

Evidencia: .github/workflows/desktop-release.yml:40-99 (checkout, npm ci, Rust, tauri-action; sin tests). .github/workflows/android-apk.yml:19-169 (JDK/SDK/NDK, tauri android build, verificaciones de firma/R8; sin tests). package.json:13 (script test). docs/plan-v47.md:61 ('Sin tests Rust en CI'), 169 (criterio 'cargo test corre en CI'), 198 ('Sin tests en CI'). .claude/skills/release/SKILL.md:8 (precondición manual npm run check + cargo test).

Pregunta abierta: ¿Qué job de CI debe bloquear un tag/release y qué suites entran (workspace Rust, JS, CLI, MCP)?

Cómo cerrarlo: Añadir ci.yml en push/PR con npm ci/test/check, cargo fmt --check, clippy -D warnings y test del workspace + CLI; hacer que los workflows de release usen needs: ci y validar tag contra las versiones.

### Core → crate raíz: eventos y estáticos

Los módulos que el plan mueve enteros llaman hacia el crate raíz del shell: audio emite crate::emit_playback_state_changed y crate::emit_media_control_action; agent_api usa crate::now_playing_snapshot, crate::align_track_local y los helpers de análisis; media_controls usa crate::app_data_dir_cached. Movidos tal cual no compilan fuera de dafhi o fuerzan una dependencia inversa core→shell. El recuento de plan-rust-nativo (3 referencias en wallpaper_bridge, 2 en agent_api, 1 en media_controls) mide usos de tipos Tauri, no estas llamadas, y subestima el trabajo.

Evidencia: src-tauri/src/lib.rs:26-27,72-100,121-123,284-372,949-1072,1194-1230,1246-1262; src-tauri/src/audio/mod.rs:1796,2030,2110,2233,2376,2613-2619; src-tauri/src/audio/media_controls.rs:138-143,403; src-tauri/src/agent_api.rs:461,623,815,867-881; src-tauri/src/wallpaper_bridge.rs:17,52,199; docs/plan-rust-nativo.md:77,178

Pregunta abierta: ¿El seam es un trait EventSink/PathProvider en el core con implementación Tauri en el adaptador, o el core expone canales/streams de estado y el shell los consume? ¿Quién provee app_data_dir y el device name fuera de Tauri?

Cómo cerrarlo: Definir en Fase 1 el trait de eventos y el PathProvider en ciacco-core (impl Tauri en el adaptador, impl nula para tests/headless); mover now_playing_snapshot, align_track_local y los helpers de análisis a módulos del core; sustituir cada crate::emit_* de los módulos movidos por el sink.

### Emparejamiento QR (cámara, ML Kit/CameraX)

El escáner actual es un plugin Tauri (CameraX + ML Kit bundled) con permiso CAMERA y preview nativo; el prototipo QML no declara cámara y el plan-core no menciona QR/cámara/ML Kit. plan-rust-nativo sí incluye ML Kit QR y sync/QR para el plan Compose, pero el shell QML no tiene equivalente decidido.

Evidencia: package.json:19; src-tauri/Cargo.toml:21; src-tauri/src/lib.rs:2197; src/lib/views/SettingsView.svelte:503-534 (bug del filtro QR-only en 516-518); APK 4.6.2 (aapt): CAMERA y servicios androidx.camera.MetadataHolderService y ML Kit; prototipo (aapt): sin CAMERA y sin service; bench/mobile/CMakeLists.txt:8; plan-core sin QR/cámara/ML Kit; docs/plan-rust-nativo.md:41,193,258.

Pregunta abierta: ¿Se conserva el escáner con ML Kit/CameraX en una Activity Kotlin (JNI/cxx) o se reimplementa con Qt Multimedia/ZXing? ¿Entra en v1 del shell QML?

Cómo cerrarlo: Decidir y spike: permiso CAMERA, preview, ML Kit bundled vs ZXing, lectura de QR LAN/WAN y coste de tamaño; probar con el QR real del PC y evitar el bug del filtro QR-only.

### Frontera core/shell en la extracción: puentes Android dentro de módulos que se mueven enteros

El plan mueve audio/, sync/, integrations/ enteros a ciacco-core, pero ahí viven puentes Android que la tabla asigna al shell: MediaSession/JNI en audio/media_controls.rs, dataSync/JNI en sync/background_android.rs, MulticastLock JNI en sync/discovery.rs y el instalador APK JNI en integrations/updater.rs. Moverlos tal cual deja el core dependiendo de clases Kotlin com.dbqp01.dafhi y contradice 'el core no depende de Qt/Tauri'.

Evidencia: docs/plan-core-desktop-devices.md:50-53 (módulos enteros), :59-63 (tabla shell), :189-190 (core sin Tauri/Qt); src-tauri/src/audio/media_controls.rs:234-515; src-tauri/src/sync/background_android.rs:14-211; src-tauri/src/sync/discovery.rs:184-251; src-tauri/src/integrations/updater.rs:600-787; docs/estandares-skills-por-capa.md:130-131.

Pregunta abierta: ¿Se crea una capa android-shell fuera de ciacco-core (Kotlin+JNI o C++/QJni) y se parte cada módulo, o se acepta cfg(target_os=android) con JNI y dependencia de com.dbqp01.dafhi dentro del core?

Cómo cerrarlo: Inventariar todos los cfg(target_os=android) y referencias JNI/Tauri por archivo; extraer los puentes a una crate shell Android en Fase 1; añadir un check de que ciacco-core compila sin Tauri ni clases com.dbqp01.dafhi; actualizar la tabla core/shell.

### Gates de rendimiento

El gate ≥143 fps / idle ≤2 fps es manual y hoy solo lo cumple un mock sin motor de audio en una máquina local; no hay job de CI ni umbral automatizado, y los runners hosted no tienen GPU ni 144 Hz. El bench nativo avisa de que el coste de alimentarlo con audio real está sin medir, y el mock Python no cumple el gate de ≤2% de un núcleo. El gate de Fase 2 puede pasar sin la app real.

Evidencia: docs/estandares-skills-por-capa.md:101-115 (presupuesto 143–144 fps, idle ≤2 fps, CPU total <0,5 %; medir con bench/native) y 145 ('Gate de bench antes de cada release: ≥143 fps, idle ≤2 fps'). docs/plan-core-desktop-devices.md:139-141 (salida de Fase 2: bench ≥143 fps, idle ≤2 fps, sin definir dónde se mide). bench/native/README.md:265-270 (mock sin motor de audio; coste con audio real sin medir). bench/mock/README.md:154-158 (gate ≤2 % de un núcleo no cumplido: 10–14 %). bench/effects/README.md:42-45 (CPU no fiable; los gates de CPU necesitan la app completa).

Pregunta abierta: ¿Dónde y con qué contador se mide la app real con audio antes de cada release?

Cómo cerrarlo: Añadir un modo bench a la app real con reproducción de audio; ejecutarlo en un runner self-hosted con GPU (o en la máquina de desarrollo con resultado archivado), guardar JSON por release contra baseline y bloquear la release si baja del umbral.

### Hueco de releases y continuidad del updater

El plan no define cómo pasan los clientes Tauri al Qt. El updater Tauri consulta GitHub /releases/latest y busca .exe/.apk: una primera release Qt estable posterior a 4.6.2 hará que los 4.6.2 vean 'actualización disponible' y fallen al buscar latest.json, y que Android vea releases sin APK. §1 dice que solo se pausa Android y la Fase 1 dice que se pausan 'las releases'; no queda claro cuándo se publica el desktop Qt. Si hiciera falta un parche Android durante la pausa, el pipeline actual (SDK 34/NDK 26.3) tampoco cumple targetSdk 36 ni 16 KB.

Evidencia: src-tauri/src/integrations/updater.rs:23-24 (GITHUB_LATEST_RELEASE_URL /releases/latest), 392-430 (fetch), 447-464 (available se calcula por versión aunque no haya asset; Android auto-install exige APK), 338-346 (sufijos .apk/.exe/.msi/.dmg). src-tauri/tauri.conf.json:95-101 (endpoint latest.json y clave minisign). .github/workflows/desktop-release.yml:82-99 (tauri-action publica latest.json y assets). .github/workflows/android-apk.yml:43-46 (SDK 34, build-tools 34.0.0, NDK 26.3). docs/plan-core-desktop-devices.md:20-22 (solo se pausan releases Android), 127-130 (Fase 1: 'las releases se pausan'), 139-141 (Fase 2 desktop sin fecha de publicación), 214-216 (riesgo de hueco de releases). .claude/skills/release/SKILL.md:13-16 (el tag dispara ambos workflows).

Pregunta abierta: ¿Cuándo sale la primera release Qt y cómo se evita ofrecer a los clientes Tauri/Android un artefacto que no pueden instalar?

Cómo cerrarlo: Definir canales y fechas: releases Qt como prerelease o feed/repo aparte hasta que el updater Qt esté listo; release Tauri puente con aviso; retirar los assets Tauri; documentar la migración manual; decidir si habrá pipeline Android de emergencia o se acepta por escrito que no habrá parches.

### Licencia LGPLv3 (desktop y Android)

El plan vigente no menciona LGPLv3 ni obligaciones de distribución; la única nota heredada es Windows-céntrica ('avisos y posibilidad de sustituir DLLs'). En Android las librerías Qt van dentro de un APK firmado y la sustitución/relink no es directa, por lo que LGPLv3 puede empujar a licencia comercial. Además hay módulos GPLv3-only que no pueden entrar en una app LGPL: Qt Virtual Keyboard, HTTP Server, Graphs, Quick 3D, Quick Timeline, Canvas Painter, entre otros.

Evidencia: docs/plan-rust-nativo.md:348 ('LGPLv3: enlace dinámico, avisos, posibilidad de sustituir DLLs; ... Alternativa comercial') y 429 (fila de riesgo 'Qt: C++/QML, LGPL, LTS 2027'). docs/plan-core-desktop-devices.md:198-222 (sin mención de LGPL/GPL/licencias). docs/estandares-skills-por-capa.md:137-145 (empaquetado y firma sin avisos LGPL). Verificado: https://doc.qt.io/qt-6/licensing.html (LGPLv3/GPLv3; lista GPLv3-only con Canvas Painter, Graphs, HTTP Server, Quick 3D, Quick Timeline, Virtual Keyboard, etc.).

Pregunta abierta: ¿Cómo se cumple LGPLv3 en el APK de devices y qué allowlist de módulos Qt se permite?

Cómo cerrarlo: ADR de cumplimiento: allowlist de módulos LGPL, textos de licencia en instalador y About, oferta de fuente, mecanismo de relink (DLLs reemplazables en Windows; objetos/instrucciones o licencia comercial en Android) y un check de CI que falle si aparece un módulo GPLv3-only.

### Licencia y ciclo de vida de Qt

Qt 6.12 es LTS, pero el mantenimiento open source termina el 2027-04-01; los 5 años hasta 2031-09-30 son solo comerciales. Con 20–28 semanas desde 2026-12-13 el shell Qt llega después de esa fecha, y Qt 6.13 no soporta Windows 10. El plan vigente no toma la decisión: las fechas y el calendario solo están en plan-rust-nativo.

Evidencia: docs/plan-rust-nativo.md:348-352 (LGPL en 348; 'el soporte OSS termina el 2027-04-01 (comercial hasta 2031-09-30)' en 350; '20–28 realistas' en 352). docs/plan-core-desktop-devices.md:198-222 (§7 Riesgos; grep de 'lts', '2027', '2031' y 'LGPL' sin coincidencias en todo el archivo). Verificado: https://endoflife.date/qt (OSS 01-04-2027, comercial 30-09-2031), https://www.qt.io/blog/qt-6.12-released (publicado 30-09-2026, LTS de 5 años) y https://doc.qt.io/qt-6.12/supported-platforms.html ('Qt 6.12 will be the last version to support Windows 10').

Pregunta abierta: ¿Se compra licencia comercial Qt, se asume 6.12 sin parches OSS desde abril de 2027, o se salta a 6.13+ perdiendo Windows 10?

Cómo cerrarlo: Añadir al plan vigente una decisión fechada: versión objetivo, política de seguridad/parches tras 2027-04-01, presupuesto de licencia comercial o fecha de salto a 6.13; incluirla como gate de la Fase 2.

### Migración de datos desktop Tauri→Qt

El plan no define cómo el shell Qt conserva los datos de Tauri. Hoy desktop usa %APPDATA%\Ciacco (Ciacco.db, v2-settings.json, Cache, agent.json, compute-peers.json), playlists en <Music>\Ciacco\Playlists y el pairing en la DB. Si el shell deriva rutas con QStandardPaths o cambia de identidad, abre una base vacía. Además el instalador Qt debe retirar/cerrar el Tauri 4.6.2 para evitar dos apps escribiendo la misma DB y dos mecanismos de instancia única independientes.

Evidencia: src-tauri/src/db/mod.rs:68-85 (default_app_data_dir: Windows %APPDATA%\Ciacco; DB_FILE Ciacco.db), 176-192 (v2-settings.json y Cache), 232-236 (migración Dafhi). src-tauri/src/db/settings.rs:11 (v2-settings.json). src-tauri/src/db/playlists.rs:23-37 (<Music>/Ciacco/Playlists; Android app-private). src-tauri/src/lib.rs:2097-2116 (resolve_app_data_dir) y 2182 (single-instance Tauri). src-tauri/src/agent_api.rs:42-50,97 (agent.json) y 430-433 (compute-peers.json). src-tauri/src/sync/pairing_store.rs (pairing en DB, cargado desde sync/client.rs:137). En docs/plan-core-desktop-devices.md no hay sección de migración de datos: 'migr' solo aparece en la línea 195, referida a la extracción del core.

Pregunta abierta: ¿Quién resuelve las rutas (el core o el shell Qt) y cuál es el contrato exacto para conservar DB, ajustes, caché, playlists y agent.json?

Cómo cerrarlo: Fijar en el plan una tabla de rutas y dueño (core vs shell), pasar siempre el path legacy y no el default de QStandardPaths; test de migración con un perfil 4.6.2 real; instalador que desinstale/cierre Tauri y single-instance que impida la convivencia.

### Migración de estado local

Hay estado de usuario que solo vive en localStorage del WebView y el plan no define migración al core: theme preset, backdrop, estilo de carátula, tuning y perfiles de sinestesia, mapa de imágenes de artista, sesión/posición de reproducción, bounds del flotante y ambientVolume. Tema, acento, volumen y el resto de AppSettings sí están en SQLite y sobreviven. `ambientVolume` existe en TS pero no en `AppSettings` de Rust, así que el backend lo descarta al guardar.

Evidencia: src/lib/stores/app.svelte.ts:125-161 (claves), 828-870 (merge DEFAULT+backend+localStorage; gana localStorage salvo volume/sync), 4120-4153 (updateSettings escribe backend), 2644-2671 (ambient volumen solo localStorage); src/lib/types.ts:494 (`ambientVolume`); src-tauri/src/models.rs:532-609 (AppSettings sin ambient_volume); src/lib/floating/floating-bounds.ts:4; docs/plan-core-desktop-devices.md:128-130 (al cerrar Fase 1 se borra src/ y la UI Tauri).

Pregunta abierta: ¿Se migra el localStorage de 4.6.2 al core antes de retirar la UI Tauri, o se declara por escrito qué claves se abandonan (posición de reproducción, perfiles de sinestesia, bounds) y se pide reconfigurarlas?

Cómo cerrarlo: Comando único de importación en el primer arranque (lee el perfil WebView2/WebKit una vez y escribe settings+SQLite) con test de migración desde un perfil 4.6.2 real, o lista explícita de claves abandonadas; añadir `ambientVolume` a `AppSettings` o eliminar la opción.

### Player: cola y sesión en el core

La decisión de que el Player viva en el core está cerrada, pero hoy no existe en Rust: cola, índice, shuffle/repeat, sleep timer y sesión viven en el store Svelte; el motor es de un solo track y en EOF se detiene con awaiting_frontend esperando que JS avance la cola. Next nativo solo promociona el preload y Previous es no-op; las teclas multimedia de escritorio y todos los consumidores (API agéntica, LAN, flotante, wallpaper) enrutan transporte al WebView principal. Mover el Player implica portar planNext/planPrev/preloadIndex/queueWindow/removeQueueIndex, cambiar el protocolo de EOF del motor y definir persistencia y eventos.

Evidencia: src/lib/stores/app.svelte.ts:284-287,635-639,1067-1086,1108-1156,1160-1205; src/lib/playback-machine.ts:12-84; src/lib/queue-math.ts:71-86; src-tauri/src/audio/mod.rs:157,1994-2002,2211-2233; src-tauri/src/audio/media_controls.rs:133-143; src-tauri/src/agent_api.rs:698-706; src-tauri/src/lib.rs:1246-1262; src-tauri/src/aux_windows.rs:56-66; src-tauri/src/wallpaper_bridge.rs:172-176; docs/reglas-uso-agentico.md:69-70

Pregunta abierta: ¿La UI Tauri de la Fase 1 conserva su cola Svelte mientras el core estrena Player (doble comportamiento temporal), o se rebobina a la cola del core en la misma fase? ¿La sesión pasa del localStorage a app data del core con import único?

Cómo cerrarlo: Escribir el traspaso: portar planNext/planPrev/preloadIndex/queueWindow/removeQueueIndex a Rust con tests; que el motor avance solo al llegar a EOF y emita eventos; persistir la sesión en app data e importar el localStorage una vez; fijar el adaptador que la UI Tauri usa en Fase 1 y quién posee la cola.

### Tests del stack nuevo (C++/QML/FFI/golden)

No hay tests C++/QML del proyecto: ni Qt Quick Test/qmltestrunner, ni golden/visual diff, ni smoke FFI core↔shell. El bench nativo y el mock solo miden, no afirman. El plan vigente no tiene sección de tests para los shells y docs/estandares solo pide tests del contrato agéntico y de contraste de tokens. Una reescritura de ~38k líneas Svelte quedaría sin red de seguridad.

Evidencia: Búsqueda en C:/Users/akimi/Desktop/Ciacco-dev excluyendo .venv/build: 'qmltestrunner|QtQuickTest|TestCase' sin coincidencias; en bench no hay add_test, QTEST_MAIN ni Qt6::QuickTest. bench/native/README.md:265-270 ('Es un mock... el coste de alimentarlo con audio real está sin medir'; solo mide). docs/plan-core-desktop-devices.md:127 (el único gate de tests es cargo test del core en Fase 1; sin sección de tests de shell). docs/estandares-skills-por-capa.md:94-96,152-155 (test de contraste de tokens y contrato agéntico; nada de QML/C++). Tests existentes: src-tauri/src/db/tests.rs, src-tauri/src/sync/tests.rs, src-tauri/src/agent_api.rs:1029, cli/src/api.rs:305, package.json:13. docs/plan-rust-nativo.md:92 (~38.438 líneas Svelte).

Pregunta abierta: ¿Con qué pirámide se valida la reescritura: Qt Quick Test por componente, tests C++ del shell, smoke FFI y golden screenshots?

Cómo cerrarlo: Definir en Fase 1/2 tests de contrato cxx, Qt Quick Test para QML, tests C++ de updater/instalador/single-instance, smoke E2E que abra la app y reproduzca, y golden visual con umbral; incluirlos en CI.

### Updater Tauri→Qt

El mecanismo de actualización cambia por completo (tauri-plugin-updater con firma y latest.json → updater Qt propio) y no hay puente definido entre la última versión Tauri (4.6.2) y la primera Qt. Si el updater Qt publica en ese mismo endpoint/formato, la 4.6.2 puede intentar instalar un artefacto que no sabe aplicar; si no publica, la base instalada no recibe la versión Qt por OTA.

Evidencia: src-tauri/tauri.conf.json:96-101 (pubkey y endpoint latest.json); src-tauri/src/integrations/updater.rs:494-527 y 530-579 (`app.updater()`, `download_and_install` en 565-576); .github/workflows/desktop-release.yml:95 (`.sig`, `latest.json` para el updater in-app); docs/plan-core-desktop-devices.md:133-137, 151-156 y 211-214; docs/plan-rust-nativo.md:318.

Pregunta abierta: ¿La 4.6.2 actualizará sola a la versión Qt, o el primer release Qt exige reinstalación manual y hay que avisar en la app y en la web?

Cómo cerrarlo: Definir el bootstrap: última release Tauri que descargue/ejecute el instalador Qt firmado, release Qt que mantenga temporalmente el contrato latest.json que la 4.6.2 acepta, o reinstalación manual documentada; probarlo desde una 4.6.2 real en Windows y macOS.

## Riesgo medio (25)

### API core/shell

No hay mapa de la superficie 4.6.2 a la nueva API. Hoy hay 81 comandos Tauri y 8 eventos, pero el plan solo esboza "API Rust tipada y eventos" sin decir qué comando se convierte en método de core, qué queda en shell y qué se elimina. El riesgo es reimplementar 1:1 por inercia y arrastrar acoplamiento oculto.

Evidencia: src-tauri/src/lib.rs:2462-2542 (81 entradas en generate_handler!, contadas una a una); eventos: lib.rs:65,78,86,98,1253,1495, src-tauri/src/integrations/updater.rs:26, src-tauri/src/sync/mod.rs:22 (open-audio-files, media-control-action, playback-state-changed, floating-player-closed, settings-changed, sync-control, update-download-progress, sync-progress); docs/plan-rust-nativo.md:398 ("50 comandos Tauri reemplazados"); docs/plan-core-desktop-devices.md:158-169 (API/eventos sin inventario).

Pregunta abierta: ¿Cuál es la lista objetivo de métodos/eventos y quién aprueba las diferencias con la 4.6.2?

Cómo cerrarlo: Tabla `comando 4.6.2 → método core / shell / eliminado` con dueño y motivo; el shell Qt solo consume el API tipado, sin comandos ad hoc.

### Accesibilidad y tema del sistema

La paridad visual no cubre accesibilidad, tema del sistema, movimiento reducido ni IME/DPI. Svelte usa ~350 ocurrencias de aria-label/role, respeta `prefers-reduced-motion` y `prefers-color-scheme`; el mock QML no tiene ninguna propiedad `Accessible`, solo ofrece Oscuro/Claro y no tiene modo reduce-motion. El plan actual no menciona a11y; el viejo lo dejaba para las fases 8-9.

Evidencia: src/app.css:784 (`prefers-reduced-motion`); src/lib/components/BloomCanvas.svelte:33 (MediaQuery reduce-motion); src/lib/stores/app.svelte.ts:673-676 (tema del sistema); bench/mock/qml/SettingsView.qml:69-103 (solo Oscuro/Claro); bench/native/README.md:274-276 ("No hay modo reducir movimiento"); 350 ocurrencias de `aria-label=`/`role=` en 35 archivos Svelte (grep); 0 coincidencias de `Accessible` en bench/mock; docs/plan-core-desktop-devices.md sin menciones de a11y/accesibilidad; docs/plan-rust-nativo.md:405-406 (fases 8 y 9).

Pregunta abierta: ¿La paridad 1:1 incluye accesibilidad, tema del sistema y movimiento reducido, o son extras posteriores?

Cómo cerrarlo: Añadir gates medibles: `Accessible.name/role` en todo control accionable, `Theme.system` vía `QStyleHints`, y respeto de reduce-motion con un modo probado en el bench.

### Actualizador in-app y canal de distribución (APK/AAB/Play Console)

Hoy Android se autoactualiza descargando el APK de GitHub y lanzando el instalador del sistema (FileProvider + REQUEST_INSTALL_PACKAGES + fuentes desconocidas). El plan-core solo pone updater en desktop; plan-rust-nativo lo incluye en Android fase 5 y deja el canal como decisión pendiente, pero no analiza Play App Signing/AAB ni la migración entre canales con firmas distintas.

Evidencia: src-tauri/src/integrations/updater.rs:600-787 (JNI a com.dbqp01.dafhi.MainActivity en :741); scripts/patch-android-project.mjs:964-1002 y 186-208; .github/workflows/android-apk.yml:108-109,165-170; plan-core:38,:43 (devices sin updater),:204-205 (Play); plan-rust-nativo:241,244,258,472; APK 4.6.2 firmado CN=Dafhi y release sin AAB.

Pregunta abierta: ¿Canal único GitHub APK, Play (AAB) o ambos? Si es Play, ¿se usa la keystore actual como upload/app signing? ¿Cómo se migra entre canales sin desinstalar?

Cómo cerrarlo: Cerrar la decisión de canal; si Play, añadir bundleRelease, Play Console/data safety/signing y probar upgrade desde 4.6.2; si GitHub, portar updater y fuentes desconocidas; documentar que canales con firmas distintas no se actualizan entre sí.

### Arranque del core y headless

Construir el core hoy tiene efectos: AudioEngine::new lanza worker y watchdog y abre el dispositivo de audio de inmediato; Integrations lanza el barrido de retratos; el setup lanza backfill de hashes; el análisis usa spawn_blocking. Un CLI headless que enlace el core heredaría reproducción/stream y escrituras sin querer. El CLI actual no depende del core (solo HTTP), así que el modo headless del plan no tiene arranque diseñado.

Evidencia: src-tauri/src/audio/mod.rs:493-528,2424-2434; src-tauri/src/integrations/mod.rs:94-111; src-tauri/src/lib.rs:332-345,2347-2353; cli/Cargo.toml:1-13; docs/plan-core-desktop-devices.md:162-166,188-190,253-254

Pregunta abierta: ¿El CLI headless debe poder reproducir audio o solo gestionar biblioteca/cola? Si reproduce, ¿comparte dispositivo con la app o se limita a una instancia? ¿Qué parte del arranque es perezosa?

Cómo cerrarlo: Diseñar ciacco-core::boot(config) con motor perezoso, features (audio, sync, studio-align) y runtime propio; el CLI decide qué abre; tests sin dispositivo; documentar headless en Fase 1.

### Autorización de rutas

La comprobación de que una ruta está dentro de una carpeta de biblioteca vive en los wrappers Tauri (play_track, set_restored_track, preload_next_track), no en el motor ni en el Player; la excepción son las rutas exactas abiertas por el SO en AppState.opened_paths. Al pasar a un shell Qt, cualquier punto de entrada nuevo (Player del core, CLI headless, otra integración) puede reproducir una ruta arbitraria si no repite la comprobación; el agente ya se protege exigiendo que la ruta esté en la DB y el control LAN resuelve el path desde el manifest.

Evidencia: src-tauri/src/lib.rs:583-616,626-636,678-683; src-tauri/src/agent_api.rs:648-660; src-tauri/src/sync/server.rs:49-62,676-700; src-tauri/src/db/schema.rs:361,439,457

Pregunta abierta: ¿El core valida rutas contra las carpetas de biblioteca en su API pública de reproducción (defensa en profundidad), o confía en cada shell? ¿El Player acepta track IDs en lugar de rutas y quién registra la excepción de archivos abiertos por el SO?

Cómo cerrarlo: Mover ensure_library_path al core y aplicarlo en play/preload/restore y en el control LAN, preservando la excepción de opened_paths; preferir track_id en la API pública; tests con rutas fuera de biblioteca y traversal.

### CLI npm y API agéntica durante la migración

El CLI npm 0.1.0 se publica aparte; depende de agent.json y de la API v1, y lanza la app con --tray/CIACCO_APP_EXE. El plan no define cómo encontrará/lanzará el binario Qt ni la matriz de compatibilidad API/CLI/app; el modo headless aún no existe. Un cambio de ejecutable, de path de agent.json o de contrato rompe el CLI sin fallo de compilación.

Evidencia: cli/README.md:14-28 (agent.json en <config>/Ciacco; lanzamiento con --tray y CIACCO_APP_EXE; reconexión) y 103-132 (skill/plugin; línea 120: 'Requiere que la app corra; no hay modo headless'). cli/npm/package.json:2-3,22-27 (0.1.0; os win32, cpu x64). docs/plan-core-desktop-devices.md:163-167 (CLI HTTP + headless sobre el core, locks compartidos) y 219-220 (locks de DB/audio). docs/reglas-uso-agentico.md:122-128 (apiVersion 1 y appVersion; revisar cli/README.md si cambia).

Pregunta abierta: ¿Qué versión de CLI soporta qué versión de app y cómo se lanza el desktop Qt?

Cómo cerrarlo: Definir contrato y ruta del ejecutable Qt, matriz versión API/CLI/app, y un test de contrato CLI↔API en CI; documentar el modo headless y su convivencia de locks con la app.

### Cobertura del mock

El mock/bench no prueba buena parte de lo que el shell tendrá que hacer: géneros/carpetas/listas deshabilitados, EQ/timer/rescan solo toast, estadísticas fijas, sin audio real ni persistencia, karaoke por línea (no por palabra), sin sync/onboarding/LyricsStudio/AutoEQ, 4 atajos frente a ~12, flotante en posición fija y footer sin drag ni menús contextuales.

Evidencia: bench/mock/README.md:64-71,83-97,208-217; bench/mock/qml/Mock.qml:312-342 (Space/Esc/Ctrl+Right/Ctrl+Left y flotante fijo x:1100 y:90); bench/mock/qml/Sidebar.qml:119-122 (Ctrl+K); src/App.svelte:158-270; src/lib/components/ShortcutsModal.svelte:45-68; bench/native/README.md:265-280; bench/mock/qml/SettingsView.qml:243-322 y Store.qml:42 (selector de motor Lite/Turbo/Studio).

Pregunta abierta: ¿Qué huecos del mock son bloqueantes antes de empezar el shell y cuáles pueden llegar con el backend real?

Cómo cerrarlo: Tabla `hueco del mock → fase → test`; ampliar el mock solo donde el comportamiento visual condicione la arquitectura (karaoke por palabra, flotante movible, menús contextuales).

### Compatibilidad del sync/API con Android pausado

El Android pausado en 4.6.2 y el desktop Qt nuevo compartirán sync LAN v4 y esquema de DB. Si el core extraído cambia el protocolo o el esquema, el móvil no tiene canal de actualización para seguirlo y el sync PC↔móvil se rompe. El plan no congela protocolo ni esquema, ni prevé un backport. La API loopback v1 afecta sobre todo al CLI, no al móvil.

Evidencia: docs/plan-core-desktop-devices.md:20-22 (releases Android pausadas hasta devices), 123-130 (Fase 1 mueve módulos sin cambiar comportamiento; después se retira Tauri), 163-167 (contrato API agéntica y CLI), 219-220 (locks de CLI headless); sin mención de congelar sync ni esquema. docs/plan-v47.md:42-43 (sync v4 y servidor HTTP/1.1 v4). src-tauri/src/db/schema.rs:10-18 (LEGACY_SCHEMA_VERSION 14, CURRENT_SCHEMA_VERSION 17, POST_LEGACY_MIGRATIONS). src-tauri/src/db/mod.rs:85-90 (DB_FILE y migración de layout). src-tauri/src/sync/ (implementación actual).

Pregunta abierta: ¿Se congelan protocolo v4 y esquema de DB hasta devices, o se planea un 4.6.3 Tauri de compatibilidad?

Cómo cerrarlo: Declarar congelados protocolo y migraciones hasta la Fase 3; añadir un test de compatibilidad APK 4.6.2 ↔ desktop Qt nuevo; si hay cambio, publicar un 4.6.3 Tauri de compatibilidad.

### Contrato del Player

El plan manda Player/cola/sesión al core, pero no define su contrato; hoy la orquestación de transporte vive en el frontend: las teclas multimedia solo emiten eventos a Svelte, el control remoto LAN y el flotante pasan por eventos, y los play/skip de estadísticas los registra la UI. Sin contrato explícito se puede portar el mismo acoplamiento o duplicar la lógica.

Evidencia: src-tauri/src/audio/media_controls.rs:133-150 (emite `ui-*`, next/previous); src-tauri/src/lib.rs:72-100 (`emit_media_control_action`, `floating-player-closed`), 1246-1262 (`sync-control` al frontend); src/lib/stores/app.svelte.ts:934-1001 (listeners), 1274, 2331, 2523 (record skip), 2482-2491 (record play); docs/plan-core-desktop-devices.md:67-68 (cola/sesión en core).

Pregunta abierta: ¿Qué queda exactamente en el Player del core y qué puede hacer el shell sin pasar por él (media keys, remoto LAN, flotante, bandeja, Discord)?

Cómo cerrarlo: Definir la máquina de estados y eventos del Player del core con un test de integración único: media key, remoto LAN, flotante y bandeja mutan la misma sesión y emiten el mismo estado.

### Cumplimiento de release: targetSdk, minSdk y 16 KB

El APK 4.6.2 sale con targetSdk 37 y minSdk 24, pero libdafhi_lib.so y libc++_shared.so tienen LOAD align 0x1000 (no 16 KB); el CI usa NDK 26.3 y no comprueba alineación. El prototipo QML usa NDK r30 y libs a 0x4000, pero targetSdk 35/minSdk 28; el estándar fija target 35 (frente al 36+ de Play) y min 28, mientras la app actual soporta 24.

Evidencia: APK 4.6.2: aapt (targetSdk 37, sdkVersion 24) y llvm-readelf (LOAD 0x1000 en libdafhi_lib.so y libc++_shared.so); zipalign -c -P 16 pasa solo el zip. .github/workflows/android-apk.yml:43-50 y 123-156; bench/mobile/CMakeLists.txt:59-61; bench/mobile/README.md:50; docs/estandares-skills-por-capa.md:119,126,201-204; plan-core:204-205; plan-rust-nativo:230-234,253,270,448.

Pregunta abierta: ¿Se acepta minSdk 28 (Qt 6.12 documenta API 28-37) y se pierde Android 7/8, o hay que verificar Qt en API 24-27? ¿NDK r30 o r28+ y quién añade el check de 16 KB al CI?

Cómo cerrarlo: Fijar targetSdk 36/37, minSdk 28 (o justificar 24), NDK r30 en estándar/CMake, añadir llvm-readelf (0x4000) + zipalign -c -P 16 al CI de devices y probar en API 24/28 y dispositivo 16 KB.

### Empaquetado y firma Windows

Los instaladores públicos no llevan firma Authenticode: tauri.conf no tiene bloque de firma Windows y el workflow solo inyecta la clave minisign del updater. SmartScreen marcará cada descarga. El plan solo dice 'updater propio con minisign/Authenticode' y deja NSIS/MSIX/Inno para Fase 2; no hay decisión de certificado ni custodia/rotación de la clave minisign.

Evidencia: src-tauri/tauri.conf.json:39-42 (bundle sin bloque windows/signing; targets all) y 95-101 (plugins.updater con pubkey minisign y endpoint latest.json). .github/workflows/desktop-release.yml:76-80 (solo TAURI_SIGNING_PRIVATE_KEY/PASSWORD). docs/plan-rust-nativo.md:318 ('updater propio con minisign/Authenticode'), 348-351 (LGPL, updater, LTS, RAM), 404 (fase 7: updater firmado, MSI/WiX). docs/estandares-skills-por-capa.md:142-143 (instalador a decidir en Fase 2; firma 'cuando haya release pública'). .claude/skills/release/SKILL.md:6-20 (solo documenta firma Android; ningún paso de Authenticode).

Pregunta abierta: ¿Qué certificado (OV/EV/Trusted Signing) e instalador se usan, quién custodia las claves y cómo se rotan sin romper updates?

Cómo cerrarlo: Elegir certificado e instalador ahora; firmar exe e instalador con timestamp en CI; documentar custodia, backup y rotación; definir el manifiesto firmado del updater Qt y si reutiliza o no la clave minisign.

### Entradas del SO

El comportamiento de entrada desde el sistema no está especificado y el shell Qt tendrá que reimplementarlo: arranque oculto con `--tray` (lo usa el CLI agéntico), reenvío de argumentos de segunda instancia, allowlist de archivos abiertos por el SO, close-to-tray, cola de archivos pendientes y diálogos/opener/reveal-in-folder con explorer/open/xdg-open.

Evidencia: cli/src/api.rs:386-399 (`spawn_app` con `--tray`); src-tauri/src/lib.rs:29-68 (PendingOpenFiles, queue_open_files), 585-610 (allowlist `opened_paths`/ensure_library_path), 1648-1708 (reveal_in_folder; explorer 1671, open -R 1684, xdg-open 1699), 1756-1769 (window_close oculta), 2182-2189 (single-instance reenvía argv), 2199-2209 (CloseRequested a bandeja); src/lib/api.ts:3-4 y lib.rs:2192-2193 (diálogos/opener vía plugins); src-tauri/tauri.conf.json:43-86 (asociaciones flac/mp3/ogg/wav/m4a/aac).

Pregunta abierta: ¿El CLI seguirá lanzando la app oculta con `--tray` y se conservará la allowlist de archivos abiertos, o cambia el contrato?

Cómo cerrarlo: Lista de requisitos de entrada del SO por plataforma con un test cada uno (doble clic en .flac, segunda instancia, auto-launch del CLI, reveal en Finder/Explorer/xdg-open).

### Evidencia del prototipo QML y presupuesto de memoria/arranque/batería

El 60 fps / 86 MB / 14,8 % que justifica QML es solo render de UI con datos mock en emulador x86_64: no incluye motor de audio, servicios, cámara, red ni almacenamiento. La métrica es PSS, mientras el gate de la investigación era PMF; no existe baseline Android de la app Tauri ni cifra de arranque. El plan-core advierte del emulador y exige batería/arranque en físico, pero no fija PMF ni un presupuesto de arranque para devices.

Evidencia: bench/mobile/README.md:70-85,90-97; bench/mobile/CMakeLists.txt:8; bench/mobile/main.cpp; plan-core:24-29,83-93,148-149,220-221; plan-rust-nativo:43,102,252,265,439,442; docs/audits/2026-12-04.md:1003; README.md:173.

Pregunta abierta: ¿Se acepta que el prototipo solo valida render y se añade un spike de plataforma con audio/FGS antes de Fase 3, con gate PMF y TTID/TTFD en arm64 físico?

Cómo cerrarlo: Medir PMF (RssAnon+swap) y TTID/TTFD en un dispositivo arm64 con el core y el FGS reales; comparar contra 4.6.2; fijar por escrito presupuestos de memoria, CPU, batería y arranque antes de comprometer devices.

### Gates de Fase 0.5

La Fase 0.5 solo valida lo visual (wallpaper, blur/bloom con QRhi, flotante transparente, karaoke por palabra con audio real) y arranque en macOS/Linux. Las integraciones de shell con más riesgo por plataforma (tray, close-to-tray, single-instance, asociaciones, updater, SMTC/MPRIS, Discord, API agéntica) no tienen gate hasta Fase 2, y el benchmark es solo Windows. Los gates 1, 7 y 8 del spike viejo no se trasladaron.

Evidencia: docs/plan-core-desktop-devices.md:109-118 (Fase 0.5 visual), 132-141 (Fase 2), 211-214 (riesgos por OS); docs/plan-rust-nativo.md:380-388 (gate 1 core+shell/tray/close-to-tray, gate 7 IME/a11y/DPI, gate 8 single-instance/asociación/updater firmado/SMTC).

Pregunta abierta: ¿Se añade a la Fase 0.5 un smoke gate mínimo de shell en macOS/Linux, o se acepta descubrir los problemas de plataforma en Fase 2?

Cómo cerrarlo: Añadir 3 smoke gates a Fase 0.5: tray+single-instance+close-to-tray, controles multimedia por OS y updater firmado desde staging en un OS no Windows.

### Herramientas oficiales de Qt y sus términos

docs/estandares lista qt-development-skills y QML Live Preview MCP como herramientas disponibles con un 'puede exigir' aceptar Qt AI Services. Las skills son BSD-3, pero el README de The Qt Company dice que usar skills o MCP implica aceptar los Qt AI Services T&C, y esos términos presuponen un acuerdo firmado y una licencia activa. El binario QML Live Preview se instala desde el Qt Online Installer (Agentic Development Tools), no se encontró concesión LGPL/GPL y exige QML debugging, con aviso de no enviarlo en release.

Evidencia: docs/estandares-skills-por-capa.md:165-173 (qt-development-skills BSD-3; QML Live Preview MCP; 'puede exigir aceptar Qt AI Services Terms'). Verificado: https://github.com/TheQtCompanyRnD/agent-skills (BSD-3-Clause; 'By using the skills or MCP tools, you accept these terms & conditions'); https://www.qt.io/terms-conditions/ai-services-2026-11 (§3.1 exige 'an Agreement and a valid active license for the applicable Service'; §2.2 define Agreement como documento firmado); https://raw.githubusercontent.com/TheQtCompanyRnD/agent-skills/main/mcp/qml-live-preview-mcp/README.md (Qt 6.12+, QT_QML_DEBUG, 'Don't ship a build with QML debugging enabled'; se instala en Agentic Development Tools).

Pregunta abierta: ¿Se usan solo las skills BSD-3 o también los MCP, y con qué base contractual si el proyecto va por LGPL?

Cómo cerrarlo: Separar en el inventario las skills BSD-3 de los MCP sujetos a Qt AI Services; no hacer QML Live Preview requisito del flujo; confirmar por escrito el uso open source; registrar que el preview exige QML debugging y no debe ir en builds de release.

### Integrations: updater y Discord

La lista del plan mueve integrations/ entero, pero la tabla de la misma sección deja updater y Discord en el shell. El módulo contiene ambos: pub mod updater y pub mod discord, y el campo discord dentro de Integrations. Moverlo entero mete tauri-plugin-updater y Tauri en el core y contradice la regla de que el core no dependa de Tauri; el updater Android además usa ndk_context y MainActivity, que no existirán en un shell Qt.

Evidencia: docs/plan-core-desktop-devices.md:50-53,57-64,187-190; src-tauri/src/integrations/mod.rs:4,14,18,87-111; src-tauri/src/integrations/updater.rs:17,77-92,493-527,530-598,707-724; src-tauri/src/integrations/discord.rs:1-15

Pregunta abierta: ¿Discord se queda en el shell consumiendo el estado del Player, o va al core tras una feature? ¿El updater se reescribe fuera de tauri-plugin-updater y en qué crate/lenguaje?

Cómo cerrarlo: Partir integrations/ en core (lyrics, accent, artist_info, autoeq, local_align; Discord opcional o consumidor) y shell (updater y, si se decide, Discord); actualizar la lista del plan y quitar tauri-plugin-updater/discord-rich-presence del core.

### Paridad 1:1

El alcance promete paridad de producto con 4.6.2 revisada función por función, pero no existe checklist verificable y la lista de Fase 2 es mucho más corta que la app real. Quedan fuera de cualquier lista: temporizador de sueño (presets y por pista), modo ambiente, mini player, LyricsStudio, gestor de motores Lite/Turbo/Studio/Smart, AutoEQ, badge de análisis, panel de artista, Highlights/estadísticas, onboarding, UI de sync LAN y CLI agéntico.

Evidencia: docs/plan-core-desktop-devices.md:31-33 (paridad revisada función por función), 132-137 (lista de Fase 2) y 240-241 (Alcance: abierto); src/lib/components/SleepTimerPanel.svelte:11-40; src/lib/components/PlaybackBar.svelte:387, 428-442; src/lib/components/MiniPlayer.svelte; src/lib/components/LyricsMenu.svelte:14,226; src/lib/views/SyncView.svelte:7-42; src/lib/components/EqualizerModal.svelte:380-425; src/lib/views/SettingsView.svelte:1287-1383,1467-1843; también existen TrackAnalysisBadge.svelte, ArtistInfoPanel.svelte, HighlightsView.svelte, OnboardingView.svelte y cli/.

Pregunta abierta: ¿Quién valida el checklist de paridad y en qué hito: cierre de Fase 0 (grilling) o gate de salida de Fase 2?

Cómo cerrarlo: Checklist por pantalla derivado de la UI real de 4.6.2 con criterio de aceptación comprobable, marcado como gate de salida de Fase 2; lo que no entre se declara fuera de alcance.

### Propiedad de integraciones

El plan se contradice sobre quién posee updater, Discord y controles multimedia: la tabla y la estructura dan updater/Discord al shell, pero la extracción mueve `integrations/` y `audio/` enteros al core, y plan-rust afirma que Discord/wallpaper siguen en Rust. Sin asignación única se duplica o desaparece la integración.

Evidencia: docs/plan-core-desktop-devices.md:34-47 (estructura: core con integrations; desktop con updater/Discord), 51-54 ("mueve módulos enteros: audio/, db/, integrations/..."), 60-65 (tabla: shell = wallpaper, updater, Discord; core = audio/decoder/EQ); docs/plan-rust-nativo.md:318 y 362 ("Discord y wallpaper bridge siguen en Rust"); src-tauri/src/integrations/updater.rs, discord.rs y src-tauri/src/audio/media_controls.rs.

Pregunta abierta: ¿Updater, Discord y media controls viven en `ciacco-core` o en el shell Qt, y cómo se comunican con el Player?

Cómo cerrarlo: Asignar cada integración a un único crate en la tabla y reflejarlo en la estructura; una sola implementación por integración.

### Reproducibilidad del bench

El plan se apoya en bench/ (mock, native, mobile) como base de UI y gates, pero bench está sin trackear y pesa 1,3 GB (.venv 715 MB, mobile 356 MB, qt_archives 157 MB). Los QML Store/Theme/Data y el harness nativo solo existen en esta máquina; CI no puede reproducir los números y una limpieza los pierde.

Evidencia: `git status --porcelain` en C:/Users/akimi/Desktop/Ciacco-dev muestra '?? bench/' y ningún archivo de bench trackeado. .gitignore no tiene ninguna entrada de bench (ni para incluirlo ni para excluir sus artefactos). `du -sh`: bench 1.3G, bench/.venv 715M, bench/mobile 356M, bench/qt_archives 157M, bench/native 17M, bench/mock 16M. docs/plan-core-desktop-devices.md:42-43 (bench/ en la estructura objetivo) y 91-95 (mediciones móviles y 'Detalles y comandos en bench/mobile/README.md'). bench/native/README.md:11 (requiere Qt 6.12.1 MinGW y qt_archives).

Pregunta abierta: ¿Qué parte de bench/ se versiona como fuente y cómo se reinstala Qt 6.12.1 en otra máquina o en CI?

Cómo cerrarlo: Commitear QML/C++/CMake/portadas/scripts, ignorar .venv/build/qt_archives, documentar aqtinstall y pinear 6.12.1; añadir un smoke build del bench nativo en CI (sin gate de fps en runners hosted).

### Runbook de release

El runbook no coincide con el repo: manda push al remoto v2, que no existe en este checkout (solo origin); cita ANDROID_DEBUG_KEYSTORE_BASE64 mientras el workflow exige ANDROID_RELEASE_KEYSTORE_BASE64/PASSWORD; el check de versiones es manual, cubre solo 3 archivos y no compara el tag. Tras el monorepo/Qt no hay runbook actualizado.

Evidencia: .claude/skills/release/SKILL.md:10-20 (línea 14: 'git push v2 master'; línea 20: ANDROID_DEBUG_KEYSTORE_BASE64, alias androiddebugkey/password android). CLAUDE.md:27 ('El remoto de publicación es v2'). Salida real de `git remote -v` en C:/Users/akimi/Desktop/Ciacco-dev: solo 'origin https://github.com/dbqp01/ciacco'. .github/workflows/android-apk.yml:81-94 (ANDROID_RELEASE_KEYSTORE_BASE64/PASSWORD, alias dafhi, keystore dafhi-release.keystore). .claude/skills/release/check-versions.mjs:4-12 (compara package.json, src-tauri/Cargo.toml y tauri.conf.json; no lee el tag). .github/workflows/desktop-release.yml:82 (tagName desde github.ref_name).

Pregunta abierta: ¿Cuál es el remoto canónico y el procedimiento único de release para desktop Qt, devices y npm CLI?

Cómo cerrarlo: Actualizar runbook y check para el nuevo layout, arreglar remoto y secrets, y mover el check a CI para que un tag con versiones distintas falle antes de construir.

### Rutas de datos y continuidad

En desktop la ruta es %APPDATA%/Ciacco vía dirs, pero en Android la DB usa app.path().app_data_dir() de Tauri y las playlists quedan app-private; main resuelve esto dentro del setup Tauri. El shell Qt debe usar exactamente las mismas rutas o la biblioteca/sesión desaparece. Si devices cambia de applicationId, el directorio de datos cambia de dueño y no hay migración sin export/import.

Evidencia: src-tauri/src/db/mod.rs:68-77,457-490; src-tauri/src/lib.rs:2097-2117,2251-2257; src-tauri/src/db/playlists.rs:23-38; docs/plan-core-desktop-devices.md:142-149; docs/plan-rust-nativo.md:245

Pregunta abierta: ¿devices mantiene el applicationId actual para heredar /data/data/... o se acepta migrar datos con export/import? ¿El core expone AppPaths y el shell nunca compone rutas por su cuenta?

Cómo cerrarlo: Definir AppPaths (app_data, playlists, covers, logs) en el core con tests por plataforma; decidir paquete Android y, si cambia, escribir la migración antes de la primera release de devices.

### Settings: copias y escritores

Los ajustes existen tres veces (localStorage Svelte, Mutex AppState.settings y v2-settings.json) y hay escritores que no pasan por el Mutex: el API agéntica cambia volumen en DB y motor pero no en el Mutex ni avisa a la UI; después un updateSettings de la UI reenvía el objeto completo y reescribe el valor viejo. El código ya parchea a mano este problema para sync token/estado de sync. AppSettings mezcla campos de core (volumen, EQ, crossfade, salida, sync) con campos solo-UI (tema, accent, bloom, lite, onboarding, flotante).

Evidencia: src-tauri/src/models.rs:534-608; src/lib/stores/app.svelte.ts:126,827-870,4120-4153; src-tauri/src/lib.rs:147-159,653-675,1436-1497; src-tauri/src/agent_api.rs:686-697,896-904; src-tauri/src/db/settings.rs:11-18; src-tauri/src/db/mod.rs:1576-1582

Pregunta abierta: ¿Los settings pasan a un único SettingsStore del core con mutación por campo (volumen actualiza memoria, disco y evento), y AppSettings se parte en core vs preferencias de shell? ¿El volumen es estado del Player en vez de setting?

Cómo cerrarlo: Un SettingsStore en ciacco-core con lock, persistencia y eventos; API de parche por campo; dueño declarado para las claves de UI; test de agente-cambia-volumen y UI-guarda-otro-setting.

### Shell-only en Rust y media controls

El plan cierra shell C++/cxx y pone MediaSession/FGS, wallpaper, updater y Discord en el shell; pero hoy esas piezas son Rust (souvlaki, tauri-plugin-updater, discord-rich-presence, bridge del wallpaper) y algunas están dentro de módulos que se mueven (audio/media_controls.rs, integrations/updater.rs, Integrations.discord). El motor además llama directamente a OsMediaControls, así que no basta con dejar media controls en el shell: hace falta una interfaz de estado/eventos entre core y shell.

Evidencia: docs/plan-core-desktop-devices.md:57-64,158-162,246-250; docs/plan-rust-nativo.md:183,318,362; src-tauri/src/audio/mod.rs:1450,1682-1684,1713-1715,1727-1729,2225-2227,2613-2619; src-tauri/src/audio/media_controls.rs:88-151; src-tauri/src/integrations/updater.rs:17,530-598; src-tauri/src/integrations/mod.rs:18,87-92

Pregunta abierta: ¿MediaSession/SMTC/MPRIS se implementan en C++/Qt y el core solo emite estado, o se conserva un crate Rust auxiliar (souvlaki) enlazado al shell? ¿Dónde viven updater y Discord si el shell es C++?

Cómo cerrarlo: Fijar en Fase 0/1 una capa nativa Rust (staticlib) o reescritura C++; definir en el core un observador de reproducción (track/posición/estado) que el shell traduzca a SMTC/MPRIS/FGS; sacar media_controls del motor y de audio/.

### Tamaño del APK

El APK Tauri 4.6.2 arm64 pesa 25.665.379 B; el prototipo QML x86_64 solo-UI pesa 42.877.783 B (35,3 MiB en lib/x86_64, casi todo Qt). Al añadir el core Rust (libdafhi_lib.so = 21.328.992 B en 4.6.2) y ML Kit, el APK de devices se iría aproximadamente a 60-65 MB. El plan-core no tiene presupuesto de tamaño para phone; el <30 MB de plan-rust-nativo:444 ya es inalcanzable con Qt.

Evidencia: Release v4.6.2 (dbqp01/ciacco): ciacco-android-arm64.apk 25.665.379 B; bench/mobile/build-android/ciacco-mobile.apk 42.877.783 B; unzip -l: lib/x86_64 35,3 MiB; libdafhi_lib.so 21.328.992 B; plan-core sin mención de tamaño de APK (solo TV 280 MB en :145-146); plan-rust-nativo:444.

Pregunta abierta: ¿Cuál es el presupuesto de APK para devices y se acepta duplicar el tamaño actual, o se recorta Qt/ML Kit/ABIs antes de Fase 3?

Cómo cerrarlo: Medir un APK devices arm64 Release con core+servicios y fijar presupuesto; si importa, evaluar quitar plugins Qt no usados, splits por ABI y el coste real de ML Kit.

### Wallpaper y ventanas auxiliares

El bridge del wallpaper es shell, pero hoy lee AppState/AudioEngine internos y emite control a través del WebView principal; la ventana flotante es una segunda WebView que hace polling del motor y manda transporte por evento a la ventana principal. Tras extraer el core ese acceso a internos no existirá: el core necesita una API pública de snapshot/suscripción y el shell Qt reimplementa flotante y wallpaper. Mientras el WebView esté suspendido o cerrado, el avance de cola depende de la UI.

Evidencia: src-tauri/src/wallpaper_bridge.rs:17,27,175,195-199,216-227,314-321; src-tauri/src/wallpaper_project.rs:40-70; src-tauri/src/aux_windows.rs:56-66,69-123; src/main.ts:8-19; src/lib/floating/aux-playback.svelte.ts:5-35; src-tauri/src/lib.rs:1246-1262; src-tauri/src/audio/mod.rs:2211-2233

Pregunta abierta: ¿El flotante Qt usa su propia ventana y eventos del core (sin WebView), y el wallpaper recibe un snapshot público en vez de AppState? ¿Qué API mínima de estado necesita el wallpaper (track, portada, letra, posición)?

Cómo cerrarlo: Publicar en el core un PlayerSnapshot y suscripción, más comandos de transporte; eliminar AppState del wallpaper; prototipar flotante y wallpaper Qt contra esa API en Fase 0.5/2.

## Riesgo bajo (4)

### Alineado de letras local (core, paridad Android)

El plan pone 'alineado de letras' en ciacco-core, pero hoy solo compila en Windows (ort/DirectML y whisper.cpp win-x64); en Android local_align_status devuelve supported=false. Si devices debe tener Lite/Turbo/Studio, ONNX Runtime Android es trabajo nuevo no incluido en el plan; si no, es una diferencia de producto que conviene declarar.

Evidencia: src-tauri/Cargo.toml:52 (ort solo Windows); src-tauri/src/integrations/local_align.rs:16-17 (std::os::windows); src-tauri/src/lib.rs:777-806,808-830; README.md:133; plan-core:61; plan-rust-nativo:76.

Pregunta abierta: ¿El alineado local queda fuera de devices v1 (solo .lrc/LRCLIB) o se añade ONNX Runtime Android como tarea del core?

Cómo cerrarlo: Declararlo explícitamente en el alcance de devices; si entra, evaluar ort Android/ONNX Runtime mobile + modelos (~355 MB Lite) y medir RAM/arranque en dispositivo.

### Comportamientos de Activity: back, edge-to-edge, notificación y task removal

El back actual se resuelve con JS del WebView (window.__dpBack) y moveTaskToBack en la raíz; la notificación relanza MainActivity singleTask; onTaskRemoved deja sonar si playing y para si paused; edge-to-edge y cutout están implementados. QML no tiene JS de por medio y el prototipo no implementa back; el plan-core solo menciona safe areas.

Evidencia: scripts/patch-android-project.mjs:924-937 (back), 694-703 (content intent), 589-596 (onTaskRemoved), 1008-1027 (edge-to-edge); APK 4.6.2 (aapt xmltree): launchMode 0x2, configChanges 0xfb4; bench/mobile/qml/Mobile.qml:1-60 (sin Keys/back); plan-core:39,144; plan-rust-nativo:85.

Pregunta abierta: ¿Cómo se define el back en QML (pila, predictive back, raíz a background) y qué pasa al tocar la notificación y al swipe desde Recents?

Cómo cerrarlo: Implementar NavigationStack/pop y moveTaskToBack en la raíz, singleTask + content intent, tema de status bar; probar notificación, Recents, rotación y cutout en dispositivo.

### Lista de módulos a mover

La lista del plan omite piezas que los módulos movidos necesitan: http_util.rs (usado por agent_api, sync/server y wallpaper_bridge), los helpers de análisis y now_playing_snapshot/align_track_local del lib.rs, y el adaptador de settings. db depende de sync::manifest para el hash de audio, así que hay que mover ambos a la vez. Mover módulos enteros literal no se sostiene.

Evidencia: docs/plan-core-desktop-devices.md:50-53; src-tauri/src/http_util.rs:1-3; src-tauri/src/agent_api.rs:22; src-tauri/src/sync/server.rs:22; src-tauri/src/wallpaper_bridge.rs:21; src-tauri/src/lib.rs:284-372,949-1072,1194-1230; src-tauri/src/db/mod.rs:33-37

Pregunta abierta: ¿http_util va al core como utilidad pública y el wallpaper bridge (shell) depende de él, o se duplica? ¿Los helpers de análisis van a audio/analysis o a un módulo jobs?

Cómo cerrarlo: Completar la tabla de Fase 1 con cada archivo y helper, crate destino y visibilidad; extraer db y sync en el mismo paso.

### Navegación

Hay una ambigüedad de nombres que el shell Qt puede heredar o "corregir" sin querer: el ítem de sidebar con id `sync` se etiqueta "Letras" y abre el gestor de motores de alineado (`SyncView`), mientras el sync LAN real vive dentro de Ajustes. Un rename en Qt rompería expectativas y enlaces internos.

Evidencia: src/lib/components/Titlebar.svelte:133 (`{ id: 'sync', label: 'Letras' }`); src/App.svelte:27 (ruta sync→SyncView); src/lib/views/SyncView.svelte:7-42 (Lite/Turbo/Studio/Smart); src/lib/views/SettingsView.svelte:1467-1843 (sync LAN en Ajustes).

Pregunta abierta: ¿Se mantiene el label "Letras" para el gestor de motores o se renombra a algo como "Motores" en el shell Qt?

Cómo cerrarlo: Fijar el nombre y la ubicación en una línea del plan de paridad; si cambia, actualizar navegación y atajos a la vez.

