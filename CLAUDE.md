# Ciacco — orientación para Claude Code

La fuente de verdad del repositorio es `AGENTS.md` y el índice `docs/README.md`.
Léelos antes de trabajar; este archivo solo resume lo imprescindible.

## Rama y objetivo activo

- Rama activa: **v5** (`ciacco-core 5.0.0-alpha.0`).
- v5 = Rust puro (`crates/ciacco-core`) + FFI (`desktop-ffi` con `cxx`,
  `android-ffi` con UniFFI) + escritorio Qt 6.12.1/QML (`desktop/`) + Android Jetpack
  Compose (`devices/`) + CLI/MCP (`cli/`).
- `src/` y `src-tauri/` son la app pública **4.6.2** (Tauri 2 + Svelte 5) y la
  **referencia de producto y diseño** de v5: el objetivo es un estilo similar o casi
  idéntico, mejorado y con features nuevas. Consulta su UX, textos, flujos y capturas;
  no copies su IPC Tauri/Svelte ni migres su SQLite, `localStorage` o protocolo sync.
  Modifica 4.6.x solo si la tarea lo pide explícitamente.

## Dónde mirar

| Tema | Documento |
|---|---|
| Índice y estado | `docs/README.md` |
| Arquitectura y flujos actuales | `docs/arquitectura.md` |
| Plan maestro v5 | `docs/plan-core-desktop-devices.md` |
| Estado verificado de producto | `docs/checklist-producto-1.0.md` |
| Comandos y modos de comprobación | `docs/verificacion-v5.md` |
| Qué sí, qué no y revisión visual | `docs/buenas-practicas.md` |
| Plugins, sidecars y licencias | `docs/plugins.md` |
| API/CLI/MCP para agentes | `docs/reglas-uso-agentico.md` |
| Estándares de UI y rendimiento | `docs/estandares-skills-por-capa.md` |

## Reglas prácticas

- Revisa `git status`; hay varios agentes trabajando y no debes revertir cambios
  ajenos.
- `ciacco-core` es puro: sin Tauri, Qt, QML, `HWND` ni JNI de Activities.
- Contrato escritorio: QML (`desktop/qml/Store.qml`) → `CoreBridge`
  (`desktop/src/core_bridge.*`) → `desktop-ffi` (`crates/desktop-ffi/src/lib.rs`) →
  `CiaccoCore`. Cambia las capas afectadas a la vez.
- No midas rendimiento con Debug: usa Release. No ejecutes builds Debug y Release a la
  vez (comparten `target/cxxbridge`).
- Las pruebas/CI usan perfiles temporales o fixtures sintéticos. Para medir
  rendimiento local puedes copiar un perfil real a una ruta ignorada
  (`desktop/build*/...` o `%TEMP%`), sin modificar el original ni versionar la
  copia; no uses ni publiques `agent.json`, tokens o cookies. Ver
  `docs/buenas-practicas.md`.
- No hagas commits, ramas, instaladores ni releases salvo pedido explícito.
- El smoke de Qt por defecto solo corre `desktop_smoke`; para `desktop_startup` y
  `desktop_ui` hay que configurar `-DCIACCO_UI_TESTS=ON` (ver runbook).

## Comandos rápidos

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo test --workspace --locked
```

Escritorio, UI, smoke, empaquetado, Android, modelos y benches: usar
`docs/verificacion-v5.md`. Benches: `bench/README.md`.

## Referencia 4.6.2 (diseño/UX; tocar solo en tareas explícitas de esa versión)

- `npm run check`, `npm test`,
  `cargo test --manifest-path src-tauri/Cargo.toml`.
- Usar `npm run tauri`, no `cargo tauri`.
- `.github/workflows/desktop-release.yml` y `android-apk.yml` son de 4.6.x; el gate
  v5 es `.github/workflows/ci.yml`.
- Remoto: `origin` (`dbqp01/ciacco`).
- Archivos locales que no se commitean: `.claude/settings.local.json`,
  `.serena/project.local.yml`, `.serena/cache/`.
