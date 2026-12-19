# Plugins, conectores y frontera de licencias

Estado: 2026-12-18. Resumen operativo del sistema de plugins v5. La especificación
detallada del host embebido está en `docs/plan-plugins.md`; `docs/plan-streaming-repo.md`
es una propuesta histórica y no la arquitectura vigente.

## Objetivo

Que Ciacco pueda buscar, reproducir y descargar desde catálogos que no quiere
mantener dentro del repositorio MIT, sin arrastrar licencias copyleft ni lógica de
terceros al binario principal. La decisión de negocio es:

- **Ciacco (`ciacco-core`, desktop, Android, CLI):** MIT, sin código de proveedores
  concretos, sin scrapers, sin claves, sin DRM ni descifrado.
- **Conectores de comunidad o no oficiales:** viven en repositorios aparte, con su
  licencia, su mantenimiento y su binario o JS. El usuario los instala y los activa
  explícitamente.
- **Cuidado legal:** separar procesos y repositorios aísla el **copyleft**, no los
  términos de servicio del proveedor ni DMCA por eludir DRM. El binario solo
  empaqueta conectores limpios; el catálogo público comunitario lista conectores
  verificados de repositorios externos y no los incluye en el binario.

## Tres niveles

| Nivel | Qué es | Dónde corre | Cuándo usarlo |
|---|---|---|---|
| **1. Servidores propios y radio** | OpenSubsonic/Navidrome, Jellyfin, Plex, radio por Internet | Integrado en el core o conector oficial limpio | Protocolos documentados, sin DRM, alta calidad y usuario técnico |
| **2. Plugin JS sandboxed** | Un `manifest.json` + `index.js` con `ciacco.http.fetch/storage` limitados | `boa_engine` dentro del proceso, aislado por permisos | APIs ligeras por HTTP, conectores comunitarios pequeños |
| **3. Sidecar HTTP** | Proceso separado que expone `/v1/*` en loopback/LAN | Proceso y repo propios; puede ser GPL-3.0 | Cuando hace falta un crate nativo (`rustypipe`/`ytmusic-rs`) o una herramienta externa (`yt-dlp`) |

El sidecar puede estar en Rust, Python, Node o cualquier lenguaje. Ciacco solo conoce
el contrato JSON, el manifiesto y la URL base. Los conectores externos no se
distribuyen con el reproductor.

## Contrato común

Cada plugin instalado vive en `<app_data>/plugins/<plugin_id>/` con `manifest.json` y,
si es JS, `index.js`.

Campos relevantes del manifiesto:

- `id`, `name`, `version`, `apiVersion` (1), `runtime` (`js` | `http`),
  `entry` (JS) o `endpoint` (HTTP).
- `capabilities`: permisos reales, no solo informativos. El host rechaza la operación
  antes de ejecutar el proveedor si falta el permiso.
  - `home`: publicar estantes de inicio (`PluginHomeFeed`) que Home integra como
    música nativa. No concede `stream` para reproducir ni `search` para abrir
    colecciones; las tarjetas sin permiso son informativas. El resumen admite
    hasta 16 estantes con 48 ítems cada uno. Para las carátulas declara el dominio
    de imágenes en `allowedDomains` o usa el mismo origen de loopback declarado
    y autorizado. El cliente de imágenes no recibe el token del adaptador. Cada
    estante puede declarar `library: true` (biblioteca del usuario) o `false`
    (solo descubrimiento); las vistas de biblioteca agregan únicamente estantes
    que no sean `false`, de modo que los proveedores antiguos sin el campo
    conservan su comportamiento.
  - `health`: consultar el estado del proveedor sólo al abrir o actualizar su
    catálogo. No prueba que una pista se pueda reproducir. Sin este permiso se
    muestra únicamente el resultado de la última carga del catálogo.
  - `search`: buscar catálogo.
  - `lyrics`: leer la letra de un ID de pista. El host no invoca la IA ni busca
    por título cuando la letra no está disponible. No guarda letras de fuentes
    en la biblioteca ni habilita Studio para una pista remota.
  - `stream`: resolver una pista para escuchar.
  - `download`: descargar una copia local (usa `resolveStream`, no concede streaming).
  - `import_playlists`, `import_likes`, `import_subscriptions`: importar listas,
    favoritos o artistas seguidos y sus novedades.
  - `auth`: permite descubrir una credencial de sidecar local vinculada al origen;
    no concede las operaciones anteriores.
- `allowedDomains` + `allowLocalhost`: allowlist de red; se comprueba en cada
  petición y en destinos resueltos.
- `sessionOnly` (opcional, por defecto falso): plugin que nunca descarga, importa,
  guarda filas en SQLite ni URLs; el audio vive en memoria. El JS ve
  `ciacco.sessionOnly === true` y debe comprobarlo.
- `lossless` (opcional, por defecto falso): declara que el proveedor puede entregar
  audio sin pérdida. Al reproducir o precargar una pista de ese plugin, Ciacco pide
  `quality: "lossless"` a `resolveStream`; la calidad real sigue viajando en `mime`
  y `bitrate`, y un ítem con `lossless: false` no se presenta como lossless.
- `defaultEnabled` (opcional, por defecto `true`): con `false` el plugin se instala
  desactivado hasta que el usuario lo active. Guardar su configuración no lo activa y
  el host rechaza sus operaciones mientras siga apagado. Los plugins `sessionOnly`
  se instalan **siempre apagadas**: aceptar las condiciones de instalación no las
  activa. El catálogo puede declarar `sessionOnly` en `registry.json`; al instalar
  manda el manifiesto del paquete. Las actualizaciones conservan la elección del
  usuario salvo cambios de capacidades, dominios, acceso local, endpoint, runtime,
  alcance de sesión o claves secretas. Ante esos cambios se debe volver a activar.
- `configSchema`: campos de configuración con `key`, `label`, `type`, `required`,
  `secret`.
- `accountRequirements` (opcional): texto revisado para mostrar antes de instalar
  (`catalog`, `audio`, `lossless`, `import`). Declara cuenta, plan y límites reales;
  no concede permisos ni se interpreta como autorización.

Operaciones del proveedor (todas opcionales según permisos):

| Operación | Contrato HTTP del sidecar |
|---|---|
| `getHome()` | `GET /v1/home` → `{ shelves: [{ id, title, subtitle?, library?, items: [...] }] }` (requiere `home`; los ítems reutilizan el contrato de búsqueda; `library` separa biblioteca guardada de descubrimiento) |
| `getHealth()` | `GET /v1/health` → `{ status: "ok" \| "degraded" }` (requiere `health`) |
| `search(query, kind, page)` | `GET /v1/search?q=&kind=&page=`; `kind` = `track`, `album`, `artist` o `playlist`; los sidecars HTTP con `home` reciben además `all` para devolver los cuatro tipos en una sola consulta, con reintento del host a `track` si `all` falla |
| `resolveStream(remoteId, quality)` | `POST /v1/streams/resolve` con `{ remoteId, quality }` → `{ url, headers?, mime?, bitrate?, loudnessDb?, durationMs?, source?, expiresAt? }`; `quality` es `"lossless"` si el manifiesto lo declara. `loudnessDb` es la atenuación de normalización del proveedor: solo se aplica al reproducir, nunca a los bytes descargados. `durationMs` completa la cola y el sidecar cuando el metadato del ítem no trae duración. `source` etiqueta en Now Playing el audio alterno real, por ejemplo una coincidencia de YouTube Music. |
| `getAlbum(remoteId)` | `GET /v1/albums/{id}` |
| `getPlaylist(remoteId)` | `GET /v1/playlists/{id}` |
| `getArtist(remoteId)` | `GET /v1/artists/{id}` → `{ artist, description?, tracks, albums, playlists, similarArtists?, radioId? }` |
| `getRadio(kind, remoteId, page)` | `GET /v1/radio/{kind}/{id}?page=` → `{ tracks, nextPage? }`; `kind` = `track`, `artist` o `playlist` |
| `getRelated(remoteId)` | `GET /v1/related/{id}` → `{ tracks, otherVersions, albums, artists, playlists }` |
| `getLyrics(remoteId)` | `GET /v1/lyrics/{id}` → `{ remoteId?, body?, lrc?, footer? }` (requiere `lyrics`) |
| `listUserPlaylists(page)` | `GET /v1/user/playlists?page=` |
| `getLikes(page)` | `GET /v1/user/likes?page=` |
| `getSubscriptions(page)` | `GET /v1/user/subscriptions?page=` → `{ artists, tracks, nextPage? }` |

Un ítem de búsqueda `kind: "artist"` es `{ remoteId, name, artworkUrl?, subscriberCount? }`.
Si el proveedor no puede leer todas las páginas de una playlist, devuelve las pistas
que sí obtuvo con `incomplete: true` y el detalle de la lista lo indica.
En Buscar, los archivos locales aparecen al escribir, ordenados por coincidencia
exacta, prefijo, palabra y contenido, sin distinguir diacríticos. Tras 260 ms de
pausa, «Todo» consulta automáticamente los catálogos activos sin pulsar Enter y
funciona también con la biblioteca vacía. Las coincidencias locales se muestran
primero y los resultados en línea debajo, unificados en canciones, álbumes,
artistas y listas. Una pista remota que coincide con una local se marca «En tu
biblioteca» y al reproducirla usa el archivo local. Los chips de origen filtran
la vista sin repetir la consulta; los filtros locales `artist:`, `album:`,
`genre:` y los comandos no salen de Ciacco. Cada resultado en línea conserva su
proveedor y no añade archivos a la biblioteca. Las respuestas de consultas
anteriores se descartan, las consultas idénticas en curso se deduplican y las
completas se cachean 5 minutos (48 entradas); la paginación `nextPage` sólo se
usa a petición.
Los detalles de colecciones, la radio de un artista y el contenido relacionado
usan `search`. Volver desde un detalle abierto en Inicio recupera su estante.
Explorar un catálogo con Inicio no envía consultas vacías; los plugins que sólo
ofrecen búsqueda, como Radio, conservan ese listado al abrirlas explícitamente.

La importación conserva las pistas disponibles y avisa si no obtuvo todas.
El host importa todas las páginas de «Me gusta» en escritorio y Android; la CLI
y la API de agentes mantienen paginación explícita.

Las pistas remotas usan URI `plugin://<plugin_id>/<remote_id>`. El audio resuelto
entra por `HttpRangeSource` y el mismo motor Symphonia/DSP que un archivo local;
no hay un segundo pipeline de audio. Los sidecars HTTP directos en loopback usan
un cliente sin proxy con timeout de 30 s (15 s para destinos remotos), suficiente
para resolver el proxy de audio sin cortar la reproducción. Tras confirmar una
pista, el reproductor calienta en segundo plano la siguiente pista remota de la
cola pidiendo su primer bloque Range de 64 KiB, aunque el gapless esté
desactivado; la precarga no cambia la pista actual ni la cola. «Reproducir pista» sustituye la cola por
esa pista; «Reproducir lista» prepara primero la pista elegida y recién entonces
sustituye la cola. La selección fallida no interrumpe lo que ya sonaba ni carga
un archivo local en la biblioteca. Si una fila remota falla al avanzar, las
filas no se reordenan ni se eliminan: se puede reintentar, elegir otra o
continuar con la siguiente fila inmediata si es local. Siguiente prepara una
fila remota de forma asíncrona; volver a pulsar Siguiente, parar o cambiar de
pista descarta la transición pendiente. El seek sólo funciona
cuando el medio y el servidor autorizan acceso por rangos. El `bitrate` y `mime` reales de la fuente
resuelta viajan en `PlayerSnapshot.streamBitrate`/`streamMime`; Now Playing muestra
ese formato y el nombre de la fuente junto a la pista remota. La búsqueda del
escritorio permite alternar `Pistas`, `Álbumes`, `Artistas` y `Playlists`; álbum,
playlist, artista, radio y relacionados abren vistas de detalle con navegación hacia
atrás. El artista muestra descripción, pistas, álbumes, playlists, artistas similares
y radio. En Now Playing, las pistas remotas muestran la letra de la fuente (texto sin
sincronizar, sin acciones de alineación local) y ofrecen Radio de esta pista,
Contenido relacionado y Buscar artista en la fuente.

No existe una operación de escritura remota de «Me gusta», suscripciones ni playlists:
la importación solo lee datos y crea listas locales o marca coincidencias. Marcar
favoritos en Ciacco nunca escribe en el proveedor. Las suscripciones se guardan como
una playlist local `Suscripciones` con las pistas de novedades deduplicadas; los
artistas seguidos se exponen para explorar en Inicio y se cuentan en el reporte. La
  radio del proveedor se identifica como radio generada por el plugin y nunca como
biblioteca local; las letras externas no entran a la caché de alineación local.

- `description`, `author`, `license`, `homepage` (opcionales): metadatos que la UI de
  Plugins muestra en cada tarjeta (licencia, autor, enlaces legales).
- El catálogo del binario incluye solamente `internet-radio`, que se instala sin red
  con `install_bundled`. Los plugins incluidos que usen `sessionOnly` requieren consentimiento explícito.
- Instalación local desde carpeta o `.zip` (`install_from_path`) además de URL/SHA-256.

## Seguridad y sesión

- Instalación por URL o ZIP con SHA-256 cuando el catálogo lo provee; el índice se
  cachea con TTL/ETag y puede usarse sin red.
- Secretos de configuración redactados en logs y salidas; `sessionOnly` no tiene
  storage persistente ni logs de payload.
- Errores de un plugin `sessionOnly` solo traducen los códigos cerrados
  `rate_limited`, `temporarily_unavailable`, `not_available` y `restricted`; el resto
  es un mensaje genérico para no filtrar datos del proveedor.
- La descarga de una pista de plugin pasa por `JobManager`, escritura atómica
  `.part`, etiquetado/portada con `lofty` e indexado en la biblioteca.
- **Autenticación del sidecar:** `token` o `bearerToken` configurados explícitamente
  prevalecen. Para descubrimiento opcional, hacen falta `auth`, `allowLocalhost` y
  `endpoint` de loopback literal (`127.0.0.1` o `[::1]` con esquema y puerto
  explícitos). El sidecar puede crear `<directorio>/<id>/sidecar.json` con
  `pluginId`, `origin` y `token`. El identificador y el origen deben coincidir
  exactamente con el manifiesto y la URL en uso; no se siguen redirecciones.
  En Windows el perfil normal usa `%APPDATA%\Ciacco\plugins` (el mismo
  `<app_data>/plugins` del perfil); en otros sistemas, `$XDG_DATA_HOME/ciacco/plugins`
  o `~/.local/share/ciacco/plugins`, o el `<app_data>/plugins` del perfil. Se puede
  sobrescribir con `CIACCO_PLUGIN_TOKEN_DIR`. Los antiguos archivos `token` sin
  vínculo de origen no se abren ni se migran: usa configuración explícita o
  actualiza el sidecar. Nunca incluyas credenciales en una URL ni en el catálogo.

## Qué existe hoy

- Host embebido y adaptador HTTP en `crates/ciacco-core/src/plugins/`; pruebas en
  `plugins/tests.rs`.
- Plugins de referencia en `plugins/`:
  - `internet-radio`: limpio, MIT, `search` + `stream`, usado por el smoke de Qt.
  - `audius`: piloto histórico, fuera del binario y del catálogo incluido. No se
    desinstala si ya está presente. Su identificador conserva la política
    `sessionOnly` para no restaurar referencias antiguas.
  - Fuera de este checkout, en repositorios comunitarios separados:
    `ciacco-deezer` (ARL, `BF_CBC_STRIPE`), `ciacco-tidal` (OAuth device y
    manifests BTS/DASH), `ciacco-qobuz` (token de usuario y firma MD5),
    `ciacco-spotify` 0.1.1 (OAuth PKCE para biblioteca Free/Premium y audio
    completo Free mediante coincidencia estricta en YouTube Music) y
    `ciacco-apple-music` 0.4.1 (catálogo público, audio invitado por
    coincidencia estricta en YouTube Music, audio nativo ALAC/FLAC e
    importación de biblioteca mediante AMDL externo con login Apple ID/2FA en
    navegador, sin previews). Todos hablan `/v1/*`
    por loopback, declaran `defaultEnabled: false` y no enlazan código de
    proveedor en `ciacco-core`. El kit común `ciacco-provider-kit` concentra
    login por navegador, HTTP, `Range`, emparejamiento estricto y el arranque
    perezoso del bridge de YouTube.

| Proveedor externo | Cuenta para catálogo | Cuenta/plan para audio completo | Límite real de esta iteración |
|---|---|---|---|
| YouTube Music Bridge 0.5.4 | No; Google opcional para biblioteca | No | Opus/AAC; no lossless |
| Deezer 0.1.0 | No | Cuenta Deezer; Free = MP3 128, pago HQ/Premium = 320/FLAC según país | Sesión por navegador; ARL manual solo como respaldo |
| TIDAL 0.1.0 | No | Suscripción activa; HiFi/Plus o equivalente para FLAC | OAuth device; importación de biblioteca no incluida |
| Qobuz 0.1.0 | Invitado cuando las credenciales públicas responden | Suscripción activa; Studio/Sublime o equivalente para FLAC | Rechaza muestras de 30 s; no las presenta como pistas completas |
| Spotify 0.1.1 | No con Client ID + Secret | Cuenta Free o Premium para biblioteca; audio completo Free mediante coincidencia en YouTube Music | Auth OAuth PKCE; FLAC nativo Premium con librespot pendiente |
| Apple Music 0.4.1 | No | Invitado: coincidencia completa en YouTube Music. Nativo e importación: Apple Music con suscripción activa | AMDL externo AGPL descarga ALAC/FLAC en segundo plano e importa Favoritos, playlists y artistas; el primer intento puede caer a YouTube si tarda más de 10 s |

La UI muestra `accountRequirements` de forma estructurada antes de instalar y en
**Configurar**. Apple declara `auth` para descubrir la credencial local del
sidecar y usa el navegador para el login de AMDL; si el binario AMDL falta, el
estado se presenta como `guest` y no inventa una cuenta.
- UI escritorio:
  - **Plugins** (`desktop/qml/views/SourcesView.qml`, ruta lateral `sources`): hub
    único para Internet Radio y los plugins instalados, con estado, permisos,
    licencia, activar/desactivar,
    configuración, buscar, importar playlists/Me gustos/suscripciones y desinstalar con
    confirmación armada.
  - **Avanzado** dentro de Plugins: instalar `.zip` local, URL + SHA-256 y registros
    comunitarios con catálogo cacheado.
  - Ajustes → Integraciones apunta a Plugins, donde se gestionan los proveedores.
    La barra lateral no separa un destino de streaming para cada origen.
  - **Inicio:** combina la biblioteca local con los estantes de los plugins
    activos que declaran `home`. Cada proveedor responde por separado: si uno
    falla puedes reintentarlo sin perder tus archivos ni los demás estantes.
    Las pistas usan la cola nativa y los álbumes, artistas y listas abren su
    ficha en Ciacco. Las vistas de biblioteca agregan solo los estantes marcados
    como biblioteca del usuario; el descubrimiento permanece en Inicio y no se
    mezcla con álbumes, artistas, listas ni canciones guardadas.
  - **Onboarding:** «Comenzar → Conexiones → Gestionar plugins y repositorios»
    o «Ajustar a mano → Plugins → Repositorios avanzados» abren el catálogo.
    Muestra tarjetas dinámicas de los plugins incluidos y los registros configurados
    (`pluginRegistries`); permite añadir/quitar URLs `registry.json`, actualizar,
    instalar y activar plugins sin hardcodear proveedores. El resumen enlaza a
    Plugins y muestra los plugins activos.
  - **Recordatorio en Inicio:** si no hay plugins activos, Inicio muestra una vez
    cada siete días un aviso descartable con **Ver plugins**. La marca se guarda
    en `pluginNudgeLastShownMs`; pulsar **Ahora no** reinicia el intervalo. La
    portada vacía ofrece siempre **Explorar plugins** junto a la carpeta local.
- CLI: `ciacco plugin list|marketplace|install|install-catalogue|connect|disconnect|uninstall|search|resolve|download|import-playlist|import-likes|import-subscriptions`. `install-catalogue <id> --connect` instala el paquete verificado y arranca su servicio gestionado en un solo paso.
- Esquema SQLite: `PluginState` y `PluginTrackMap`.

## Catálogo de repositorios

En **Plugins → Descubrir plugins** aparece el catálogo público de Ciacco sin
pegar enlaces. Se lee al entrar, no al arrancar Ciacco ni al abrir **Instaladas**.
El control **Consultar el catálogo en línea** desactiva las consultas y la
instalación desde el catálogo; si existe una copia local, sigue visible. No
cambia la configuración de radio, letras ni otros servicios.

**Avanzado** admite otros repositorios GitHub o un enlace directo al índice.
Para una raíz GitHub se lee `registry.json` mediante la
[API de contenidos](https://docs.github.com/en/rest/repos/contents#get-repository-content),
sin `ref`, de modo que GitHub elige la rama por defecto. Usa la URL directa
del JSON para otra rama, no una vista `blob`. Se hace como máximo una
comprobación automática por origen cada 20 minutos y **Actualizar catálogo**
permite repetirla. Añadir consulta sólo el repositorio añadido; quitarlo no
consulta a los demás. El catálogo automático no se añade a la lista manual.

La tarjeta muestra versión, funciones, permisos de red y si el plugin
necesita un servicio externo. **Instalar** descarga el ZIP (HTTPS directo, sin
credenciales ni redirecciones), verifica su SHA-256 y comprueba que ID, versión,
runtime y permisos coincidan con el manifiesto. Los plugins normales se instalan
con un solo clic. Los de `sessionOnly` o con servicio gestionado muestran un
consentimiento en línea en la propia tarjeta antes de habilitar el botón.
Se mantienen los límites del instalador para el paquete y su extracción.
Instalar no inicia sesión ni arranca servicios: el plugin permanece desactivado
hasta la acción del usuario. Los servicios gestionados usan **Instalar y conectar**
después del consentimiento en línea.
En **Instaladas** se puede activar, desactivar o desinstalar. En desarrollo
puedes usar HTTP de loopback literal para el índice y el ZIP.

Un índice ausente o inaccesible no oculta los datos de una copia previa.
El catálogo es anónimo: no se usan cuentas, cookies ni tokens. Si la versión
del catálogo difiere de la instalada, la ficha muestra ambas; no se sustituye
una instalación existente ni se actualizan plugins automáticamente.
En el onboarding de servicios de streaming, **Actualizar y conectar** pide
consentimiento explícito, descarga y verifica la versión publicada y reinicia
el servicio conservando configuración y sesión; nunca actualiza en segundo plano.
En **Plugins → Instaladas**, el botón **Buscar actualizaciones** consulta el catálogo solo
cuando el usuario lo pide y, si hay una versión nueva, la tarjeta muestra
`Catálogo vX.Y.Z` y **Actualizar a vX.Y.Z**. Para servicios gestionados exige
marcar el consentimiento antes de descargar los artefactos, verificar su SHA-256,
detener la versión anterior y arrancar la nueva con el mismo directorio `data`
(configuración, cookies y caché se conservan).

## UX objetivo para que sea intuitivo

1. **Un solo lugar “Plugins”** en la barra lateral que reúna radio, servidores
   propios y conectores de comunidad, con acceso directo desde Ajustes.
2. **Catálogo descentralizado:** un repo de índice estático (`registry.json`, MIT) y
   conectores en repos/releases aparte. Cada tarjeta muestra licencia, repositorio,
   capacidades, versión, requisitos y si es verificado o comunitario.
3. **Instalación guiada:** JS = un clic con SHA-256; sidecar = descarga separada de
   su release con consentimiento explícito, instalación, arranque y health check.
   El instalador oficial de Ciacco no debe incluir binarios GPL de terceros.
4. **Estado del sidecar visible:** “Conectado / No iniciado / Error” con botón
   Iniciar, arranque automático opcional y actualización del propio sidecar.
5. **Configuración por fuente:** formularios concretos (URL + usuario/clave para
   Navidrome/Jellyfin; login o cookies para conectores comunitarios) en lugar de pedir
   JSON crudo.
6. **Descargas separadas:** lo de servidores propios va a la biblioteca local; lo de
   conectores comunitarios puede ir a una caché/offline gestionada con origen visible,
   sin mezclarse silenciosamente con la música local.

## Orden recomendado

1. Conectores limpios de servidores propios (primero OpenSubsonic/Navidrome; después
   Jellyfin/Plex) y radio.
2. Convertir `ciacco-ytm-bridge` en el ejemplo canónico de sidecar separado: repo con
   git, releases en GitHub (no binarios en el código), token/puerto dinámico y
   contrato probado con la CLI.
3. Repo de catálogo/índice + flujo “Plugins” + instalador de sidecars.
4. Conectores adicionales solo por API oficial/partner o desde repos comunitarios
   separados; nunca descifrado de DRM en el proyecto oficial.

## Documentos relacionados

- `docs/plan-plugins.md`: especificación detallada del host JS, manifiesto y permisos.
- `docs/plan-streaming-repo.md`: antecedente histórico del daemon `streamd`.
- `docs/checklist-producto-1.0.md`: estado verificado de producto.
- `docs/verificacion-v5.md`: cómo probar plugins y el smoke de radio.

### Servicio gestionado: resolución del ejecutable y reparación

El nombre de `service.executable` debe coincidir con un archivo de
`service.artifacts`, también cuando es un nombre simple sin carpeta. El
lanzador abre el archivo por ruta absoluta dentro de la versión gestionada
y verifica de nuevo su SHA-256 antes de iniciar. No busca el nombre en el
directorio de trabajo ni en PATH. La validación no inicia el proceso, no
modifica los límites de red ni cambia su Job Object.

El instalador limita cada artefacto a 128 MiB y el conjunto a 256 MiB. Los
sidecars Bun actuales rondan 96 MiB; el margen cubre además los ayudantes
`ciacco-ytm-bridge.exe`, `yt-dlp.exe` y, para Apple, `amdl.exe` (≈34 MiB), que
se instalan en la misma versión gestionada. Apple suma ≈180 MiB en total. Los
límites se comprueban tanto al descargar como al verificar una instalación
existente.

La acción explícita **Conectar / Reintentar** verifica los archivos antes
de reutilizar la instalación. Si falta un archivo o cambiaron sus bytes,
vuelve a preparar la versión con los hashes del descriptor. No sustituye
la instalación anterior hasta verificar la nueva preparación. No se
desactiva la protección del equipo si un archivo sigue sin poder abrirse.

La verificación local utiliza un perfil descartable, los artefactos de
v0.4.0 con los hashes de la publicación, un servidor de archivos loopback
y sólo el health del bridge local. No equivale a verificar una cuenta,
consultar YouTube Music ni reproducir contenido.

Evidencia del candidato Windows-QA-Conectar:

- Rangos anterior: recibió ambos archivos exactos por loopback y devolvió
  `No se pudo iniciar 'ciacco-ytm-bridge.exe': program not found`.
- Release corregido, perfil de prueba con espacios y acentos: 4/4 pruebas Qt.
  El bridge publicado v0.4.0 devolvió health `ok`; se detuvo, se apartó solo su
  ejecutable gestionado de prueba y **Reintentar** descargó ambos archivos
  del servidor de laboratorio; el mismo bridge volvió a dar `ok`.
- Las 3 pruebas Rust focalizadas también aprobaron. No quedaron procesos del
  bridge de laboratorio en segundo plano. No se usaron credenciales reales.
- Lanzador: `desktop/build-release/Windows-QA-Conectar/Abrir-Ciacco-QA.cmd`
  con perfil aislado de los candidatos previos. El bridge GPL y su helper
  siguen siendo descargas separadas, no se incluyen en la carpeta de Ciacco.
- SHA-256 del ejecutable de Ciacco:
  `27BB882882ED05EA0847C15FF8AF9FF5EF40BD7D2A1C978884770497429F5DCF`.
- Lanzador con 2 pistas sintéticas, arranque y smoke aprobados. Qt general:
  690 aprobadas, 1 omitida y la intermitencia de Ajustes a 432 px. Su repetición
  focal más onboarding: 7 aprobadas, sin fallos. No es una release pública.

### Letras alternativas y arranque de reproducción de plugins

- En pistas remotas con título, artista y duración, **Buscar en LRCLIB** es
  independiente de **Actualizar letra de la fuente** y siempre se inicia de
  forma explícita. Sólo se usa la identidad pública de la grabación: título,
  créditos, álbum si existe y duración; no se transmite URI, archivo de audio,
  sesión, cuenta ni datos del perfil. Se conserva la comprobación estricta
  de coincidencia y duración. Usar una alternativa remota cambia sólo la
  sesión actual, sin editar el proveedor, y se puede volver a su letra.
- HTTP Range pide primero 64 KiB para abrir la pista. Después vuelve a
  bloques de 256 KiB con lectura anticipada. El caso 200 sin rangos conserva
  el camino secuencial y un 206 incorrecto no pasa por un modo inseguro.
- Diagnóstico voluntario: `CIACCO_QA_PLAY_TIMING=1` emite sólo nombres de
  etapas y milisegundos en el proceso: autorización, resolución del plugin,
  primer paquete decodificado y transporte confirmado. No registra
  rutas, nombres, URLs, IDs ni credenciales. No es una medición del
  instante en que suena el altavoz.

Medición A/B Release, fuente HTTP Range local y sintética: fragmentos de
16 KiB cada 125 ms (128 KiB/s) y 250 ms deliberados de resolución.
Cuatro selecciones por versión; mediana desde la orden a que el transporte
queda listo con el primer paquete decodificado: **2408 → 875 ms**.
Primer intento en proceso: 2430 → 883 ms. No se abrió el dispositivo físico,
no se accedió a YouTube ni se midió una demora de 20 segundos del proveedor.
Las pruebas de alternativas simularon la respuesta LRCLIB; las reglas de
identidad y el flujo remoto se probaron sin cuenta ni audio personal.

Candidato local: `desktop/build-release/Windows-QA-Letras-Fuente/Abrir-Ciacco-QA.cmd`.
SHA-256: `1070C6D96F0B5C9D9FCCA1DDB0ABDEF8DF8E56FEE6B24C5D4A7492ED29479E94`.

### Proxy local, portadas, metadatos y Opus v0.5.3

- `ciacco-ytm-bridge` v0.5.3 y su entrada en el catálogo público están
  publicados. El bridge mantiene `rustypipe` como dependencia Cargo y expone
  `/v1/audio/{remoteId}` con `Range`/`206`; `/v1/streams/resolve` devuelve una
  URL local estable. El audio prefiere Opus 251 (WebM, ~160 kbps, 48 kHz) y
  cae a AAC 140 (~130 kbps, 44.1 kHz) si Opus no está disponible. Las portadas
  se sirven por `/v1/artwork/{id}?v=2` con lista blanca de hosts, caché
  versionada y verificación de imagen; los temas se completan con
  `music_details` (artistas, duración, portada y álbum cuando el plugin lo
  publica). Un álbum ausente en un video o una mezcla queda vacío: no se inventa.
- La búsqueda devuelve la vista disponible con un presupuesto de enriquecimiento
  de 180 ms; el resto se completa en segundo plano y actualiza la caché. El
  arranque calienta VISIONOS y búsqueda sin bloquear `/v1/health`.
- La capa de plugins de Ciacco acepta el parámetro de caché `v` en portadas
  propias y el descargador acepta `.webm`: el audio Opus se decodifica y busca
  nativamente con `Symphonia`, y las descargas sin etiquetas compatibles con
  `Lofty` conservan título/artistas/álbum/duración en un sidecar
  `<archivo>.ciacco.json` y la portada como `cover.jpg`/`cover.png` de carpeta,
  incluso tras un reescaneo completo.
- El puente ofrece OAuth device desde **Plugins** (`Conectar cuenta`, código y
  enlace de verificación); una petición repetida mientras el código sigue
  pendiente reutiliza el mismo código sin bloquear el servidor. La interfaz
  distingue OAuth de cookies web: las importaciones de playlists, Me gusta y
  suscripciones siguen requiriendo `cookies.txt`.
- Un plugin gestionado ya instalado y habilitado se reanuda automáticamente al
  abrir Ciacco, sin descargar artefactos ni volver a pedir consentimiento. Los
  plugins desactivados o sin instalar no se inician.
- En la medición real de QA con 0.5.2, `resolve` en frío tardó 686 ms; el primer
  rango `bytes=0-65535` respondió `206` en 122 ms y el seek
  `bytes=3000000-3065535` respondió `206` en 8 ms. La prueba Rust descodificó
  y buscó el WebM Opus por HTTP Range contra el proxy local en 30 ms. Una
  descarga real de 6,1 MB se indexó como `.webm` y conservó artistas, álbum,
  duración y portada (1080×1080) tras un escaneo completo; una segunda descarga
  reutilizó el archivo sin duplicarlo.
- La búsqueda `Si Supieras Daddy Yankee` devolvió artistas, álbum, duración y
  portada proxificada `?v=2`; la portada midió 1080×1080 JPEG y quedó en
  `cache/artwork-v2`. Frente al AAC 140, que corta en ~15,5 kHz, el Opus 251
  medido conserva contenido hasta ~20 kHz y evita el remuestreo 44,1→48 kHz.
  El tema medido es un máster caliente (-10,6 LUFS, pico muestral 1,1–1,19);
  al volumen normal del perfil v5 (0,226) el limitador del motor no se activa.
- La biblioteca única se activa en Inicio, canciones, álbumes, artistas y listas
  cuando hay al menos una integración activa, incluso con la biblioteca local
  vacía. Los filtros Todo/Local/plugins comparten superficie; se prefiere
  FLAC/lossless local y remoto cuando el plugin lo declara, y YouTube Music sigue
  siendo audio con pérdida real (Opus 251 preferido, AAC 140 de respaldo).
- La búsqueda automática con debounce de 260 ms, caché de 5 minutos, descarte
  de respuestas obsoletas y coincidencia con la biblioteca local se cubre con
  pruebas UI de biblioteca vacía y llena. La precarga en segundo plano de la
  siguiente pista `plugin://` se cubre con una prueba Rust contra un servidor
  HTTP Range local, con gapless desactivado. Las mediciones anteriores son del
  bridge y del servicio real; no se abrió el dispositivo físico ni se usaron
  cookies personales en estas pruebas.

### Home nativo, normalización de loudness y descargas v0.5.4

- `ciacco-ytm-bridge` v0.5.4 usa `FEmusic_home` (WEB_REMIX) para publicar el
  inicio real de YouTube Music en invitado y con sesión: “Clásicos inolvidables”
  y “Mixes de canciones” en la medición local, con audio, artistas, álbum y
  portadas proxificadas. Si el home nativo falla o viene vacío, mantiene como
  respaldo la radio por pista semilla (historial/Me gusta/canción reciente).
- Los estantes de biblioteca guardada (`user-albums`, `user-playlists`,
  `user-tracks`, `user-artists`) llevan `library: true`; el descubrimiento
  (`ytm-home-*`, charts, novedades, historial y suscripciones) lleva
  `library: false`. En invitado, el filtro de YouTube Music queda vacío en
  Álbumes/Artistas/Listas en lugar de mostrar lanzamientos de descubrimiento.
- El `visitorData` se obtiene de `music.youtube.com`. La URL VISIONOS firmada
  con el visitante de `www.youtube.com` devolvía `403` a partir de ~768 KiB y
  forzaba un `yt-dlp` por cada rango; con el visitante de música, los rangos de
  1 MiB responden en 45–80 ms sin respaldo. Si aun así una URL primaria falla,
  la pista cambia una sola vez a la fuente secundaria y deja de sondear la
  primaria.
- `POST /v1/streams/resolve` expone `loudnessDb` y `durationMs`. Ciacco aplica
  la atenuación declarada en el decodificador durante la reproducción (por
  ejemplo 9 dB en “Andas En Mi Cabeza”, que llevaba el máster al límite) y sube
  el umbral del limitador suave de 0.85 a 0.98. Las descargas conservan los
  bytes originales y usan `durationMs` para el sidecar cuando el ítem no trae
  duración.
- La cola remota se extiende antes de agotarse (cuando quedan 8 filas o menos),
  pide hasta tres páginas de radio de 50 pistas, y deduplica versiones por
  título/artista normalizados además de la ruta. Un mismo tema subido como
  video oficial, audio o colaboración no vuelve a aparecer en “A continuación”.
- La descarga individual indexa solo el archivo nuevo en lugar de recorrer toda
  la biblioteca por pista. Medición real con el daemon temporal: 12/12 pistas
  del álbum “Mi Niña Bonita” descargadas en 11,3 s (0,4–1,6 s por pista), con
  duración correcta en `.ciacco.json` y en SQLite; una pista individual tardó
  1,25 s. La orquestación de álbum sigue cubierta por la prueba Rust existente.
