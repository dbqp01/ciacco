# Plugins, conectores y frontera de licencias

Estado: 2026-12-15. Resumen operativo del sistema de plugins v5. La especificación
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
  términos de servicio del proveedor ni DMCA por eludir DRM. El repo y catálogo
  oficiales solo listan conectores limpios; los no oficiales no se empaquetan ni se
  promocionan desde Ciacco.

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
    y autorizado. El cliente de imágenes no recibe el token del adaptador.
  - `health`: consultar el estado del proveedor sólo al abrir o actualizar su
    catálogo. No prueba que una pista se pueda reproducir. Sin este permiso se
    muestra únicamente el resultado de la última carga del catálogo.
  - `search`: buscar catálogo.
  - `lyrics`: leer la letra de un ID de pista. El host no invoca la IA ni busca
    por título cuando la letra no está disponible. No guarda letras de fuentes
    en la biblioteca ni habilita Studio para una pista remota.
  - `stream`: resolver una pista para escuchar.
  - `download`: descargar una copia local (usa `resolveStream`, no concede streaming).
  - `import_playlists`, `import_likes`: importar listas o favoritos.
  - `auth`: permite descubrir una credencial de sidecar local vinculada al origen;
    no concede las operaciones anteriores.
- `allowedDomains` + `allowLocalhost`: allowlist de red; se comprueba en cada
  petición y en destinos resueltos.
- `sessionOnly` (opcional, por defecto falso): fuente que nunca descarga, importa,
  guarda filas en SQLite ni URLs; el audio vive en memoria. El JS ve
  `ciacco.sessionOnly === true` y debe comprobarlo.
- `defaultEnabled` (opcional, por defecto `true`): con `false` el plugin se instala
  desactivado hasta que el usuario lo active. Guardar su configuración no lo activa y
  el host rechaza sus operaciones mientras siga apagado. Las fuentes `sessionOnly`
  se instalan **siempre apagadas**: aceptar las condiciones de instalación no las
  activa. El catálogo puede declarar `sessionOnly` en `registry.json`; al instalar
  manda el manifiesto del paquete. Las actualizaciones conservan la elección del
  usuario salvo cambios de capacidades, dominios, acceso local, endpoint, runtime,
  alcance de sesión o claves secretas. Ante esos cambios se debe volver a activar.
- `configSchema`: campos de configuración con `key`, `label`, `type`, `required`,
  `secret`.

Operaciones del proveedor (todas opcionales según permisos):

| Operación | Contrato HTTP del sidecar |
|---|---|
| `getHome()` | `GET /v1/home` → `{ shelves: [{ id, title, subtitle?, items: [...] }] }` (requiere `home`; los ítems reutilizan el contrato de búsqueda) |
| `getHealth()` | `GET /v1/health` → `{ status: "ok" \| "degraded" }` (requiere `health`) |
| `search(query, kind, page)` | `GET /v1/search?q=&kind=&page=`; `kind` = `track`, `album`, `artist` o `playlist` |
| `resolveStream(remoteId, quality)` | `POST /v1/streams/resolve` → `{ url, headers?, mime?, bitrate?, expiresAt? }` |
| `getAlbum(remoteId)` | `GET /v1/albums/{id}` |
| `getPlaylist(remoteId)` | `GET /v1/playlists/{id}` |
| `getArtist(remoteId)` | `GET /v1/artists/{id}` → `{ artist, description?, tracks, albums, playlists, similarArtists?, radioId? }` |
| `getRadio(kind, remoteId, page)` | `GET /v1/radio/{kind}/{id}?page=` → `{ tracks, nextPage? }`; `kind` = `track`, `artist` o `playlist` |
| `getRelated(remoteId)` | `GET /v1/related/{id}` → `{ tracks, otherVersions, albums, artists, playlists }` |
| `getLyrics(remoteId)` | `GET /v1/lyrics/{id}` → `{ remoteId?, body?, lrc?, footer? }` (requiere `lyrics`) |
| `listUserPlaylists(page)` | `GET /v1/user/playlists?page=` |
| `getLikes(page)` | `GET /v1/user/likes?page=` |

Un ítem de búsqueda `kind: "artist"` es `{ remoteId, name, artworkUrl?, subscriberCount? }`.
Si el proveedor no puede leer todas las páginas de una playlist, devuelve las pistas
que sí obtuvo con `incomplete: true` y el detalle de la lista lo indica.
En Buscar, los archivos locales aparecen al escribir. En «Todo», Enter o
«Buscar en fuentes» consultan también los catálogos activos; los filtros locales
`artist:`, `album:`, `genre:` y los comandos no salen de Ciacco. Cada resultado
en línea conserva su proveedor y no añade archivos a la biblioteca. Se puede
filtrar por origen y tipo, y la paginación `nextPage` sólo se usa a petición.
Los detalles de colecciones, la radio de un artista y el contenido relacionado
usan `search`. Volver desde un detalle abierto en Inicio recupera su estante.
Explorar un catálogo con Inicio no envía consultas vacías; las fuentes que sólo
ofrecen búsqueda, como Radio, conservan ese listado al abrirlas explícitamente.

Las pistas remotas usan URI `plugin://<plugin_id>/<remote_id>`. El audio resuelto
entra por `HttpRangeSource` y el mismo motor Symphonia/DSP que un archivo local;
no hay un segundo pipeline de audio. «Reproducir pista» sustituye la cola por
esa pista; «Reproducir lista» prepara primero la pista elegida y recién entonces
sustituye la cola. La selección fallida no interrumpe lo que ya sonaba ni carga
un archivo local en la biblioteca. Si una fila remota falla al avanzar, las
filas no se reordenan ni se eliminan: se puede reintentar, elegir otra o
continuar con la siguiente fila inmediata si es local. Siguiente prepara una
fila remota de forma asíncrona; volver a pulsar Siguiente, parar o cambiar de
pista descarta la transición pendiente. El seek sólo funciona
cuando el medio y el servidor autorizan acceso por rangos.

- `description`, `author`, `license`, `homepage` (opcionales): metadatos que la UI de
  Fuentes muestra en cada tarjeta (licencia, autor, enlaces legales).
- El catálogo del binario incluye solamente `internet-radio`, que se instala sin red
  con `install_bundled`. Las fuentes incluidas que usen `sessionOnly` requieren consentimiento explícito.
- Instalación local desde carpeta o `.zip` (`install_from_path`) además de URL/SHA-256.

## Seguridad y sesión

- Instalación por URL o ZIP con SHA-256 cuando el catálogo lo provee; el índice se
  cachea con TTL/ETag y puede usarse sin red.
- Secretos de configuración redactados en logs y salidas; `sessionOnly` no tiene
  storage persistente ni logs de payload.
- Errores de una fuente `sessionOnly` solo traducen los códigos cerrados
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
  En Windows el directorio es `%LOCALAPPDATA%\ciacco\plugins`; en otros sistemas,
  `$XDG_DATA_HOME/ciacco/plugins` o `~/.local/share/ciacco/plugins`. Se puede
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
- UI escritorio:
  - **Fuentes** (`desktop/qml/views/SourcesView.qml`, ruta lateral `sources`): hub
    único para Internet Radio y los plugins instalados, con estado, permisos,
    licencia, activar/desactivar,
    configuración, buscar, importar Me gustos y desinstalar con confirmación armada.
  - **Avanzado** dentro de Fuentes: instalar `.zip` local, URL + SHA-256 y registros
    comunitarios con catálogo cacheado.
  - Ajustes → Integraciones apunta a Fuentes, donde se gestionan los proveedores.
    La barra lateral no separa un destino de streaming para cada origen.
  - **Inicio:** combina la biblioteca local con los estantes de las fuentes
    activas que declaran `home`. Cada proveedor responde por separado: si uno
    falla puedes reintentarlo sin perder tus archivos ni los demás estantes.
    Las pistas usan la cola nativa y los álbumes, artistas y listas abren su
    ficha en Ciacco. Las vistas de biblioteca también permiten explorar los
    estantes disponibles por tipo, sin enumerar catálogos completos.
  - **Onboarding:** «Comenzar → Conexiones → Gestionar plugins y repositorios»
    o «Ajustar a mano → Fuentes → Plugins y repositorios» abren el catálogo.
    Muestra tarjetas dinámicas de los plugins incluidos y los registros configurados
    (`pluginRegistries`); permite añadir/quitar URLs `registry.json`, actualizar,
    instalar y activar fuentes sin hardcodear proveedores. El resumen enlaza a
    Fuentes y muestra las fuentes activas.
- CLI: `ciacco plugin list|marketplace|install|uninstall|search|resolve|download|import-playlist|import-likes`.
- Esquema SQLite: `PluginState` y `PluginTrackMap`.

## Catálogo de repositorios

En **Fuentes → Descubrir plugins** aparece el catálogo público de Ciacco sin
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
necesita un servicio externo. **Instalar** abre la revisión de permisos; al
confirmarla se descarga el ZIP (HTTPS directo, sin credenciales ni
redirecciones), se verifica su SHA-256 y se comprueba que ID, versión, runtime
y permisos coincidan con el manifiesto. Se mantienen los límites del
instalador para el paquete y su extracción. Instalar no inicia sesión ni
arranca servicios: la fuente permanece desactivada hasta la acción del usuario.
En **Instaladas** se puede activar, desactivar o desinstalar. En desarrollo
puedes usar HTTP de loopback literal para el índice y el ZIP.

Un índice ausente o inaccesible no oculta los datos de una copia previa.
El catálogo es anónimo: no se usan cuentas, cookies ni tokens. Si la versión
del catálogo difiere de la instalada, la ficha muestra ambas; no se sustituye
una instalación existente ni se actualizan plugins automáticamente.

## UX objetivo para que sea intuitivo

1. **Un solo lugar “Fuentes”** que reúna carpetas, servidores propios, radio y
   conectores de comunidad; hoy está repartido entre Ajustes y la barra lateral.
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
3. Repo de catálogo/índice + flujo “Fuentes” + instalador de sidecars.
4. Conectores adicionales solo por API oficial/partner o desde repos comunitarios
   separados; nunca descifrado de DRM en el proyecto oficial.

## Documentos relacionados

- `docs/plan-plugins.md`: especificación detallada del host JS, manifiesto y permisos.
- `docs/plan-streaming-repo.md`: antecedente histórico del daemon `streamd`.
- `docs/checklist-producto-1.0.md`: estado verificado de producto.
- `docs/verificacion-v5.md`: cómo probar plugins y el smoke de radio.
