# Plugins, conectores y frontera de licencias

Estado: 2026-12-14. Resumen operativo del sistema de plugins v5. La especificación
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
el contrato JSON, el manifiesto y la URL base. Ejemplo ya prototipado fuera del
monorepo: `C:\Users\akimi\Desktop\ciacco-ytm-bridge` (GPL-3.0-or-later, `rustypipe`
+ `yt-dlp`, manifiesto `runtime: "http"`).

## Contrato común

Cada plugin instalado vive en `<app_data>/plugins/<plugin_id>/` con `manifest.json` y,
si es JS, `index.js`.

Campos relevantes del manifiesto:

- `id`, `name`, `version`, `apiVersion` (1), `runtime` (`js` | `http`),
  `entry` (JS) o `endpoint` (HTTP).
- `capabilities`: permisos reales, no solo informativos. El host rechaza la operación
  antes de ejecutar el proveedor si falta el permiso.
  - `search`: buscar catálogo.
  - `stream`: resolver una pista para escuchar.
  - `download`: descargar una copia local (usa `resolveStream`, no concede streaming).
  - `import_playlists`, `import_likes`: importar listas o favoritos.
  - `auth`: informativo; no concede las operaciones anteriores.
- `allowedDomains` + `allowLocalhost`: allowlist de red; se comprueba en cada
  petición y en destinos resueltos.
- `sessionOnly` (opcional, por defecto falso): fuente que nunca descarga, importa,
  guarda filas en SQLite ni URLs; el audio vive en memoria. El JS ve
  `ciacco.sessionOnly === true` y debe comprobarlo.
- `configSchema`: campos de configuración con `key`, `label`, `type`, `required`,
  `secret`.

Operaciones del proveedor (todas opcionales según permisos):

| Operación | Contrato HTTP del sidecar |
|---|---|
| `search(query, kind, page)` | `GET /v1/search?q=&kind=&page=` |
| `resolveStream(remoteId, quality)` | `POST /v1/streams/resolve` → `{ url, headers?, mime?, bitrate?, expiresAt? }` |
| `getAlbum(remoteId)` | `GET /v1/albums/{id}` |
| `getPlaylist(remoteId)` | `GET /v1/playlists/{id}` |
| `listUserPlaylists(page)` | `GET /v1/user/playlists?page=` |
| `getLikes(page)` | `GET /v1/user/likes?page=` |

Las pistas remotas usan URI `plugin://<plugin_id>/<remote_id>`. El audio resuelto
entra por `HttpRangeSource` y el mismo motor Symphonia/DSP que un archivo local;
no hay un segundo pipeline de audio.

- `description`, `author`, `license`, `homepage` (opcionales): metadatos que la UI de
  Fuentes muestra en cada tarjeta (licencia, autor, enlaces legales).
- Catálogo incluido en el binario (`bundled.rs`, vía `include_str!`): `internet-radio`
  y `audius` se instalan sin red con `install_bundled`; la UI de Fuentes pide
  consentimiento explícito antes de activar fuentes `sessionOnly` como Audius.
- Instalación local desde carpeta o `.zip` (`install_from_path`) además de URL/SHA-256.

### Instalar no equivale a activar

1. **Incluida:** por ejemplo, en Fuentes revisa los permisos de Audius y marca
   la aceptación para instalar y activar. En el recorrido inicial, **Ver** abre
   las condiciones. El permiso de ese clic no se reutiliza tras un error ni sirve
   para activar otro paquete con el mismo ID.
2. **ZIP local, URL directa de ZIP o catálogo:** Ciacco usa el manifiesto del
   paquete, no el resumen del índice. Una fuente `sessionOnly` nueva queda
   desactivada. En **Fuentes**, comprueba sus dominios, capacidades y versión;
   marca la aceptación y activa su interruptor. Desactivarla requiere volver a
   aceptar antes de reactivarla. No se admite un `manifest.json` suelto por URL.
3. **Sustitución:** `PluginInfo.matchesBundled` compara el manifiesto interpretado
   y los archivos ejecutables con los de esta compilación. No identifica el
   canal de descarga ni certifica la autoría. Si difieren, se muestra el paquete
   real en **Otras fuentes instaladas**, no los permisos de la copia incluida.
4. **Preferencias:** no se resetean instalaciones existentes al arrancar. Una
   reinstalación idéntica conserva la elección y la configuración. Cambiar el
   manifiesto o la entrada JS de una fuente de sesión exige otra activación.
   Si no hay fila en `PluginState`, una fuente de sesión no puede ejecutarse.
   «Solo esta sesión» se refiere al contenido, no a la preferencia de activación.

**CLI y API.** Para una integración de confianza, revisa `ciacco --json plugin list`
antes de solicitar `ciacco plugin accept-session <id>` (equivalente a la acción
explícita `POST /v1/plugins/<id>/config` con `{"enabled":true}`). Una actualización
de configuración sin `enabled` no activa la fuente. Las restricciones de sesión
siguen vigentes incluso tras la activación.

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
- **Hueco de seguridad del prototipo sidecar:** `ciacco-ytm-bridge` usa hoy puerto
  fijo `127.0.0.1:47910` y token Bearer opcional. Para instalación real conviene
  token aleatorio obligatorio por instalación, guardado en el llavero, y descriptor
  local con puerto/token/PID (mismo patrón que `agent.json`).

## Qué existe hoy

- Host embebido y adaptador HTTP en `crates/ciacco-core/src/plugins/`; pruebas en
  `plugins/tests.rs`.
- Plugins de referencia en `plugins/`:
  - `internet-radio`: limpio, MIT, `search` + `stream`, usado por el smoke de Qt.
  - `audius`: piloto opt-in de Windows, `sessionOnly`, sin descarga ni importación.
- UI escritorio:
  - **Fuentes** (`desktop/qml/views/SourcesView.qml`, ruta lateral `sources`): hub
    único con las fuentes incluidas (Internet Radio y Audius con consentimiento
    opt-in), estado, permisos en lenguaje llano, licencia, activar/desactivar,
    configuración, buscar, importar Me gusta y desinstalar con confirmación armada.
  - **Avanzado** dentro de Fuentes: instalar `.zip` local, URL de ZIP + SHA-256 y registros
    comunitarios con catálogo cacheado.
  - Ajustes → Integraciones apunta a Fuentes; Buscar sugiere Fuentes si no hay
    fuente activa; la barra lateral conserva Streaming para lo instalado.
  - El onboarding (paso «Letras e integraciones») ofrece instalar las fuentes
    incluidas y revisar condiciones antes de activar Audius.
- CLI: `ciacco plugin list|marketplace|install|accept-session|uninstall|search|resolve|download|import-playlist|import-likes`.
- Esquema SQLite: `PluginState` y `PluginTrackMap`.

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
