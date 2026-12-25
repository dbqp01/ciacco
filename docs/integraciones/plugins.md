# Plugins, conectores y frontera de licencias

Los contratos del host son compartidos. Los ejemplos de navegación y pruebas QML que aparecen como referencia histórica describen el escritorio Qt retirado, no evidencia de la interfaz Rust. La implementación vigente usa las operaciones del core directamente en Windows y UniFFI en Android; valida paridad por plataforma.

Contrato operativo de v5. Para empezar, consulta la [guía de proveedores](proveedores.md).
El [manifiesto](../../crates/ciacco-core/src/plugins/manifest.rs), el [host](../../crates/ciacco-core/src/plugins/mod.rs)
y los adaptadores [JS](../../crates/ciacco-core/src/plugins/runtime_js.rs) y
[HTTP](../../crates/ciacco-core/src/plugins/runtime_http.rs) determinan lo que se puede
ejecutar. Las pruebas de versiones externas se conservan como antecedentes.

## Objetivo

Que Ciacco pueda buscar, reproducir y descargar desde catálogos que no quiere
mantener dentro del repositorio MIT, sin arrastrar licencias copyleft ni lógica de
terceros al binario principal. La decisión de negocio es:

- **Ciacco (`ciacco-core`, desktop, Android, CLI):** MIT, sin código de proveedores
  concretos, sin scrapers, sin claves, sin DRM ni descifrado.
- **Conectores de comunidad o no oficiales:** viven en repositorios aparte, con su
  licencia, su mantenimiento y su binario o JS. El usuario los instala y los activa
  explícitamente.
- **Distribución.** Revisar por separado licencia del código, permisos del servicio y alcance de uso del contenido. La separación en procesos no acredita el permiso de reproducción o distribución. Comprobar cada capacidad antes de anunciarla.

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
  - `search`: buscar catálogo y consultar detalles de colecciones.
  - `artist_tracks`: solicitar páginas de canciones de un artista por su ID estable.
    Es independiente de `search`; declara esta capacidad solo si implementas la operación.
  - `lyrics`: leer la letra de un ID de pista. El host no invoca la IA ni busca
    por título cuando la letra no está disponible. No guarda letras de fuentes
    en la biblioteca ni habilita Studio para una pista remota.
  - `stream`: resolver una pista para escuchar.
  - `download`: descargar una copia local (usa `resolveStream`, no concede streaming).
  - `import_playlists`, `import_likes`, `import_subscriptions`: importar listas,
    favoritos o artistas seguidos y sus novedades.
  - `auth`: habilita operaciones de cuenta y el descubrimiento autorizado de una credencial local vinculada al origen. La [lectura privada](#lectura-de-la-biblioteca-de-una-cuenta) requiere permisos adicionales.
- `allowedDomains` + `allowLocalhost`: allowlist de red; se comprueba en cada
  petición y en destinos resueltos.
- `sessionOnly` (opcional, por defecto falso): plugin que nunca descarga, importa,
  guarda filas en SQLite ni URLs; el audio vive en memoria. El JS ve
  `ciacco.sessionOnly === true` y debe comprobarlo.
- `lossless` (opcional, por defecto falso): declara que el proveedor puede entregar
  audio sin pérdida. Al reproducir o precargar una pista de ese plugin, Ciacco pide
  `quality: "lossless"` a `resolveStream`; la calidad real sigue viajando en `mime`
  y `bitrate`, y un ítem con `lossless: false` no se presenta como lossless.
- `defaultEnabled` (opcional, por defecto `true`): en la instalación local,
  `false` deja el plugin desactivado hasta que el usuario lo active. Las entradas
  nuevas instaladas desde el catálogo empiezan desactivadas con cualquier valor. Guardar su configuración no lo activa y
  el host rechaza sus operaciones mientras siga apagado. Los plugins `sessionOnly`
  se instalan **siempre desactivados**: aceptar las condiciones de instalación no las
  activa. El catálogo puede declarar `sessionOnly` en `registry.json`; al instalar
  manda el manifiesto del paquete. Las actualizaciones conservan la elección del
  usuario salvo cambios de capacidades, dominios, acceso local, endpoint, runtime,
  alcance de sesión o claves secretas. Ante esos cambios se debe volver a activar.
- `service` (opcional para HTTP): describe los artefactos externos, sus SHA-256, el ejecutable y los argumentos de un servicio gestionado. Revisa la [resolución del ejecutable](#servicio-gestionado-resolución-del-ejecutable-y-reparación).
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
| `getArtistTracks(remoteId, page)` | `GET /v1/artists/{id}/tracks?page=` → `{ tracks, nextPage, coverage, incomplete }`; requiere `artist_tracks` |
| `getRadio(kind, remoteId, page)` | `GET /v1/radio/{kind}/{id}?page=` → `{ tracks, nextPage? }`; `kind` = `track`, `artist` o `playlist` |
| `getRelated(remoteId)` | `GET /v1/related/{id}` → `{ tracks, otherVersions, albums, artists, playlists }` |
| `getLyrics(remoteId)` | `GET /v1/lyrics/{id}` → `{ remoteId?, body?, lrc?, footer? }` (requiere `lyrics`) |
| Estado de cuenta HTTP | `GET /v1/auth/status` |
| Iniciar vinculación HTTP | `POST /v1/auth/device` con `{}` |
| Cerrar sesión HTTP | `POST /v1/auth/logout` con `{}` |
| `listUserPlaylists(page)` | `GET /v1/user/playlists?page=` |
| `getLikes(page)` | `GET /v1/user/likes?page=` |
| `getSubscriptions(page)` | `GET /v1/user/subscriptions?page=` → `{ artists, tracks, nextPage? }` |

En una transición fallida el host puede repetir una vez el resolve de la misma pista y calidad. En ese reintento, HTTP recibe `forceRefresh: true` y JS un tercer argumento `{forceRefresh: true}`. Si el proveedor cachea URLs temporales, debe descartar solo esa entrada y obtener una URL nueva con los mismos permisos. En llamadas normales no se envía el campo ni el argumento adicional. Un proveedor antiguo puede ignorar la sugerencia; el host no puede vaciar una caché externa por su cuenta.

Un ítem de búsqueda `kind: "artist"` es `{ remoteId, name, artworkUrl?, subscriberCount? }`.
En `getArtistTracks`, `coverage` es `published` o `popular` e `incomplete` indica
que la cobertura no está completa. Las páginas admitidas van de 0 a 50;
`nextPage` debe avanzar y no superar 50. El host corta la continuación y marca
incompleta una cobertura `popular` o una página siguiente inválida. En escritorio
se solicita la primera página por proveedor y la continuación a petición; se
deduplica por ID remoto y se limita a 4000 pistas por proveedor. Sin la capacidad
se conserva el detalle de artista existente.
Si el proveedor no puede leer todas las páginas de una playlist, devuelve las pistas
que sí obtuvo con `incomplete: true` y el detalle de la lista lo indica.
En Buscar, los archivos locales aparecen al escribir, ordenados por coincidencia
exacta, prefijo, palabra y contenido, sin distinguir diacríticos. Tras 260 ms de
pausa, «Todo» consulta automáticamente los catálogos activos sin pulsar Enter y
funciona también con la biblioteca vacía. En **Todo**, la vista destaca un resultado principal aunque haya varias coincidencias; el resto se agrupa por tipo y conserva su procedencia. Consulta las [pruebas de búsqueda](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_search_top_result.qml). Una pista remota que coincide con una local se marca «En tu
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
desactivado. La precarga no modifica la pista ni la cola. La [radio automática](#continuidad-de-la-cola-remota) puede añadir recomendaciones por separado.

En [Buscar](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/SearchView.qml), elegir **una pista remota**
conserva la cola. El reproductor prepara el medio y lo inserta después de la
ocurrencia actual. Reproducir una colección prepara primero la pista elegida
y después sustituye la cola. Una selección fallida mantiene la escucha y las
filas originales. La [prueba de transporte](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_functional_regressions.qml)
compara los identificadores de las ocurrencias, incluso si se repite una canción.

**Anterior** y **Siguiente** preparan las pistas remotas de forma asíncrona.
Si falla Anterior se mantiene la pista actual. Una pausa posterior invalida
el salto pendiente. Si falla una fila al avanzar, se conservan las filas y el
orden. Antes de saltar una fila remota se vuelve a resolver su URL una vez.
Si sigue fallando, se avisa y se intenta la siguiente fila (local o remota);
con tres fallos consecutivos, o en **Repetir una**, la cola se detiene.
Si el audio remoto se corta a mitad, se intenta reanudar una vez desde la
posición ya escuchada, solo si la nueva URL permite ese salto. No se registra
el corte como una escucha completa. Parar o elegir otra pista invalida una
preparación anterior.

El seek sólo funciona
cuando el medio y el servidor autorizan acceso por rangos. El `bitrate` y `mime` reales de la fuente
resuelta viajan en `PlayerSnapshot.streamBitrate`/`streamMime`; Now Playing muestra
ese formato y el nombre de la fuente junto a la pista remota. La búsqueda del
escritorio permite alternar `Pistas`, `Álbumes`, `Artistas` y `Playlists`; álbum,
playlist, artista, radio y relacionados abren vistas de detalle con navegación hacia
atrás. El artista muestra descripción, pistas, álbumes, playlists, artistas similares
y radio. En Now Playing, las pistas remotas muestran la letra de la fuente (texto o LRC con tiempos, sin alineación local) y ofrecen Radio de esta pista,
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
- El escritorio acepta carpeta o `.zip` local con `install_from_path`. La [CLI](../../cli/src/main.rs) admite una carpeta extraída o una URL del paquete. Una ruta local de ZIP no equivale a una carpeta.

## Listas y reacciones locales

Para [guardar una referencia o reaccionar](../producto/windows.md#listas-y-reacciones-de-invitado), el [puente de escritorio](https://github.com/dbqp01/ciacco/blob/473bc137/crates/desktop-ffi/src/lib.rs) exige una fuente con `stream` y rechaza `sessionOnly`. La identidad incluye el proveedor y el ID remoto, que distingue mayúsculas. Estas operaciones se realizan en el dispositivo sin escribir en la cuenta externa.

- La lista conserva la referencia. Descargar el archivo requiere `download` por separado.
- La reacción positiva prioriza la pista y la negativa la excluye de próximas sugerencias automáticas. Quitarla restablece el comportamiento normal. Las filas programadas se conservan: solo se avanza si la pista rechazada es la que está sonando. Cuando existen metadatos corroborantes, el veto también se aplica a copias y remasterizaciones de la misma grabación.

Ver las pruebas de [listas](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_guest_playlist.qml) y [reacciones](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_guest_reactions.qml).

## Guardar una pista

El [descargador](../../crates/ciacco-core/src/plugins/downloader.rs) comprueba
`download` y un `remoteId` no vacío. Reserva la URI del proveedor durante la
operación. Una segunda solicitud simultánea de la misma URI se rechaza,
incluso si llega por otro control. Un fallo libera la reserva para reintentar.
Dos proveedores con el mismo identificador de pista conservan copias distintas.

Si `PluginTrackMap` apunta a una pista local cuyo archivo sigue presente,
la operación reutiliza esa copia. El [puente](https://github.com/dbqp01/ciacco/blob/473bc137/crates/desktop-ffi/src/lib.rs)
expone `savedPluginTracks` y la [fila](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/components/PluginEntry.qml)
distingue «Descargando…», «Guardada» y el reintento. Al pulsar el control de
una copia guardada se muestra su ubicación. Comprobar con la
[prueba de descarga y reintento](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_functional_regressions.qml).

## Continuidad de la cola remota

El [reproductor](../../crates/ciacco-core/src/player/mod.rs) solicita recomendaciones
en segundo plano cuando quedan como máximo ocho filas del mismo proveedor
y hay espacio en la cola. Exige `search` y `stream`, reproducción activa y
temporizador apagado. Admite repetición desactivada o **Repetir todo** si la
radio se inició con una pista suelta. **Repetir una** impide la extensión.

- Cada tanda incorpora hasta 16 pistas. El cursor conserva propuestas pendientes y permite pedir más páginas. Si se agota una estación, puede tomar como semilla una recomendación que ya esté sonando.
- Se comprueban la ocurrencia actual, la procedencia de las filas restantes y los duplicados por ruta o grabación. Al cambiar de selección, una respuesta tardía no debe sustituir la cola.
- Las inserciones manuales van antes de las recomendaciones pendientes. Si hace falta espacio, solo se retiran recomendaciones consumidas anteriores a las 128 filas recientes.

Para verificarlo, distingue las filas elegidas por el usuario de las añadidas por
radio. Comprueba la continuidad entre tandas y la transición deliberada a otra
fuente. La longitud final por sí sola no acredita el recorrido.

## Lectura de la biblioteca de una cuenta

Esta consulta alimenta **Listas → Mis listas** y **Favoritas → Me gusta de…**.
Si solo hay una fuente compatible, el [panel](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/components/PluginAccountCollection.qml)
muestra su nombre y estado. Para pedir la primera página se pulsa **Cargar**
o el nombre. Con varias fuentes, elegir una inicia la consulta si hay acceso.
Al cambiar de fuente o perder el permiso, se descartan las filas y respuestas
pendientes de la selección anterior. Cada cuenta requiere verificación aunque
Inicio muestre estantes con `library: true`.

| Colección | Capacidades necesarias | Respuesta de una página |
|---|---|---|
| `playlists` | `auth` e `import_playlists` | `{ playlists, nextPage? }` |
| `likes` | `auth` e `import_likes` | `{ tracks, nextPage? }` |

1. La fuente debe estar habilitada, con Internet disponible y sin `sessionOnly`. En un servicio gestionado comprueba también la conexión.
2. El [núcleo](../../crates/ciacco-core/src/plugins/mod.rs) llama a `get_auth_status` y exige **ambos** valores booleanos, `authenticated: true` y `libraryImportAvailable: true`. La etiqueta `state: "connected"`, un campo ausente o el texto de `accountRequirements` son insuficientes.
3. Se pide una página desde cero. Solo se conserva `nextPage` si avanza. Al fallar una petición posterior, la pantalla mantiene las filas recibidas y permite reintentar. Ignorar respuestas de otra selección.
4. La lectura no importa listas ni modifica favoritos o cola. El panel de listas privadas muestra resúmenes. En «Me gusta», reproducir exige una acción, `stream` y un identificador remoto válido.

La [integración con proveedor simulado](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_native_account_library.qml)
cubre también una cuenta denegada. Las [pruebas Rust](../../crates/ciacco-core/src/plugins/tests.rs)
comprueban rechazo antes de acceder a la red, autorización explícita y ausencia
de escrituras. Ejecutar según [M2](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#detección-de-archivos-en-windows) y M8.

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

- Host embebido y adaptador HTTP en `crates/ciacco-core/src/plugins/`; ver las
  [pruebas del host](../../crates/ciacco-core/src/plugins/tests.rs).
- Plugins de referencia en `plugins/`:
  - `internet-radio`: limpio, MIT, `search` + `stream`, usado por el smoke de Qt.
  - `audius`: piloto histórico, fuera del binario y del catálogo incluido. No se
    desinstala si ya está presente. Su identificador conserva la política
    `sessionOnly` para no restaurar referencias antiguas.
- Los proveedores de terceros y sus servicios se distribuyen por separado. Sus requisitos pueden cambiar. Confirma versión del paquete, servicio, permisos y resultado por operación antes de incorporarlos al [registro de cambios](../cambios.md). El [registro de ensayos externos](#antecedentes-de-proveedores-externos) conserva las observaciones de otras revisiones.
- UI escritorio:
  - [**Plugins → Servicios**](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/SourcesView.qml) reúne conectores incluidos, instalados y disponibles del catálogo conocido en las secciones **Instalados** y **Disponibles**. La ruta interna es `sources` y la pestaña se identifica como `installed`. El estado de la fila indica si está disponible, instalado, conectado o pendiente de revisión.
  - El nombre abre los detalles, permisos, configuración y licencia. **Volver a Plugins** recupera el inventario. El paso entre páginas conserva el acceso por teclado. La búsqueda y la importación dependen de las capacidades de cada fuente.
  - **Avanzado** dentro de Plugins: instalar `.zip` local, URL + SHA-256 y registros
    comunitarios con catálogo cacheado.
  - Ajustes → Conexiones y Sistema → Integraciones apunta a Plugins, donde se gestionan los proveedores.
    La barra lateral no separa un destino de streaming para cada origen.
  - **Inicio:** combina la biblioteca local con los estantes de los plugins
    activos que declaran `home`. Cada proveedor responde por separado: si uno
    falla puedes reintentarlo sin perder tus archivos ni los demás estantes.
    Las pistas usan la cola nativa y los álbumes, artistas y listas abren su
    ficha en Ciacco. Los estantes con `library: false` se quedan en Inicio.
    Para estantes sin ese campo se aplica la [regla de compatibilidad](#contrato-común).
  - **Bienvenida e Inicio.** La [visita](../producto/windows.md#bienvenida) separa la demostración del gestor real. En [Inicio](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/HomeView.qml) la acción principal de la colección vacía depende de las fuentes y de Internet. Con pistas locales y sin plugins activos puede mostrarse un [aviso semanal](../producto/windows.md#reconocer-inicio).
- CLI: `ciacco plugin list|marketplace|install|install-catalogue|connect|disconnect|uninstall|search|resolve|download|import-playlist|import-likes|import-subscriptions`. `install-catalogue <id> --connect` instala el paquete verificado y arranca su servicio gestionado en un solo paso.
- SQLite conserva, entre otras tablas, el estado del plugin (`PluginState`), los vínculos a copias locales (`PluginTrackMap`) y las preferencias por pista (`PluginTrackReaction`).

## Catálogo de repositorios

En **Plugins → Servicios**, el inventario combina conectores locales y las entradas
conocidas del catálogo público de Ciacco, sin duplicar un identificador instalado.
**Ver más plugins** consulta el catálogo cuando aún no hay entradas conocidas;
**Actualizar catálogo** fuerza una nueva consulta. Abrir el detalle de un plugin
instalado también puede consultar el catálogo con la política de caché; entrar
al inventario por sí solo no instala ni conecta. En **Avanzado**, **Consultar el
catálogo en línea** desactiva las consultas y la instalación desde el catálogo;
si existe una copia local, sigue visible. No cambia radio, letras ni otros servicios.

**Avanzado** admite otros repositorios GitHub o un enlace directo al índice.
Para una raíz GitHub se lee `registry.json` mediante la
[API de contenidos](https://docs.github.com/en/rest/repos/contents#get-repository-content),
sin `ref`, por lo que GitHub elige la rama por defecto. Usa la URL directa del
JSON para otra rama, no una vista `blob`. La apertura reutiliza la caché durante
20 minutos por origen; la actualización explícita fuerza la consulta. Añadir
consulta solo el repositorio añadido; quitarlo no consulta los demás. El catálogo
automático no se añade a la lista manual. Una copia previa permanece visible si
el índice falla. Las consultas son anónimas, sin cuentas, cookies ni tokens.

El índice puede mantener `plugins` para clientes anteriores y añadir `pluginsV2`
con entradas completas de versiones nuevas. Para cada ID presente en `plugins`,
el host selecciona la mayor versión estable `X.Y.Z` superior a la heredada que
pueda interpretar y tenga URL y SHA-256 válidos. Ignora versiones preliminares,
entradas desconocidas o inválidas y capacidades no reconocidas, conservando la
entrada heredada; `pluginsV2` no introduce IDs nuevos por sí solo. Esto filtra
la compatibilidad del contrato del catálogo, no garantiza que el servicio o audio
funcionen. Los catálogos de lista simple siguen admitidos.

La ficha muestra versión, funciones, permisos de red y necesidad de servicio.
**Instalar** descarga el ZIP (HTTPS directo, sin credenciales ni redirecciones),
verifica el SHA-256 y contrasta ID, versión, runtime, capacidades y permisos con
el manifiesto. Una instalación desde catálogo comienza desactivada; el usuario
puede activarla después. Para `sessionOnly` o un servicio gestionado se pide
consentimiento en la ficha; **Instalar y conectar** puede preparar el servicio
tras aceptarlo. Instalar no inicia una cuenta de usuario. En desarrollo se admite
HTTP de loopback literal para índice y ZIP.

Consultar no instala ni actualiza. La ficha de un instalado permite consultar la
versión disponible y ofrece una actualización superior compatible; para servicios
gestionados o entradas `sessionOnly` se revisa y acepta antes de actualizar.
Para un servicio gestionado, la acción verificada puede detener y reiniciar el
servicio conservando su configuración y datos. Los cambios de alcance del
manifiesto pueden requerir una nueva activación. No hay actualización automática
de plugins en segundo plano.

## Operación de servicios externos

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

Para comprobar la reparación, usa un perfil temporal y archivos de prueba con hashes conocidos. Prueba la falta de un archivo, un hash distinto y una preparación fallida. Verifica que se conserve la instalación anterior. Un servicio que responde a la consulta de estado todavía requiere validar la cuenta y la reproducción.

## Letras alternativas y arranque de reproducción de plugins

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

## Antecedentes de proveedores externos

Estas notas registran pruebas concretas de servicios ajenos al binario. No
constituyen una matriz de disponibilidad actual ni una promesa de acceso para
otras cuentas, regiones o versiones. Las versiones de los conectores son
independientes de la versión de Ciacco.

### Inventario histórico de integraciones

La revisión del 18 de diciembre de 2026 mencionaba estos paquetes de repositorios
independientes. Se conserva la versión para distinguir informes. Los requisitos
de cuenta y las capacidades deben comprobarse en cada versión del servicio.

| Paquete observado | Qué distinguía el ensayo |
|---|---|
| YouTube Music Bridge 0.5.4 | El estado de catálogo, la biblioteca personal y la reproducción Opus/AAC se evalúan por separado. |
| Deezer 0.1.0 | Sesión del proveedor y calidad disponible según cuenta. |
| TIDAL 0.1.0 | Vinculación y reproducción. La ficha no incluía importación de biblioteca. |
| Qobuz 0.1.0 | Distinción entre muestras y pistas completas. |
| Spotify 0.1.1 | Vinculación de biblioteca y reproducción por coincidencia externa. No acredita audio nativo. |
| Apple Music 0.4.1 | Catálogo, coincidencias externas y servicio adicional para operaciones de cuenta. |
