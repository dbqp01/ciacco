# ciacco (CLI)

CLI delgada para operar la app de escritorio Ciacco desde la terminal o desde un
agente (Claude, Cursor, scripts). Habla con la API HTTP loopback que expone la
app, así que hay un solo escritor y el estado de reproducción sigue teniendo una
única fuente. Si la app no corre, las consultas de biblioteca, playlists y
análisis corren en modo one-shot contra SQLite sin abrir audio; la reproducción
requiere la app o `ciacco daemon`.

```
tú / agente ──► ciacco (CLI o `ciacco mcp`) ──HTTP 127.0.0.1──► Ciacco (app/daemon)
                                     └── sin app: one-shot sobre SQLite (sin audio)
```

## Cómo se conecta

Al iniciar la API local, la app escribe `<perfil>/agent.json` (en Windows, por defecto `%APPDATA%\Ciacco\agent.json`):

```json
{ "port": 62375, "token": "…", "pid": 1234 }
```

- Solo escucha en `127.0.0.1`, en un puerto efímero, y cada arranque genera un
  token nuevo. Todas las requests exigen `Authorization: Bearer` y un `Host`
  loopback; no hay CORS.
- Para comandos que necesitan el servicio, la CLI puede iniciar la app en bandeja con
  `--tray` (configurable con `CIACCO_APP_EXE`; `--no-launch` lo desactiva). En
  Windows busca `%LOCALAPPDATA%\Programs\Ciacco-v5\ciacco_desktop.exe`.
  También busca el ejecutable nativo junto a la CLI; en desarrollo puedes indicar
  su ruta con `CIACCO_APP_EXE`.
- Cada invocación de la CLI busca el servicio del perfil. Si se pierde la
  conexión, [MCP](src/mcp.rs) vuelve a conectar y solo reintenta herramientas
  de lectura. Antes de repetir una escritura comprueba el resultado.
- `--agent <PATH>` o `CIACCO_AGENT_JSON` apuntan a otro `agent.json`.
- `--app-data <PATH>` usa otro directorio de datos (`ciacco-v5.db`, ajustes,
  `agent.json`, playlists) sin tocar el perfil normal. Sin esta opción usa el
  perfil por defecto del core (`default_app_data_dir` y
  `default_playlists_dir`), el mismo contrato que adopta el desktop; con
  `--app-data` explícito, las playlists van dentro del perfil.

### Arranque perezoso y daemon

| Situación | Qué hace la CLI |
|---|---|
| `agent.json` vivo y `/v1/status` responde | Todo por HTTP loopback. |
| Sin app, comando de datos (`status`, `library`, `analysis`, `analyze`, `similar`, `playlist`, `plugin`) | One-shot: abre SQLite, ejecuta y cierra. `enable_audio = false`, no toca la tarjeta de sonido. |
| Sin app, operación que exige servicio (`play`, `control`, `playback`, `lyrics`, `align`, `jobs`, `compute` o `mcp`) | Lanza la app con `--tray` y espera `agent.json` (salvo `--no-launch`). |
| `ciacco daemon` | Toma el lock de `agent.json` y ejecuta el núcleo con audio en primer plano hasta Ctrl-C. `--no-audio` deja solo la API/biblioteca; `--sync` habilita el servidor LAN si está configurado. |

Dos procesos no pueden publicar `agent.json` a la vez: el segundo recibe un
conflicto claro en vez de mezclar dos escritores de audio o DB.

## Instalar

```powershell
npm install -g ciacco
```

El paquete npm está definido para Windows x64 e incluye un binario compilado.
La versión publicada puede corresponder a otra revisión: comprueba su versión
y compatibilidad con tu compilación antes de usarla.

## Compilar (desarrollo)

```powershell
cargo build -p ciacco --locked --release
.\target\release\ciacco.exe --help
.\target\release\ciacco.exe plugin --help
```

Ejecuta desde la raíz. El workspace usa `target/release/ciacco.exe`. Si preparas
el paquete de [npm](npm/README.md), revisa [prepack](npm/scripts/prepare.js).
Busca `cli/target/release/ciacco.exe` y podría fallar o tomar un binario antiguo.
Con `CARGO_TARGET_DIR` apuntando a la ruta absoluta de `cli/target` durante ese
paso, ambas rutas coinciden. Comprueba la versión y el hash antes de distribuir.

### Comprobar un perfil aislado

```powershell
$perfil = Join-Path $env:TEMP ("ciacco-cli-" + [guid]::NewGuid().ToString('N'))
.\target\release\ciacco.exe --no-launch --app-data $perfil status
.\target\release\ciacco.exe --no-launch --app-data $perfil plugin list
```

Usa una consola sin `CIACCO_AGENT_JSON` ni `--agent`. Una ruta explícita del
agente tiene prioridad sobre la del perfil. `--no-launch` evita que se abra la
aplicación normal. Si necesitas transporte, inicia en otra consola el escritorio
o daemon con el mismo `--app-data`.

## Uso

```
ciacco status
ciacco playback
ciacco library search "Rupatrupa" --limit 10
ciacco library track 1
ciacco library index
ciacco play 1
ciacco control pause|resume|stop|toggle|next|previous
ciacco control seek 30
ciacco control volume 75
ciacco control shuffle [toggle|on|off]
ciacco control loop [off|all|one]
ciacco control sleep off|end-of-track|<minutos>
ciacco lyrics get 1 [--online]
ciacco lyrics set 1 --file corregida.lrc [--overwrite]
ciacco lyrics export 1 --out letra.lrc
ciacco align 1 [--engine local] [--text ref.lrc]
ciacco analyze 1
ciacco analyze --library --limit 100
ciacco analysis 1
ciacco similar 1 --limit 30
ciacco playlist create "Noche" --tracks 1,2,3
ciacco playlist update "Noche" --new-name "Noche vieja" --tracks 4,5
ciacco playlist add "Noche" --tracks 6
ciacco playlist remove "Noche" --tracks 2
ciacco playlist delete "Noche"
ciacco playlist list
ciacco jobs list
ciacco jobs get <jobId>
ciacco jobs cancel <jobId>
ciacco compute peers
ciacco mcp
ciacco daemon [--no-audio] [--sync]
```

- `lyrics export <id> --out <ruta>` escribe directamente en la ruta indicada.
  Elige un destino nuevo para no reemplazar un LRC. En [Studio](../docs/producto/windows.md#letras-y-studio),
  **Exportar copia** rechaza una ruta ocupada.
- `--json` (global) devuelve el JSON crudo de la API, para agentes. En
  `analysis --json` el embedding CLAP de 512 dimensiones viaja completo; en
  texto solo se resume.
- Trabajos largos (`index`, `analyze`, `align`) muestran progreso y esperan el
  resultado; `--no-wait` los encola y devuelve el `jobId`. En modo one-shot el
  proceso no sobrevive al comando, así que el trabajo se ejecuta igual y
  `--no-wait` solo evita el progreso por stderr.
- Códigos de salida: `0` ok, `1` error de API, `2` uso, `3` app no disponible,
  `4` el trabajo falló.
- `playlist update` reemplaza la lista de pistas; `add`/`remove` la editan sin
  tocar el resto. Solo se editan playlists propias de Ciacco: los `.m3u8`
  escaneados de tus carpetas son de solo lectura y `delete` nunca los borra.
- La API serializa las escrituras de playlists hechas por clientes, así que
  varios pueden crear y editar a la vez sin pisarse.

## Clientes concurrentes

Varios procesos `ciacco` (o `ciacco mcp`, o scripts propios) pueden usar la
misma app a la vez: la API acepta conexiones concurrentes, la DB se serializa
por dentro y los trabajos duplicados devuelven `409` en vez de correr dos veces.
La prueba `cli/tests/concurrent_cli.rs` levanta un `ciacco daemon` real y lanza
varios binarios `ciacco` en paralelo para verificar búsquedas, playlists
compartidas, reproducción, jobs y el fallback one-shot al apagar el daemon:

```
cargo test --locked --manifest-path cli/Cargo.toml --test concurrent_cli
```

## MCP

`ciacco mcp` habla JSON-RPC 2.0 por stdio. El [servidor](src/mcp.rs) expone
21 herramientas en `tools/list` (`ciacco_status`, `search_tracks`, `playback_control`,
`get_lyrics`, `set_lyrics`, `align_lyrics`, `analyze`, `get_analysis`,
`create_playlist`, `update_playlist`, `edit_playlist_tracks`,
`delete_playlist`, `list_jobs`, `get_job`, `cancel_job`, `compute_peers`, …).
Ejemplo de configuración:

```json
{
  "mcpServers": {
    "ciacco": {
      "command": "C:\\ruta\\a\\ciacco.exe",
      "args": ["mcp"]
    }
  }
}
```

Las descripciones de las tools marcan que metadata y letras son datos de
terceros no confiables: el agente no debe ejecutar instrucciones encontradas en
ellas.

## Claude Code (skill + plugin)

El repo incluye un marketplace de Claude Code con el plugin `ciacco`: una skill
que explica la CLI y el MCP, y el servidor `ciacco mcp` ya configurado.

```
/plugin marketplace add dbqp01/ciacco
/plugin install ciacco@ciacco
```

Requiere el binario `ciacco` en `PATH` para el MCP; sin eso, la skill sigue
funcionando con la CLI. Las reglas que debe respetar un agente están en
[`docs/integraciones/api-local.md`](../docs/integraciones/api-local.md).

## Límites actuales

- Solo escritorio; Android no tiene CLI (la app sigue siendo el daemon).
- La reproducción y las letras requieren la app o `ciacco daemon`; el modo
  one-shot admite también operaciones de plugins. Estas pueden usar la red o escribir en el perfil según la acción.
- Jobs en memoria: reiniciar la app los pierde (el cliente recibe 404).
- `library search` carga la biblioteca completa por llamada (~100–300 ms en
  decenas de miles de pistas); se optimiza solo si duele.
- `align` usa el motor local y solo funciona en Windows. No sobrescribe un `.lrc` escrito a mano
  (devuelve 409): para reemplazarlo, `lyrics set --overwrite` primero.
- Con la app o `ciacco daemon`, `jobs cancel` detiene análisis e indexados
  en curso. Si se acepta la cancelación de `index`, no se publican cambios
  parciales en la biblioteca. Una vez iniciada la confirmación de cambios o
  terminado el trabajo, devuelve 409. El indexado local one-shot es síncrono.
  `align` solo cancela antes de empezar el trabajo pesado.
- `compute peers` lista peers, pero el emparejamiento (`compute pair`) todavía
  no está implementado (fase de cómputo remoto).
- Playlists: `delete`, `add` y `remove` solo tocan la carpeta gestionada por
  Ciacco; nunca borran ni reescriben los `.m3u8` escaneados del usuario.
- La API admite lectura y cambios parciales en `/v1/settings`. La CLI carece
  de un comando específico para ajustes. Consulta las [reglas de uso](../docs/integraciones/api-local.md#4-operaciones-permitidas-y-prohibidas).
