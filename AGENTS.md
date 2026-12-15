# Ciacco — guía para agentes

Lee esto antes de tocar el repo. La línea de desarrollo es **v5** (este snapshot: core `5.0.0-alpha.1`).
La app pública **4.6.2** (Tauri 2 + Svelte 5, en `src/`, `src-tauri/`, `package.json`,
`README.md` y `ROADMAP.md`) es la **referencia de producto, diseño y comportamiento**
de v5: v5 busca un estilo visual y una experiencia similares o casi idénticos,
mejorándolos y añadiendo features nuevas. No copies su arquitectura Tauri/Svelte ni
migres su SQLite, `localStorage` o protocolo sync; v5 es una implementación nativa
limpia.

## Empieza aquí

| Necesitas | Documento |
|---|---|
| Índice, estado y qué documento manda | `docs/README.md` |
| Mapa real de capas, módulos, modelos y flujos | `docs/arquitectura.md` |
| Qué está verificado de producto | `docs/checklist-producto-1.0.md` |
| Cómo comprobar y cómo medir | `docs/verificacion-v5.md` |
| Qué sí, qué no y revisión visual | `docs/buenas-practicas.md` |
| Plugins, sidecars y frontera de licencias | `docs/plugins.md` |
| Reglas de uso de API/CLI/MCP | `docs/reglas-uso-agentico.md` |
| Estándares de UI, color y presupuestos | `docs/estandares-skills-por-capa.md` |

Un `[ ]` en el checklist significa **no verificado end-to-end**, no necesariamente
sin implementar. No marques `[x]` por compilar: hace falta evidencia del recorrido.

## Mapa del repo (v5)

| Área | Ruta | Responsabilidad |
|---|---|---|
| Core Rust puro | `crates/ciacco-core/` | Audio/DSP, player, SQLite, settings, sync, ML, plugins, API loopback |
| FFI escritorio | `crates/desktop-ffi/` | Puente `cxx` + SMTC, Discord, updater |
| FFI Android | `crates/android-ffi/` | Puente UniFFI + audio JNI |
| Escritorio | `desktop/` | Shell Qt 6.12.1 / QML / C++17 |
| Android v5 | `devices/` | App Jetpack Compose + Kotlin |
| CLI y MCP | `cli/` | Cliente HTTP loopback y modo one-shot |
| Plugins de ejemplo | `plugins/` | `internet-radio` (limpio), `audius` (piloto opt-in) |
| Bench | `bench/` | Arnés de rendimiento y prototipos; ver `bench/README.md` |
| Scripts | `scripts/` | Quick tests QML, empaquetado, chequeo APK, utilidades |

Fuera del workspace Cargo: `src-tauri/` es la app de referencia 4.6.2.

## Reglas de trabajo

- Hay varios agentes en paralelo. Revisa `git status` y no reviertas cambios ajenos.
  Mantén el diff acotado a tu tarea.
- `ciacco-core` es puro: sin Tauri, Qt, QML, `HWND`, JNI de Activities ni rutas
  hardcodeadas de plataforma.
- Escritorio: QML (`desktop/qml/Store.qml`) → `CoreBridge`
  (`desktop/src/core_bridge.*`) → `desktop-ffi` (`crates/desktop-ffi/src/lib.rs`)
  → `CiaccoCore`. Si cambia un contrato, actualiza las capas afectadas a la vez.
- Android: Compose → UniFFI (`crates/android-ffi/`) → `ciacco-core`. Los bindings
  Kotlin generados se versionan en `devices/`.
- Para tests/CI y QA visual usa perfiles temporales o fixtures sintéticos. Para
  mediciones locales de rendimiento puedes copiar un perfil real (biblioteca de
  campo) a una ruta ignorada (`desktop/build*/...` o `%TEMP%`), sin modificar el
  original ni versionar la copia; si incluye `agent.json`, tokens o cookies, no
  los uses ni los publiques. Deja el repo sin rastro de datos personales. Ver
  `docs/buenas-practicas.md`.
- No ejecutes builds Debug y Release a la vez: comparten `target/cxxbridge`. Para
  rendimiento, solo Release; Debug enlaza el core sin optimizar y distorsiona.
- No hagas commits, ramas, instaladores ni releases salvo pedido explícito.
- Actualiza la documentación cuando cambie un contrato, un comando o una decisión
  duradera; evita duplicar la misma regla en varios documentos.

## Comprobaciones frecuentes

El runbook completo con modos y criterios está en `docs/verificacion-v5.md`.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo test --workspace --locked
```

Para escritorio, UI, smoke, empaquetado, modelos, Android y benches usa ese runbook.
El bench se mide con `bench/README.md` y nunca sustituye las pruebas de correctitud.

## Referencia 4.6.2 (leer para diseño/UX; modificar solo si la tarea lo pide)

- `README.md`, `ROADMAP.md`, `src/`, `src-tauri/` y `package.json` documentan la app
  4.6.2 publicada y sus decisiones de producto. Úsalos como referencia de features,
  flujos, textos, apariencia y aceptación; no como arquitectura ni estado de v5.
- Comandos: `npm run check`, `npm test`,
  `cargo test --manifest-path src-tauri/Cargo.toml`. Usa `npm run tauri`, no
  `cargo tauri`.
- `.github/workflows/desktop-release.yml` y `android-apk.yml` son flujos legacy
  4.6.x. El gate v5 es `.github/workflows/ci.yml`. Antes de etiquetar una release v5,
  revisa que los workflows legacy no se disparen sobre el tag.
- El remoto es `origin` (`dbqp01/ciacco`).
