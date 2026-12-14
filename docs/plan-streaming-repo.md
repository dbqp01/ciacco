# Plan: repo separado de streaming con plugins (`ciacco-stream`)

> [!WARNING]
> **Propuesta histórica (no normativa).** La arquitectura vigente es la de
> `docs/plugins.md`: host embebido (`boa_engine`) + `HttpPluginAdapter` para sidecars
> externos en repositorios aparte. Un daemon `streamd` puede existir como sidecar
> opcional, pero no sustituye ni es requisito del host de plugins de Ciacco.

Fecha: 2026-12-13  
Estado: propuesta de arquitectura, sin código  
Relacionado: `docs/plan-plugins.md`, `docs/mejoras-ciacco-desde-sonora.md`, `ROADMAP.md:264-268`

---

## 0. Decisión

Crear un repositorio independiente, `ciacco-stream` (nombre provisional), con un daemon headless llamado `streamd` que:

- conecta proveedores de música y servidores autoalojados;
- busca catálogo y resuelve metadatos;
- entrega una URL de stream (y sus cabeceras) al reproductor;
- ejecuta plugins JavaScript en sandbox;
- administra perfiles de servidores autoalojados de forma **no destructiva** (probe, escaneo, playlists, favoritos).

Ciacco **no importa código** de ese repo. Habla con `streamd` por HTTP/JSON en loopback. Así Ciacco sigue siendo 100 % local, MIT y libre de scrapers, DRM y claves de proveedores; el repo de streaming puede evolucionar, romperse o cambiar de licencia sin arrastrar al reproductor.

---

## 1. Relación con Ciacco

```
┌─────────────────────────────┐
│ Ciacco (Qt/QML, Android)    │
│ player · EQ · biblioteca    │
│ letras · Resonancia         │
└──────────────┬──────────────┘
               │ HTTP/JSON loopback + token
               ▼
┌─────────────────────────────┐
│ streamd                     │
│ providers · plugins · admin │
└───────┬──────────┬──────────┘
        │          │
   HTTP Range   keychain / archivo cifrado
        │
   Subsonic · Jellyfin · Plex · radio
```

### 1.1 Por qué un daemon y no una librería enlazada

| Ventaja | Detalle |
|---|---|
| Aislamiento de plugins | Un plugin comunitario no corre dentro del proceso de audio de Ciacco. Un cuelgue o un fallo del runtime no detiene la reproducción. |
| Separación legal | Ciacco no contiene conectores de terceros ni lógica de descifrado. El repo de streaming puede ser público, privado o tener otra licencia. |
| Headless | `streamd` puede vivir en el NAS o en un servidor de casa y ser usado por escritorio, móvil y CLI a la vez. |
| Sin ABI | El contrato es HTTP versionado; no hay que recompilar Ciacco cuando cambia un proveedor. |
| Lenguaje libre | El daemon puede seguir en Rust, pero un cliente futuro (Qt, Android, script) solo necesita JSON. |

Coste: un proceso más y un protocolo que mantener. Se mitiga con autoarranque en escritorio, un único binario y un contrato pequeño (10–12 operaciones).

### 1.2 Qué pasa con `docs/plan-plugins.md`

Ese documento describe la misma idea, pero con el host de plugins **dentro de `ciacco-core`**. Este plan la extrae:

- El trait `PluginProvider` pasa a ser `Provider` en `stream-core`.
- El manifest, el sandbox `fetch`/`storage` y el formato de paquete se conservan tal cual.
- `ciacco-core` conserva solo el cliente de `streamd`, el `HttpRangeSource` y el mapeo local de pistas remotas.
- No hay dos sistemas de plugins: Ciacco no ejecuta JS; solo consume el daemon.

`plan-plugins.md` sigue siendo útil como especificación del manifest y del sandbox; su Fase 2 (host embebido) queda sustituida por este repo.

---

## 2. Alcance

### 2.1 Dentro

- Catálogo: búsqueda, álbum, artista, playlist, favoritos.
- Resolución de stream: URL temporal + cabeceras + metadatos de calidad.
- Perfiles de servidores autoalojados: OpenSubsonic/Navidrome, Jellyfin, Plex.
- Administración no destructiva: probe de versión/capacidades, estado y disparo de escaneo, lectura/escritura de playlists y favoritos.
- Plugins instalables en runtime, con permisos visibles.
- Radio por Internet como caso base sin credenciales.
- CLI de diagnóstico (`stream-cli`) y logs redactados.

### 2.2 Fuera

- UI, reproducción, EQ, letras, biblioteca local, Resonancia.
- Descargas: Ciacco ya tiene `JobManager`; con la URL resuelta descarga él mismo. El daemon no almacena audio.
- DRM, Widevine, descifrado, extracción de claves, scraping de APIs no oficiales.
- Orquestación Docker, gestión de usuarios, borrado de biblioteca o cambios de configuración del servidor.
- Tienda central de plugins o proxy alojado por el proyecto.
- HLS/DASH en la primera fase; solo streams progresivos con HTTP Range.

---

## 3. Layout del repo

```text
ciacco-stream/
├─ Cargo.toml
├─ crates/
│  ├─ stream-core/       # modelos, trait Provider, Registry, errores
│  ├─ stream-servers/    # OpenSubsonic, Jellyfin, Plex, radio
│  ├─ stream-plugins/    # manifest, sandbox, runtime JS
│  ├─ streamd/           # daemon HTTP, config, keychain
│  └─ stream-cli/        # login, probe, search, resolve
├─ plugins/
│  └─ radio/             # plugin de referencia limpio
├─ dev/
│  └─ docker-compose.yml # Navidrome para pruebas e2e
├─ docs/
│  ├─ PROTOCOL.md
│  ├─ PLUGIN_API.md
│  └─ PRIVACY.md
└─ tests/
```

Workspace Rust 2021, licencia MIT. `streamd` usa `axum` + `tokio`; el runtime de plugins, `rquickjs` (MIT), con `boa_engine` como fallback puro Rust si la compilación con NDK o musl da fricción. Ninguna dependencia GPL.

---

## 4. Protocolo loopback

### 4.1 Transporte y autenticación

- Bind por defecto `127.0.0.1:0` (puerto efímero). El daemon escribe `streamd.json` en el directorio de datos con `{port, token, pid}` y permisos `0600`.
- Token de 32 bytes; cabecera `Authorization: Bearer <token>`. Sin token, 401.
- Sin TLS en loopback. Para LAN futura: TLS + pairing explícito; nunca `0.0.0.0` por defecto.
- JSON UTF-8. Errores uniformes:

```json
{ "error": { "code": "provider_auth_failed", "message": "Credenciales rechazadas", "retryable": false } }
```

- Versionado en la ruta: `/v1`. Campos nuevos son opcionales; los clientes ignoran los que no conocen.

### 4.2 Endpoints

| Método | Ruta | Uso |
|---|---|---|
| `GET` | `/v1/health` | Versión, uptime, estado de plugins |
| `GET` | `/v1/providers` | Proveedores y capacidades |
| `GET` | `/v1/accounts` | Perfiles configurados (secretos enmascarados) |
| `POST` | `/v1/accounts` | Crear perfil |
| `PATCH` | `/v1/accounts/{id}` | Editar perfil |
| `DELETE` | `/v1/accounts/{id}` | Borrar perfil |
| `POST` | `/v1/accounts/{id}/probe` | Validar credenciales y capacidades |
| `GET` | `/v1/search?account=&q=&type=&page=` | Buscar tracks, álbumes, artistas, playlists |
| `GET` | `/v1/items?uri=` | Álbum, playlist o track por URI |
| `GET` | `/v1/likes?account=&page=` | Favoritos |
| `POST` | `/v1/streams/resolve` | Resolver `{uri, quality}` |
| `POST` | `/v1/accounts/{id}/scan` | Disparar escaneo (requiere permiso `scan`) |
| `GET` | `/v1/accounts/{id}/scan` | Estado del escaneo |
| `POST` | `/v1/accounts/{id}/playlists/import` | Importar playlist remota |
| `GET` | `/v1/events` | Eventos NDJSON (progreso, escaneos, plugins) |

**URI canónica:** `stream://<account_id>/<kind>/<remote_id>`, por ejemplo `stream://navidrome/track/1234`. Evita colisiones con rutas locales y con el `TrackID` numérico de SQLite. Ciacco la mapea a su `plugin://` interno si hace falta.

### 4.3 Tipos mínimos

```json
{
  "uri": "stream://navidrome/track/1234",
  "kind": "track",
  "title": "Teardrop",
  "artists": ["Massive Attack"],
  "album": "Mezzanine",
  "albumArtist": "Massive Attack",
  "durationMs": 330000,
  "trackNo": 2,
  "discNo": 1,
  "year": 1998,
  "isrc": "GBAAA9800123",
  "artworkUrl": "https://...",
  "quality": ["lossless", "flac", "16/44.1"],
  "explicit": false
}
```

```json
{
  "url": "https://music.example.com/rest/stream.view?id=1234&...",
  "headers": { "Cookie": "..." },
  "mime": "audio/flac",
  "bitrate": 1411,
  "sampleRate": 44100,
  "bitsPerSample": 16,
  "expiresAt": "2026-12-13T20:00:00Z"
}
```

- El cliente usa la URL directamente con su lector HTTP Range. Así el audio no pasa dos veces por el daemon y se conserva el motor de Ciacco (EQ, gapless, crossfade, medidores).
- Si un proveedor exige `POST` o cookies que el cliente no puede reproducir, se añade en fase 2 un `proxyUrl` con Range; no en v0.
- `expiresAt` permite al cliente refrescar antes de un seek.

---

## 5. Plugins

### 5.1 Paquete

```text
<app_data>/streamd/plugins/<plugin_id>/
  manifest.json
  index.js
  assets/            # opcional
```

```json
{
  "id": "radio",
  "name": "Internet Radio",
  "version": "0.1.0",
  "apiVersion": 1,
  "entry": "index.js",
  "capabilities": ["search", "resolveStream"],
  "allowedDomains": ["*.radio-browser.info", "*.streamguys.com"],
  "configSchema": [
    { "key": "stations", "label": "Emisoras", "type": "json", "required": true }
  ]
}
```

- `capabilities`: `search`, `getAlbum`, `getPlaylist`, `listPlaylists`, `getLikes`, `resolveStream`, `auth`.
- `allowedDomains` es obligatorio y no admite `*` salvo permiso explícito `network:any` aceptado por el usuario al instalar. Se comprueba en cada petición y en cada redirección.
- Instalación desde URL HTTPS (`.zip` o `manifest.json` + `index.js`) con **SHA-256 obligatorio**. Sin tienda central. El daemon verifica tamaño, estructura, ausencia de symlinks y `zip-slip` antes de mover a su carpeta final de forma atómica.
- Firma Ed25519 opcional: si el manifest trae `publisher` y `publicKey`, se verifica; si no, se muestra "sin firma" y se instala solo con confirmación.

### 5.2 API JS

```js
export default {
  async search(ctx, { query, kind, page }) {},
  async getAlbum(ctx, { uri }) {},
  async getPlaylist(ctx, { uri }) {},
  async listPlaylists(ctx, { page }) {},
  async getLikes(ctx, { page }) {},
  async resolveStream(ctx, { uri, quality }) {}
};
```

`ctx` expone solo lo necesario:

- `ctx.account.config`: configuración no secreta.
- `ctx.account.secret(key)`: secreto descifrado en memoria, nunca serializado ni logueado.
- `ctx.http.fetch(url, opts)`: allowlist, timeout 15 s, cuerpo máximo 10 MB, redirecciones máx. 3.
- `ctx.storage.get/set/delete`: 1 MB por plugin, aislado.
- `ctx.crypto.md5/sha256/base64`: hashes estándar para autenticación (Subsonic, etc.).
- `ctx.log(level, msg)`: prefijo `[plugin:<id>]`, con redacción.

Sin sistema de archivos, procesos, variables de entorno ni sockets crudos. Límites: 64 MB de memoria, 5 s de CPU por llamada, 4 fetch concurrentes, interrupción por timeout.

### 5.3 Ciclo de vida

- Instalar → validar → `disabled` hasta configurar.
- Activar → probe opcional → visible en `/v1/providers`.
- Actualizar solo de forma explícita; sin auto-update.
- Desinstalar borra plugin y su `storage`, previa confirmación.
- Un plugin que falle 3 probes seguidos se marca `degraded` y no bloquea a los demás.

---

## 6. Conectores integrados

Los conectores limpios viven en Rust dentro de `stream-servers`, no en plugins, para tener tests, tipado y rendimiento. Los plugins son para lo que la comunidad quiera añadir sin tocar el repo.

| Proveedor | Auth | Catálogo | Stream | Admin |
|---|---|---|---|---|
| OpenSubsonic / Navidrome | `u` + `t=md5(password+salt)` + `s` | `search3`, `getAlbum`, `getPlaylists` | `stream.view` | `startScan`, `getScanStatus`, playlists, `star` |
| Jellyfin | API key o token de usuario | `/Items`, `/Artists`, `/Playlists` | `/Audio/{id}/universal` | `Library/Refresh`, playlists, favoritos |
| Plex | `X-Plex-Token` | `/library/sections`, `/library/metadata` | URL de parte + token | refresh de sección, playlists |
| Radio | ninguna | lista local de emisoras | URL directa | — |

Los endpoints exactos se confirman contra la versión del servidor en el `probe`; no se asumen. El `probe` guarda `serverVersion` y `capabilities` para que la UI oculte lo que no exista.

---

## 7. Administración de servidores autoalojados

Tres niveles de permiso por perfil, elegidos al configurarlo:

1. **`read`** (por defecto): catálogo, stream, playlists y favoritos.
2. **`scan`**: además, disparar escaneo y consultar su estado. Se exige `confirm: true`, se limita a 1 escaneo cada 10 minutos por perfil y se avisa de que puede tardar.
3. **`playlists:write`**: crear/editar playlists y marcar favoritos.

Nunca se implementa: borrar biblioteca, borrar usuarios, cambiar configuración del servidor, ejecutar comandos ni tocar el sistema de archivos del servidor. "Administrar" aquí significa **operar la cuenta y la biblioteca**, no administrar el host.

Para escritorio, la UI de Ciacco puede ofrecer "Escanear biblioteca" y "Estado del escaneo" sin salir del reproductor. Para el NAS, `stream-cli` permite lo mismo por SSH.

---

## 8. Secretos y seguridad

- Credenciales en el llavero del sistema (`keyring`): Windows Credential Manager, macOS Keychain, Secret Service en Linux. En headless sin llavero: archivo cifrado con clave derivada de una passphrase, permisos `0600`, o `STREAMD_MASTER_KEY` para contenedores.
- `GET /v1/accounts` nunca devuelve secretos; solo `hasSecret: true`.
- Logs con `redact()`: rutas de usuario, query strings y cabeceras `Authorization`/`Cookie` fuera.
- SSRF: se bloquean `169.254.169.254`, rangos link-local y loopback salvo que el perfil sea explícitamente local; cada redirección se revalida.
- TLS verificado. Certificado autofirmado solo con opt-in por perfil y huella SHA-256 mostrada.
- Token del daemon rotable; `streamd.json` con ACL restringida.
- Sin telemetría. `PRIVACY.md` detalla exactamente qué sale por red.

---

## 9. Legal: Deezer y Tidal

La arquitectura soporta tres posturas; solo una es publicable:

1. **Repo público MIT con conectores limpios** (recomendado): OpenSubsonic, Jellyfin, Plex y radio. Deezer/Tidal solo si existe acuerdo de partner y claves oficiales. Es la única opción compatible con un repo público y con `ROADMAP.md:266`.
2. **Repo privado para uso personal** con proveedores no oficiales: posible técnicamente, pero sigue violando términos de servicio y no se puede distribuir, documentar ni enlazar desde el repo público.
3. **API oficial de partner**: Deezer y Tidal tienen programas de integración; requieren solicitud, credenciales y condiciones. Si se aprueban, el conector entra como built-in con sus claves fuera del repo.

Lo que **no** debe entrar en el repo público: cookies `arl`, extracción de secretos del reproductor web, descifrado Blowfish/AES de bloques, Widevine, endpoints internos, ingeniería inversa o instrucciones para replicarla. Un sistema de plugins genérico no exime de esa responsabilidad: el proyecto no aloja, documenta ni promociona plugins que descifren DRM.

Recomendación: empezar por los conectores limpios. Si más adelante se consigue acceso oficial, se añade Deezer/Tidal sin cambiar el contrato. Si no, el usuario que quiera algo no oficial lo mantiene fuera del repo, bajo su criterio y su riesgo.

---

## 10. Fases

| Fase | Entrega | Criterio de cierre |
|---|---|---|
| 0 | Scaffold, `PROTOCOL.md`, `/v1/health`, token, `stream-cli`, CI Windows+Linux | `stream-cli health` y tests de contrato |
| 1 | OpenSubsonic + Jellyfin + Plex + radio; perfiles, probe, búsqueda, álbum, stream; scan y playlists | e2e contra Navidrome en Docker; mocks para Jellyfin/Plex |
| 2 | Runtime de plugins, manifest, sandbox, instalación por URL con checksum, plugin `radio` | Plugin malicioso de prueba falla cerrado; allowlist y timeouts verificados |
| 3 | Integración Ciacco: cliente `streamd`, `HttpRangeSource`, `stream://` en cola, superficies de UI | Reproducir un FLAC de Navidrome con EQ y gapless en Ciacco |
| 4 | Opcional: proxy Range, conectores oficiales, cliente Android, descargas delegadas | Solo si hay demanda o acuerdo |

No se pone fecha: cada fase se cierra con tests y un e2e reproducible.

---

## 11. Integración con Ciacco (lado Ciacco)

Cambios mínimos, alineados con `docs/plan-plugins.md`:

| Archivo | Cambio |
|---|---|
| `crates/ciacco-core/src/contracts.rs` | `AppPaths::streamd_config()` y soporte de `stream://` en la cola. |
| `crates/ciacco-core/src/audio/decoder.rs` | `HttpRangeSource` + `SymphoniaDecoder::open_source(...)`; reutiliza el motor actual. |
| `crates/ciacco-core/src/streamd/` *(nuevo)* | Cliente HTTP: health, search, item, resolve, scan. Sin lógica de proveedores. |
| `crates/ciacco-core/src/player/mod.rs` | Si `QueueItem.path` es `stream://`, resolver antes de abrir; cachear metadatos. |
| `crates/ciacco-core/src/db/schema.rs` | Solo un mapa `stream_uri → local_track_id` para descargas/importaciones; no duplicar el catálogo. |
| `crates/desktop-ffi` / `crates/android-ffi` | Exponer estado y búsqueda cuando la UI lo pida. |
| `cli` / `agent_api` | `ciacco stream health|search|resolve` para probar sin UI. |

Autoarranque: en escritorio, el shell Qt lanza `streamd` si está configurado y lo reinicia si muere. En Android, se conecta a un `streamd` de la LAN o se queda sin streaming hasta que exista un runtime móvil. En NAS, el usuario lo ejecuta como servicio.

---

## 12. Pruebas

- Unitarias: parseo de manifest y URI, firma de auth, redacción de logs, límites del sandbox.
- Integración: `wiremock` para Subsonic/Jellyfin/Plex; Range `bytes=`, `EOF`, cabeceras, expiración y refresh.
- Contrato: fixtures JSON dorados de `/v1`; un test falla si cambia un campo sin subir versión.
- Seguridad: plugin de prueba que intenta `fs`, `process`, dominio no permitido, bucle infinito y respuesta de 100 MB; debe fallar cerrado.
- e2e: `dev/docker-compose.yml` con Navidrome y una biblioteca FLAC pequeña; opcional Jellyfin/Plex.
- CI: `cargo fmt --check`, `clippy -D warnings`, `test`; sin red ni credenciales reales.

---

## 13. Riesgos

| Riesgo | Mitigación |
|---|---|
| Deriva de APIs de servidores | `probe` con versión + tests de contrato; adaptadores aislados. |
| Plugin comunitario malicioso | Instalación es una decisión de confianza; permisos visibles, checksum, sandbox y límites. |
| Presión legal por Deezer/Tidal | Conectores limpios en público; no oficial solo privado y fuera del repo. |
| Ciclo de vida del daemon | `health`, reinicio con backoff, puerto/token atómicos, logs. |
| Llavero no disponible en NAS | Archivo cifrado con passphrase o variable de entorno; documento claro. |
| Scope creep a servidor multimedia | Admin solo lectura/escaneo/playlists; nada de usuarios, borrados ni Docker. |
| Duplicar estado entre Ciacco y `streamd` | Ciacco cachea solo el mapeo local; el catálogo vive en el daemon. |

---

## 14. Decisiones abiertas

1. **Visibilidad del repo:** público con conectores limpios (recomendado) o privado para uso personal.
2. **Nombre:** `ciacco-stream` / `streamd` es provisional.
3. **Empaquetado:** ¿Ciacco incluye el binario y lo autoarranca en escritorio, o se instala aparte?
4. **Runtime:** `rquickjs` (recomendado) o `wasmi`/`boa_engine` si se quiere evitar C.
5. **Primer conector:** OpenSubsonic/Navidrome (recomendado por FLAC y simplicidad) o Jellyfin.

Valores por defecto propuestos: repo público MIT, `ciacco-stream`, binario incluido en escritorio y externo en NAS, `rquickjs`, OpenSubsonic primero.
