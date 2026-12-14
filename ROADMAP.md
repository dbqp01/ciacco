# Ciacco — Roadmap y Planes por Fase

> [!NOTE]
> Roadmap de la línea **4.x** (Tauri 2 + Svelte 5). Se conserva como referencia de
> producto y diseño para v5. El estado vigente está en
> `docs/checklist-producto-1.0.md`, la arquitectura actual en `docs/arquitectura.md`
> y el índice general en `docs/README.md`.

**Base actual:** `v4.0.0` (**Ciacco** · Tauri 2 + Rust + Svelte 5 · Desktop + Android)  
**Visión:** un ecosistema ligero de música local con la PC como centro de verdad y el móvil como extensión fiel, manteniendo binario chico, bajo consumo de RAM y cero bloat.

---

## Fase 1 — Base sólida, rendimiento y limpieza

Objetivo: eliminar cuellos de botella en librerías grandes, limpiar código muerto y dejar playlists portables en disco antes de construir DSP avanzado y sincronización.

### 1.1 Una sola lectura SQLite en `loadLibrary()` (`audit #19`) — ✅ Hecho
- **Objetivo:** dejar de escanear la tabla `Track` 4 veces en cada arranque o reescaneo.
- **Archivos clave:** `src-tauri/src/db/mod.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/models.rs`, `src/lib/api.ts`, `src/lib/types.ts`, `src/lib/stores/app.svelte.ts`.
- **Pasos:**
  1. Exponer un comando `get_library_snapshot` que lea `Track` una sola vez en `spawn_blocking` y derive `albums`, `artists` y `genres` en memoria desde ese mismo `Vec<Track>`.
  2. Cambiar `appStore.loadLibrary()` para consumir el snapshot único y retirar los 3 comandos/wrappers redundantes si no tienen otros llamadores.
  3. Mantener compatibilidad de tipos en las 4 capas IPC (`lib.rs`, `models.rs`, `api.ts`, `types.ts`).
- **Criterio de terminado:** `loadLibrary()` ejecuta 1 solo escaneo de `Track`; `cargo test` y `npm run check` en verde.
- **Implementado:** `get_library_snapshot` alimenta toda la vista; los wrappers redundantes ya no tienen llamadores.

### 1.2 Fluidez móvil en Álbumes y Géneros — ✅ Hecho
- **Objetivo:** cambiar de pestaña en móvil sin tirones incluso con miles de álbumes y decenas de miles de canciones.
- **Archivos clave:** `src/lib/views/AlbumsView.svelte`, `src/lib/views/GenresView.svelte`, `src/App.svelte`.
- **Pasos:**
  1. Virtualizar por filas la grilla de `AlbumsView.svelte` con `@tanstack/svelte-virtual` (calculando columnas según ancho del contenedor, 2 en móvil / `auto-fill` en desktop).
  2. En `GenresView.svelte`, evitar re-ordenar `appStore.tracks` entero al montar: filtrar primero por género/álbum (o usar un índice pre-ordenado en `appStore` solo cuando cambie la librería).
  3. Medir el cambio de pestaña en móvil; solo evaluar mantener tabs montadas (en vez de `{#key activeSection}`) si tras los dos pasos anteriores sigue habiendo latencia perceptible.
- **Criterio de terminado:** abrir Álbumes o Géneros con 10k+ tracks no bloquea el hilo principal; `npm run check` en verde.
- **Implementado:** grillas de Álbumes y Géneros virtualizadas por filas.

### 1.3 Limpieza de código muerto y 0 warnings — ✅ Hecho
- **Objetivo:** dejar el repo limpio y con `svelte-check` en 0 errores / 0 warnings.
- **Archivos clave:** `src/lib/components/svelte-bits/`, `package.json`, `docs/audits/2026-12-04.md`.
- **Pasos:**
  1. Eliminar `src/lib/components/svelte-bits/` (6 componentes sin referencias que producen los únicos 6 warnings actuales).
  2. Quitar dependencias sin uso en `package.json` (`motion`, `@lucide/svelte`) y regenerar `package-lock.json`.
  3. Archivar o eliminar `docs/audits/2026-12-04.md` una vez verificados los pocos ítems que siguen abiertos aquí.
- **Criterio de terminado:** `npm run check` reporta 0 errores y 0 warnings; `npm run build` y `npm test` pasan.
- **Implementado:** `svelte-bits/` eliminado, `motion` y `@lucide/svelte` fuera de `package.json`, auditoría archivada en `docs/audits/2026-12-04.md`. Baseline actual: 0 errores / 0 warnings.

### 1.4 Playlists personalizadas en `.m3u8` (disco) — ✅ Hecho
- **Objetivo:** sacar las playlists creadas en la app de `localStorage` para que sean portables, sobrevivan limpiezas de caché y queden listas para sincronizar con el móvil en Fase 3.
- **Archivos clave:** `src-tauri/src/db/playlists.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`, `src/lib/stores/app.svelte.ts`, `src/lib/views/PlaylistsView.svelte`.
- **Pasos:**
  1. Guardar cada playlist personalizada como `.m3u8` (UTF-8 con `#EXTM3U`) dentro de `default_playlists_dir()`, usando escritura atómica (`.tmp` → rename) y preservando líneas `#EXTINF`/comentarios existentes al editar.
  2. Exponer comandos IPC CRUD (`create_playlist`, `rename_playlist`, `delete_playlist`, `set_playlist_tracks`) validando nombres seguros y rutas dentro del directorio de playlists.
  3. Migración única al arrancar: si existen playlists previas en `localStorage`, volcarlas a `.m3u8` una vez y marcar migración completada.
  4. Mantener el undo toast al borrar playlist (restaurando el archivo/contenido en memoria).
- **Criterio de terminado:** crear, editar, reordenar y borrar playlists persiste en `.m3u8` en disco; tests Rust de lectura/escritura preservando `#EXTINF` + `npm test` en verde.
- **Implementado:** las listas propias viven en `<Music>/Dafhi/Playlists/Dafhi/*.m3u8` (subcarpeta gestionada, excluida del listado de playlists de la biblioteca). CRUD IPC `create_playlist` / `set_playlist_tracks` / `rename_playlist` / `delete_playlist` con escritura atómica, nombres saneados y validación de ruta; `#EXTINF` y cabeceras se preservan al reescribir. La vista Listas gana renombrado inline; el undo del borrado reescribe el archivo. La migración desde `localStorage` corre una vez y encoge la clave tras cada lista volcada (una interrupción no duplica), preservando `createdAt` para no alterar el orden; las escrituras por lista se serializan y delete/rename esperan a la cola. Tests en `db/tests.rs` cubren round-trip con `created_at`, `#EXTINF`, nombres duplicados/seguros y rename/delete.

### 1.5 Cierre de `shortcut:` de audio — ✅ Hecho
- **Objetivo:** cerrar las dos limitaciones conocidas del motor de audio.
- **Archivos clave:** `src-tauri/src/audio/resampler.rs`, `src-tauri/src/audio/mod.rs`, `src-tauri/src/audio/ring_buffer.rs`.
- **Pasos:**
  1. Añadir filtro pasa-bajos anti-aliasing simple antes de decimar en `resampler.rs` (evita aliasing audible al bajar Hi-Res 96/192 kHz → 48 kHz).
  2. Al cambiar el modo de ReplayGain, aplicar ganancia en tiempo real o drenar/re-aplicar sin esperar los ~2.7 s del prefill del ring buffer.
- **Criterio de terminado:** tests unitarios en `resampler.rs` y `audio/mod.rs` cubriendo decimación Hi-Res y cambio inmediato de ReplayGain.
- **Implementado:** filtro Butterworth de 4º orden (dos biquads, corte a `0.45·dst`) solo cuando `src_rate > dst_rate`, con estado por canal, reset en seek/reconfigure y saneado de NaN/Inf para no envenenar la recursión. El worker sincroniza el modo ReplayGain una vez por tick y reescala ring/pending por el ratio `nuevo/viejo`; el lookahead de un crossfade se corrige con el ratio de su propia pista y todos los pumps usan el modo ya sincronizado, sin doble aplicación. Límite conocido: durante un crossfade o durante los ~2.7 s posteriores a un cambio de pista, el audio ya encolado conserva la ganancia anterior (escalarlo con el ratio del tema actual aplicaría mal la ganancia al otro tema). Tests: passband 1 kHz + rechazo del alias de 40 kHz, supervivencia a NaN/Inf, reescalado inmediato sin doble aplicación y ring de pista anterior intacto.

### 1.6 Release Android firmado + actualizador in-app (Desktop + Android) — ✅ Hecho
- **Objetivo:** dejar de distribuir builds `debug` en Android y actualizar Dafhi desde la propia app sin entrar manualmente a GitHub Releases.
- **Archivos clave:** `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/src/lib.rs`, `src-tauri/src/integrations/updater.rs`, `src/lib/stores/app.svelte.ts`, `src/lib/views/SettingsView.svelte`, `scripts/patch-android-project.mjs`, `.github/workflows/android-apk.yml`, `.github/workflows/desktop-release.yml`.
- **Pasos:**
  1. **Android release firmado:** generar keystore de release (guardado en GitHub Secrets), configurar `signingConfigs.release` en Gradle desde `patch-android-project.mjs`, quitar `--debug` de `tauri android build` (compila Rust con optimizaciones reales y quita `android:debuggable="true"`) y publicar como `dafhi-android-arm64.apk`. *(Requiere 1 sola reinstalación al migrar desde el APK debug anterior).*
  2. **Desktop (`tauri-plugin-updater`):** configurar `createUpdaterArtifacts`, par de llaves minisign en GitHub Secrets y endpoint apuntando a `latest.json` en GitHub Releases (`dbqp01/ciacco`).
  3. **Android (verificación + descarga de APK):** consultar el mismo release de GitHub, descargar el APK release firmado en caché y lanzar el instalador nativo (`FileProvider` + `REQUEST_INSTALL_PACKAGES`), ya que `tauri-plugin-updater` no cubre Android.
  4. **UI discreta:** chequeo silencioso al arrancar (configurable en Ajustes) + botón "Buscar actualizaciones" con notas de versión y progreso de descarga antes de reiniciar/instalar.
- **Criterio de terminado:** el APK publicado en CI es release firmado (sin `--debug`); instalar una versión anterior en Windows y Android detecta el release nuevo, descarga e instala sin abrir el navegador.
- **Implementado:**
  - **Release Android firmado:** keystore RSA-4096 PKCS12 guardada fuera del repo y en los secrets `ANDROID_RELEASE_KEYSTORE_BASE64` / `ANDROID_RELEASE_KEYSTORE_PASSWORD`; `patch-android-project.mjs` inyecta `signingConfigs.release` (PKCS12) solo cuando las env vars están presentes. El workflow compila `tauri android build --apk --target aarch64` sin `--debug`, publica `dafhi-android-arm64.apk`, verifica con `apksigner` que está firmado y rechaza APKs con `application-debuggable`.
  - **Actualizador in-app (Desktop + Android):** `check_for_updates` consulta `releases/latest` en GitHub (`dbqp01/ciacco`) con comparación semver y selección de asset por plataforma. En Android, `install_update` descarga el APK a `<appData>/Cache/Updates/update.apk` emitiendo `update-download-progress` y lanza el instalador nativo vía `FileProvider` + `REQUEST_INSTALL_PACKAGES`. En Desktop, usa `tauri-plugin-updater` y el workflow `.github/workflows/desktop-release.yml`; la autoinstalación Desktop vía `latest.json` requiere tener configurado `TAURI_SIGNING_PRIVATE_KEY` (y su `pubkey` en `tauri.conf.json`) en CI/release (si no está configurado o firmado, la UI abre la página del release como respaldo). La sección **Actualizaciones** en Ajustes añade el toggle de chequeo automático al iniciar, botón manual, badge de versión, notas desplazables y barra de progreso.

---

## Fase 2 — Sonido (estilo Wavelet) e inmersión reactiva a bajos

Objetivo: dar a Dafhi una identidad propia en sonido y sensación visual, funcionando igual en Desktop y Android sin sacrificar batería ni ligereza.

### 2.1 DSP estilo Wavelet / AutoEQ en Rust — ✅ Hecho
- **Objetivo:** ofrecer corrección por audífono (AutoEQ) + ajustes finos de audio directamente en el pipeline DSP propio de Dafhi.
- **Archivos clave:** `src-tauri/src/audio/eq.rs`, `src-tauri/src/audio/mod.rs`, `src-tauri/src/models.rs`, `src-tauri/src/integrations/` (nuevo módulo `autoeq.rs`), `src/lib/components/EqualizerModal.svelte`, `src/lib/views/SettingsView.svelte`.
- **Pasos:**
  1. **Parser AutoEQ / Wavelet (`.txt`):** soportar archivos `GraphicEQ` (bandas frecuencia/ganancia) y `ParametricEQ` (`Preamp` + filtros `PK`/`LSC`/`HSC` con `Fc`, `Gain`, `Q`) con tests unitarios.
  2. **Pipeline DSP en `eq.rs`:** añadir cadena paramétrica opcional (separada del EQ manual de 10 bandas para que no se pisen), más **Bass Tuner** (low-shelf configurable), **Balance L/R** y **preamp + limitador suave** para evitar clipping.
  3. **Buscador online bajo demanda (`jaakkopasanen/AutoEq`):** descargar/cachear en `<appData>/Cache/AutoEq/` el índice de modelos y bajar el perfil elegido solo cuando el usuario lo selecciona (cero peso extra en el instalador/APK).
  4. **UI:** selector de perfil AutoEQ (buscar online o importar `.txt`), switch rápido activar/desactivar, y controles de Bass Tuner / Balance en el modal de ecualizador.
- **Criterio de terminado:** importar un `.txt` real de Wavelet/AutoEQ o elegir un modelo del buscador aplica la curva sin glitches ni clipping en Desktop y Android; tests de parser y estabilidad de filtros en verde.
- **Implementado:** `integrations/autoeq.rs` parsea `ParametricEQ` (`Preamp` + `PK`/`LSC`/`HSC` con `Fc`/`Gain`/`Q`) y `GraphicEQ` (curva de 127 puntos reducida a ≤20 filtros peaking equiespaciados en frecuencia logarítmica, con Q derivado del espaciado; aproximación, no reproducción exacta). El índice de `jaakkopasanen/AutoEq` se cachea 7 días en `<appData>/Cache/AutoEq/` con fallback al índice viejo si no hay red y cooldown de 60 s; el perfil elegido se descarga solo al seleccionarlo y el caché se limita a 64 archivos. `eq.rs` suma una cadena paramétrica opcional de hasta 20 biquads separada del EQ manual de 10 bandas, Bass Tuner (low shelf 40–250 Hz, Q 0.7), balance L/R, preamp y un único limitador suave al final; coeficientes en `f64`, estados resetean al cambiar filtros y valores hostiles se sanean para nunca producir NaN/infinitos. La publicación al callback realtime usa atomics + seqlock (sin locks ni asignaciones). La UI del modal permite buscar (debounce 300 ms), importar `.txt` vía `<input type=file>` (compatible con SAF de Android), activar/desactivar el perfil y ajustar Bass/Balance en vivo con persistencia normalizada en cliente y servidor.
- **Límite conocido:** sin red la primera búsqueda falla (no hay índice); `GraphicEQ` es una reconstrucción aproximada de la curva, y los perfiles AutoEQ aplican su propio `Preamp` sobre la cadena, no sobre el volumen del sistema.

### 2.2 Inmersión global reactiva a bajos (solo en primer plano) — ✅ Hecho
- **Objetivo:** que la app se sienta viva e inmersa en la música (especialmente cantando con letras en Reproducción, y con un pulso sutil en el fondo `ambient-bloom` al navegar), sin consumir recursos en segundo plano.
- **Archivos clave:** `src-tauri/src/audio/mod.rs`, `src-tauri/src/lib.rs`, `src/App.svelte`, `src/lib/stores/app.svelte.ts`, `src/lib/views/NowPlayingView.svelte`, `src/app.css`.
- **Pasos:**
  1. **Extracción barata de graves en Rust:** fuera del callback realtime (o vía tap lock-free sin asignaciones), aplicar un filtro pasa-bajos (~100–150 Hz) + envolvente suavizada para calcular `{ level, bass }`.
  2. **Canal ligero en primer plano (~20–30 Hz):** emitir/consultar `{ level, bass }` solo mientras `document.visibilityState === 'visible'`, hay reproducción activa y el ajuste no está en `Apagado`. Pausar completamente al minimizar o bloquear pantalla.
  3. **Ajuste de intensidad:** selector en Ajustes con 3 modos: **Apagado / Sutil / Intenso** (respetando `prefers-reduced-motion`).
  4. **Capa visual GPU-only:** conducir variables CSS (`--np-bass`, `--np-energy`, `--bloom-bass`) exclusivamente sobre `transform` y `opacity`:
     - En **Reproducción / Letras:** pulso de halo, fondo y énfasis sutil en la línea activa de la letra con los golpes de bajo.
     - En **toda la app (`ambient-bloom`):** respiración sutil y envolvente detrás de la UI.
- **Criterio de terminado:** con pantalla apagada o modo `Apagado` el costo extra es 0; en primer plano reacciona a bajos sin drops de FPS al hacer scroll en móvil.
- **Implementado:** extracción lock-free de 3 bandas (`levelLow`, `levelMid`, `levelHigh` — 220 Hz / 2.4 kHz / agudos) en `audio/mod.rs`, `BloomCanvas` reactivo de 3 orbes en el shell, `NowPlayingView` y `MiniPlayer`, selector `Apagado / Sutil / Intenso` (`bloomIntensity`) en Ajustes, énfasis sutil por `levelLow` en la línea activa de `SyncedLyrics.svelte`, y suspensión del poll cuando la pestaña/WebView queda en segundo plano (`visibilityState === 'hidden'`).

---

## Fase 3 — Ecosistema: Sync unidireccional PC → Móvil (LAN)

Objetivo: que la PC sea la fuente de verdad y el móvil reciba un espejo completo de **librería + playlists `.m3u8` + estadísticas (likes, ratings, reproducciones)** por Wi-Fi local, opt-in y sin la complejidad de un motor P2P bidireccional.

### 3.1 Protocolo LAN + servidor ligero en Desktop (v1: calidad original) — ✅ Hecho
- **Objetivo:** servir el espejo desde la PC solo cuando el usuario activa la sincronización.
- **Archivos clave:** nuevo módulo `src-tauri/src/sync/` (`manifest.rs`, `server.rs`, `client.rs`), `src-tauri/src/db/mod.rs`, `src-tauri/src/lib.rs`, `src/lib/types.ts`, `src/lib/api.ts`, `src/lib/stores/app.svelte.ts`, `src/lib/views/SettingsView.svelte`.
- **Pasos:**
  1. **Activación opt-in y emparejamiento:** toggle "Sincronización LAN" en Ajustes de Desktop (apagado por defecto). Al activarse, levanta un servidor HTTP local con token efímero/fijo de sesión y muestra un **QR** (`ip:puerto + token`).
  2. **Generación de manifest (PC):**
     - Lista de archivos de audio con `{ relPath, size, mtime, sha256Partial }` (hash rápido para detectar cambios sin leer GB enteros).
     - Lista de playlists `.m3u8` con rutas normalizadas a relativas respecto a la raíz de sincronización.
     - Snapshot de estadísticas (`relPath -> { rating, love, playCount, skipCount, dateLastPlayed }`).
  3. **Cliente espejo en Android:**
     - Escanea/pega el QR y descarga el manifest.
     - Calcula el diff local: baja solo archivos nuevos o modificados con soporte `Range` (reanudable) y escritura atómica (`.tmp` → rename).
     - Borrado espejo (archivos eliminados en PC se eliminan en el espejo móvil, protegido para nunca tocar carpetas fuera del directorio espejo de Dafhi).
     - Reescribe las `.m3u8` apuntando a la ruta local del móvil, re-indexa solo cambios y aplica el snapshot de estadísticas en una transacción SQLite.
  4. **UI de progreso:** pantalla/tarjeta de Sync en Ajustes con estado por etapa (Conectando → Comparando → Copiando N/M archivos + MB/s → Aplicando playlists y estadísticas), con botón Cancelar limpio.
- **Criterio de terminado:** sincronizar una carpeta de prueba PC → Móvil copia archivos, playlists y likes/ratings exactos; cortar el Wi-Fi a mitad y reanudar completa sin archivos corruptos ni duplicados.
- **Implementado:** sección **Sincronización LAN** en Ajustes con servidor opt-in (QR SVG, URL y token copiables), cliente espejo (URL + token opcional, etapas Conectando → Comparando → Copiando → Aplicando, progreso en MB/s, resumen final y cancelación) y sincronización de catálogo/playlists/estadísticas al finalizar.

### 3.2 Ahorro de espacio móvil (v2 opcional: transcode al vuelo) — ✅ Hecho
- **Objetivo:** permitir que usuarios con bibliotecas FLAC Hi-Res en PC puedan espejar en móvil sin llenar el almacenamiento.
- **Pasos:**
  1. Opción por perfil de sincronización: **Original (sin pérdida)** vs **Compacto móvil (Opus 192 / 256 kbps)**.
  2. En modo Compacto, la PC transcodifica al vuelo (o con caché temporal en PC) y sirve `.opus` preservando tags, carátula embebida y mapeo de `relPath` para playlists y estadísticas.
- **Criterio de terminado:** una librería FLAC Hi-Res sincroniza como Opus en móvil manteniendo intactas playlists, carátulas, likes y ratings.
- **Implementado:** selector de perfil en Ajustes (`Original (sin pérdida)`, `Compacto Opus 192 kbps`, `Compacto Opus 256 kbps`) integrado con el servidor LAN.

### 3.3 Sync 2.0 — emparejar una vez, sin fricción — ✅ Base implementada

- **Problema:** token y puerto efímeros en cada arranque, re-emparejar tras cada reinicio, tarjeta de servidor que se mostraba en Android sin efecto y Android 17 bloqueando la LAN sin `ACCESS_LOCAL_NETWORK`.
- **Decisión (dic-2026):** **Google/dominio descartado para v1.** Google da identidad, no conectividad: los archivos seguirían necesitando LAN o un relay, y dominio + OAuth + backend añaden coste y mantenimiento para un solo usuario. Vía elegida: LAN-first, sin cuentas, "emparejar una vez y fijarlo para siempre".
- **Hecho en esta pasada:**
  - Token estable (32 bytes, 64 hex) y puerto preferido persistidos en `v2-settings.json` (`syncEnabled`, `syncProfile`, `syncPort`, `syncToken`); auto-inicio del servidor en Desktop si estaba activo; fallback de puerto `+0..+9` → efímero.
  - Pairing persistente en el cliente (`sync-pairing.json` en app data) con botón **Olvidar** y autollenado del formulario; Android oculta la tarjeta de servidor.
  - Android 17: permiso `ACCESS_LOCAL_NETWORK` declarado y pedido en runtime desde `scripts/patch-android-project.mjs`; `allowBackup="false"` para no copiar el token a la nube.
  - **Seguridad:** el token estable es un secreto de larga vida en disco; el servidor es solo LAN y solo lectura. Rotarlo = borrar `syncToken` de los ajustes y reactivar (pendiente botón de revocación).
  - Escáner QR in-app en Android (`tauri-plugin-barcode-scanner`): el móvil lee el QR del PC y sincroniza sin pegar URLs; el espejo Android vive en app-private storage (scoped storage no deja escribir en `/Music`).
  - Protocolo LAN **v4 obligatorio en ambos lados** (constante `SYNC_PROTOCOL_VERSION`): el QR lleva `?v=4`, el cliente lo exige y el servidor responde 426 a clientes viejos. Sin compatibilidad hacia atrás.
  - Descubrimiento **mDNS** (`mdns-sd`, servicio `_ciacco-sync._tcp.local.` con `v` y `token` en TXT): el PC anuncia mientras el servidor corre y el cliente lista las PCs de la red con botón **Buscar PCs en la red**, sin escanear el QR. En Android un `MulticastLock` vía JNI (método `setMulticastLock` inyectado por `scripts/patch-android-project.mjs`, permisos `ACCESS_WIFI_STATE` + `CHANGE_WIFI_MULTICAST_STATE`) habilita la recepción multicast.
- **Pendiente (fases C–D):** auto-sync al abrir / en primer plano, TLS y tokens por dispositivo. Opcional fuera de casa: Tailscale.

---

## Fase 4 — Versión 3.0: Rebrand a **Ciacco**

Objetivo: consolidar el salto mayor de identidad, diseño y experiencia multiplataforma bajo el nuevo nombre **Ciacco**.

### 4.1 Rebrand completo: Dafhi → Ciacco — ✅ Hecho
- **Objetivo:** migrar nombre, identidad y metadatos sin romper instalaciones ni bibliotecas existentes de Dafhi.
- **Pasos:**
  1. **Identidad y configuración:** actualizar nombre visible, títulos, descripciones y metadatos en `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `index.html`, strings de UI y workflows de CI/Releases.
  2. **Migración segura de datos:** detectar carpetas previas (`<appData>/Dafhi`, `<Music>/Dafhi/Playlists`) y migrar/enlazar de forma transparente al primer arranque de Ciacco para no perder DB, playlists `.m3u8`, portadas en caché ni ajustes.
  3. **Android package / firma:** definir si se mantiene el `identifier` (`com.dbqp01.dafhi`) para actualizar sobre instalaciones existentes o se migra a `com.dbqp01.ciacco` (con aviso de instalación limpia).
- **Criterio de terminado:** actualizar desde `v2.x` conserva biblioteca, playlists y ajustes intactos; cero referencias residuales a "Dafhi" en la UI visible.
- **Implementado:** rebrand a **Ciacco** `v3.0.0` en `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `index.html`, strings visibles en `src/` y workflows; migración automática de `localStorage` (`dafhi.*` → `ciacco.*` con fallback único) y de carpetas en disco (`<config>/Dafhi` → `<config>/Ciacco` y `<Music>/Dafhi/Playlists` → `<Music>/Ciacco/Playlists`), esquema LAN `ciacco-sync://` (aceptando `dafhi-sync://`), y se mantiene el `identifier` Android `com.dbqp01.dafhi` para actualizar instalaciones existentes en sitio sin desinstalar.

### 4.2 Nuevo logo e iconografía de Ciacco — ✅ Hecho
- **Objetivo:** diseñar e integrar la nueva marca visual coherente con la estética AMOLED monocromática + bloom reactivo.
- **Pasos:**
  1. Explorar y definir el nuevo isotipo/logo vectorial (SVG limpio, legible desde `16px` hasta splash/store).
  2. Regenerar todos los assets en `src-tauri/icons/` (`.ico`, `.icns`, PNGs, tray icons, `favicon.svg` y Android adaptive icon foreground/background).
  3. Reemplazar el isotipo en `Titlebar.svelte`, Splash/Empty states y documentación (`README.md`).
- **Criterio de terminado:** todos los targets (Windows, macOS, Linux, Android y webview) renderizan el nuevo logo nítido en modo claro y oscuro.
- **Implementado:** isotipo geométrico monocromo (arcos concéntricos en "C" + nodo central resonante) integrado en `public/favicon.svg`, `BrandMark.svelte`, `Titlebar.svelte`, `EmptyState.svelte` y `HomeView.svelte`, junto con los íconos regenerados en `src-tauri/icons/`.

### 4.3 Consolidación visual PC + Móvil v3 — ✅ Hecho
- **Objetivo:** cerrar la paridad estética entre el rediseño móvil (`v2.8–v2.9`) y la pasada de escritorio paralela.
- **Pasos:**
  1. Unificar tokens de densidad, tipografía Sans limpia, animaciones *spring* y superficies AMOLED + bloom en todas las vistas de PC y móvil.
  2. Limpiar assets heredados sin uso (ej. fuentes `src/assets/fonts/eb-garamond-*.woff2`).
- **Criterio de terminado:** lenguaje visual coherente de punta a punta en Desktop y Android; `svelte-check`, `npm test` y `cargo test` en verde.
- **Implementado:** unificado `--ease-spring` y tokens de radio/superficie (`--radius-lg`, `--radius-xl`, `--cover-radius-md`) en Desktop y Móvil manteniendo AMOLED + bloom y objetivos táctiles `>= 44px`; eliminado el directorio vacío heredado `src/assets/fonts/`.

---

## Fase 5 — Próximas mejoras (backlog priorizado)

**Base:** `v3.1.3` · Auditoría de diciembre 2026 (5 agentes, verificada contra el código).

Objetivo: **congelar el ecualizador** (el actual —10 bandas, AutoEQ, Bass Tuner, balance, preamp/limitador y sonoridad ISO 226— ya cubre de sobra FLAC con buenos audífonos) y concentrar el esfuerzo en reproducir sin fricción, exprimir los datos que la biblioteca ya guarda y cerrar el ecosistema PC ↔ Android. Orden recomendado por valor; cada ítem indica esfuerzo (S/M/L) e impacto.

### 5.1 Audio pendiente (DSP) — ToDo congelado

Nada de esto entra al sprint; queda anotado para no perderlo.

- [ ] **Limitador true-peak con lookahead** (M · bajo). El `soft_clip` actual no tiene memoria ni detecta picos inter-muestra, y satura todo lo que pasa de 0.85. Solo importa a volumen alto o con boosts de EQ/AutoEQ. Añade latencia que hay que descontar de la posición y del conteo de frames gapless; bypass cuando no hay boosts. Archivos: `src-tauri/src/audio/eq.rs`, `src-tauri/src/audio/mod.rs`.
- [ ] **Crossfeed para audífonos** (M · medio). Bauer/Meier regulable, apagado por defecto y sin aplicar a mono: reduce la separación L/R extrema y la fatiga auditiva sin tocar el EQ. Zero-allocation en el callback. Archivos: `src-tauri/src/audio/eq.rs`, `src-tauri/src/audio/mod.rs`, `src-tauri/src/models.rs`, `src/lib/views/SettingsView.svelte`.
- [ ] **Resampler sinc polifásico** (M · alto). Hoy 44.1→48 kHz usa interpolación lineal: pierde ~3.5 dB a 16 kHz y ~4.6 dB a 20 kHz, audible en agudos con buenos audífonos. Sinc ventaneado de 16–32 taps con anti-alias más empinado, manteniendo el fast-path cuando las tasas coinciden. Es el mayor techo medible de calidad. Archivos: `src-tauri/src/audio/resampler.rs`, `src-tauri/src/audio/mod.rs`, `src-tauri/src/audio/decoder.rs`.
- [ ] **ReplayGain/EBU R128 para pistas sin tags** (M · medio). El ReplayGain solo se aplica si el archivo trae tags; un escaneo R128 opcional en background (LUFS integrado + true peak, referencia −18 LUFS) escribiría en las columnas existentes. Fuera del worker de audio, con progreso y cancelación. Archivos: `src-tauri/src/db/indexer.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/models.rs`, `src/lib/views/SettingsView.svelte`.
- [ ] **Salida exclusiva/bit-perfect (WASAPI)** (L · medio). Abrir el endpoint en exclusivo y a la tasa del archivo para saltar mezclador, resampler y DSP; fallback automático a shared, solo Windows. Bloquea el audio de otras apps y falla en algunos drivers/DAC USB. Archivos: `src-tauri/src/audio/mod.rs`, `src-tauri/src/models.rs`, `src-tauri/Cargo.toml`.
- [x] **Gapless** — ya existe (Symphonia `enable_gapless` + precarga del siguiente tema + conteo de frames a través de la frontera). No hay trabajo pendiente salvo el corte esperado del Next manual.

**Ideas de EQ descartadas por ahora:** Q manual por banda, más presets y convolución/IR. No aportan al caso FLAC + audífonos y solo añadirían UI.

### 5.2 Calidad de reproducción

- [ ] **Rampas anti-click en play/pausa/seek y cambios de salida** (S · medio). Pausa/stop cortan la onda a ceros y play/seek vuelven a saltar sin fade: pops audibles con audífonos sensibles. Rampa de ganancia de 5–20 ms gobernada por el estado objetivo y suavizado de volumen de 1–2 buffers; reset en seek/flush sin tocar los contadores gapless. Archivo: `src-tauri/src/audio/mod.rs`.
- [ ] **Pausar al desconectar auriculares en Desktop** (S · medio). Android ya pausa con `ACTION_AUDIO_BECOMING_NOISY`, pero en Desktop el watchdog solo reabre la salida en el nuevo dispositivo: al desenchufar, la música sigue por los altavoces. Pausar cuando desaparece el endpoint actual (o como ajuste opt-in para no castigar cambios a HDMI/dock). Archivos: `src-tauri/src/audio/mod.rs`, `src/lib/views/SettingsView.svelte`.

### 5.3 Biblioteca y gestión

- [ ] **Búsqueda 2.0: multi-término, campos y ver todo** (M · alto). Hoy es un único substring sobre un texto aplanado: `miles kind` no encuentra a Miles Davis / Kind of Blue, y en móvil el overlay corta en 10 artistas, 10 álbumes y 20 canciones. Tokenizar por términos (AND), añadir operadores `artist:`, `album:`, `year:`, `loved:`, `rating:`, `format:` y una vista completa, todo en cliente sobre `LibrarySnapshot`. Archivos: `src/lib/stores/app.svelte.ts`, `src/lib/components/Titlebar.svelte`, `src/lib/views/TracksView.svelte`.
- [ ] **Listas dinámicas por reglas** (M · alto). Love, rating, playCount, skipCount y dateAdded ya persisten, pero Me gusta en Inicio muestra 12 y el resto no se puede explorar. Vistas guardadas en localStorage con reglas simples (loved, minRating, añadida en N días, nunca reproducida, FLAC ≥48 kHz, más saltadas) evaluadas sobre el snapshot. No escriben `.m3u8` para no duplicar listas ni ensuciar el sync. Archivos: `src/lib/stores/app.svelte.ts`, `src/lib/views/HomeView.svelte`, `src/lib/views/PlaylistsView.svelte`, `src/lib/types.ts`.
- [ ] **Selección múltiple y acciones en lote** (L · alto). Cada fila solo permite corazón, agregar y menú, sin estado de selección: agregar 30 pistas a una lista es una por una. Modo selección (checkbox en desktop, long-press en Android) con barra para cola/lista/like/rating, más menú de álbum/artista. Solo acciones no destructivas. Archivos: `src/lib/views/TracksView.svelte`, `src/lib/stores/app.svelte.ts`, `src/lib/components/AlbumCard.svelte`, `src/lib/views/AlbumsView.svelte`, `src/lib/views/ArtistsView.svelte`.
- [ ] **Archivos faltantes: informe y re-vinculación** (M · medio). El escaneo borra pistas desaparecidas en silencio y guarda la ruta en `RemovedTrack`, que no se lee en ningún sitio; un archivo movido entra como pista nueva y pierde estadísticas y entradas de listas. Comando `get_removed_tracks`, sección "Archivos faltantes" y re-vinculación por nombre/duración/tamaño, con confirmación. Archivos: `src-tauri/src/db/indexer.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/db/schema.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`, `src/lib/types.ts`.
- [ ] **Reordenar pistas y buscar dentro de una lista** (S · medio). Las listas propias permiten agregar y quitar pero no reordenar, y el detalle no tiene búsqueda. Reutilizar el drag de la cola y `setPlaylistTracks` (con su cola de escritura por lista). Archivos: `src/lib/views/PlaylistsView.svelte`, `src/lib/stores/app.svelte.ts`, `src-tauri/src/db/playlists.rs`.
- [ ] **Vigilancia de carpetas (Desktop) y reescaneo al volver en Android** (M · medio). Solo se escanea al arrancar o a mano; los FLAC añadidos con la app abierta no aparecen hasta reescanear. El índice ya es incremental por mtime/tamaño: watcher con debounce (`notify`, solo Desktop) y rescan al volver a primer plano en Android, serializado con el lock de escaneo. Archivos: `src-tauri/Cargo.toml`, `src-tauri/src/db/indexer.rs`, `src-tauri/src/lib.rs`, `src/lib/stores/app.svelte.ts`.
- [ ] **Detección de duplicados** (M · medio). El indexado solo descarta rutas repetidas; no hay informe de la misma canción en varios formatos o carpetas. Informe bajo demanda (solo lectura) agrupando por título+artista plegados y duración ±2 s, con formato/bitrate/tamaño/ruta. No borra nada. Archivos: `src-tauri/src/db/mod.rs`, `src-tauri/src/db/indexer.rs`, `src-tauri/src/lib.rs`, `src/lib/api.ts`.
- [ ] **Portada manual por álbum/artista** (S · medio). La DB ya soporta portadas manuales (`IsManuallySet`) y el escaneo las respeta, pero no hay comando ni UI para fijarlas. Elegir imagen, copiarla a `CoverArt` y marcar la fila como manual; permitir volver a la automática. Archivos: `src-tauri/src/lib.rs`, `src-tauri/src/db/mod.rs`, `src/lib/views/AlbumsView.svelte`, `src/lib/views/ArtistsView.svelte`, `src/lib/api.ts`.

### 5.4 UX diaria

- [ ] **Persistir orden/filtros por vista y ordenar en móvil** (S · medio). El orden es estado local y `App.svelte` remonta la vista con `{#key activeSection}`, así que Canciones vuelve a título ascendente cada vez; además en ≤768 px se oculta la cabecera de tabla y Android no tiene ningún control de orden. Guardar `sortKey`/`dir` por vista y añadir un selector compacto en el hero móvil. Archivos: `src/lib/views/TracksView.svelte`, `src/lib/views/AlbumsView.svelte`, `src/lib/stores/app.svelte.ts`, `src/App.svelte`.
- [ ] **Atajos de teclado ampliados** (S · bajo). Hay Espacio, Ctrl+←/→, Shift+←/→, M, F, L, E, Ctrl+K, ? y Esc; faltan volumen (+/−), cola (Q), aleatorio/repetir (S/R) y valorar la pista actual, respetando inputs y sliders. Archivos: `src/App.svelte`, `src/lib/components/ShortcutsModal.svelte`.

### 5.5 Plataforma e integraciones

- [x] **Emparejamiento LAN persistente y auto-inicio del servidor** — ✅ Hecho (ver 3.3). Token estable, puerto preferido con fallback, auto-inicio en Desktop, pairing persistente en el cliente, permiso Android 17, escáner QR in-app, descubrimiento mDNS y protocolo v4 obligatorio. Pendiente: botón de revocación/rotación de token y TLS.
- [ ] **Scrobbling ListenBrainz (Last.fm opcional)** (M · alto). Ciacco ya cuenta plays y skips en local pero no los publica. ListenBrainz primero (token personal, sin app key), `playing_now` al empezar + listen al 50% o 4 min, cola offline deduplicada; Last.fm solo si su API key sigue abierta. No scrobblear saltos ni pistas bajo el umbral. Archivos: `src-tauri/src/integrations/scrobble.rs` (nuevo), `src-tauri/src/integrations/mod.rs`, `src-tauri/src/lib.rs`, `src/lib/views/SettingsView.svelte`.
- [ ] **No pisar las estadísticas del móvil al sincronizar** (M · medio). El snapshot del PC aplica `UPDATE` absoluto de rating/love/plays/skips/fecha, así que lo escuchado o valorado en Android se pierde. Merge defensivo en el cliente: max de plays/skips y no degradar rating/love locales, sin cambiar el protocolo unidireccional. Archivos: `src-tauri/src/sync/client.rs`, `src-tauri/src/db/mod.rs`, `src-tauri/src/sync/tests.rs`.
- [ ] **Abrir/compartir audio en Android (ACTION_VIEW/SEND)** (M · medio). En Desktop "Abrir con" funciona, pero Android desactiva `fileAssociations` y el parche del manifest no añade intent-filters: tocar un FLAC en un gestor o compartirlo no abre Ciacco. Añadir VIEW (`audio/*`, file/content) y SEND, reenviando la ruta/URI a `PendingOpenFiles`; validar extensión y permisos de `content://`. Solo compila en CI. Archivos: `scripts/patch-android-project.mjs`, `src-tauri/tauri.android.conf.json`, `src-tauri/src/lib.rs`.
- [ ] **Evitar la suspensión del sistema mientras suena música** (S · medio). No hay ninguna llamada de power management: Windows puede dormir el equipo por inactividad durante la reproducción. `ES_CONTINUOUS|ES_SYSTEM_REQUIRED` solo mientras `is_playing`, liberado al pausar (no impide apagar la pantalla). Archivos: `src-tauri/src/lib.rs`, `src-tauri/src/audio/mod.rs`, `src-tauri/Cargo.toml`.

### 5.6 Rendimiento y fiabilidad

- [ ] **Contador de underruns y prefill inicial mayor** (S · bajo). Cuando el ring se queda sin samples el callback rellena con silencio y no cuenta ni reporta nada: los glitches de Android/DAC USB/disco lento son invisibles. Contador atómico RT-safe y prefill de ~100–200 ms antes de `is_playing` (hoy se decodifica un solo paquete). Archivos: `src-tauri/src/audio/mod.rs`, `src-tauri/src/audio/ring_buffer.rs`.
- [ ] **Re-seleccionar la salida preferida al reconectar** (S · bajo). El shortcut documentado dice que si el dispositivo preferido desaparece no se vuelve a elegir al reconectar hasta reiniciar. Recordar el nombre preferido y reintentar cuando el watchdog lo vea reaparecer, sin pelear con una elección manual posterior. Archivos: `src-tauri/src/audio/mod.rs`, `src/lib/views/SettingsView.svelte`.

### Sprint inmediato recomendado

1. Rampas anti-click en play/pausa/seek (S) — defecto audible más directo con audífonos.
2. Pausa al desconectar auriculares en Desktop (S) — evita que la música siga por los altavoces.
3. Búsqueda 2.0: multi-término, campos y ver todo (M) — mayor salto de uso diario.
4. ~~Emparejamiento LAN persistente y auto-inicio del servidor~~ — ✅ Hecho; QR in-app y mDNS también (ver 3.3). Sigue Sync 2.0 fase C: auto-sync al abrir.
5. Persistir orden/filtros por vista y ordenar en móvil (S) — fricción constante y barata de quitar.

---

## Fase 6 — v4.0.0: letras locales y sync sin fricción — ✅ Publicado

Objetivo: alinear cualquier letra a la palabra dentro de la app, sin Python ni ffmpeg, y dejar la sincronización PC ↔ Android lista para usarse a diario.

- **Alineador único:** wav2vec2 large XLSR-53 español, int8 ONNX + ONNX Runtime en CPU (~380 MB). Sustituye a Vosk en todos los niveles.
- **Niveles:** Lite alinea; Turbo escribe con Whisper turbo si falta la letra; Studio usa Whisper large-v3 y pide NVIDIA de 4 GB; Smart elige solo.
- **LRC existente:** se alinea con wav2vec2 sin ejecutar reconocimiento de texto. La reparación re-alinea el mismo texto sin confiar en los tiempos del `.lrc`.
- **Sync 2.0:** token y puerto estables, auto-inicio, pairing persistente, QR in-app, descubrimiento mDNS, protocolo v4 y permisos de red local de Android 17.
- **Interfaz:** shell, onboarding, Inicio, Now Playing, barra de reproducción, biblioteca y menú de letras renovados; el acento sigue la portada.
- **Medido:** 213 s de audio alineados en ~33 s con calidad 1.0; inicios de línea a 90 ms de mediana y 370 ms p90 frente a LRCLIB.

Pendiente para 4.x: sync automático al abrir, TLS/tokens por dispositivo, revocación de token y rampas anti-click.

---

## Descartado por ahora

- **Descargas desde suscripciones de streaming (Deezer / Tidal / Qobuz streaming):** descartado dentro del binario/repositorio MIT de Ciacco por DRM, términos de servicio y riesgo legal/DMCA. La política v5 es que el core no incluye descifrado; los conectores externos de comunidad pueden vivir en repositorios aparte bajo responsabilidad del usuario (`docs/plugins.md`), y los servicios comerciales solo entran por API oficial/partner.
- **Auditoría dic-2026 — ya existe (no volver a proponer):** hot-swap de salida, ReplayGain por tags, Hi-Res/downmix 5.1/7.1, seek preciso, cola editable, mini reproductor, bandeja, teclas multimedia, Discord RPC, updater in-app, AutoEQ online/import, sync LAN v1 con transcode Opus, "Abrir con" en Desktop y el ecualizador actual.
- **Auditoría dic-2026 — descartado por bloat/riesgo:** streaming LAN bajo demanda, servidor Subsonic/OpenSubsonic, control remoto LAN, CUE sheets, radio de biblioteca, escritura de tags embebidos (riesgo de corromper FLAC), overrides de tags en SQLite, atajos globales de teclado, auto-descarga de portadas y listas inteligentes como `.m3u8` auto-generadas. **Excepción:** mDNS vuelve solo como parte de Sync 2.0 fase B (ver 3.3).
