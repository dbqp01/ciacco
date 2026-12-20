# Ciacco — guía para agentes

Trabaja sobre **Ciacco v5**. Comprueba la rama y la revisión con
`git status -sb` y `git log -1 --oneline`. Empieza por el [índice](docs/README.md)
y la [hoja de ruta](ROADMAP.md). Para cambios entre capas consulta
[Arquitectura](docs/desarrollo/arquitectura.md). En [aceptación](docs/verificacion/aceptacion.md)
una casilla abierta significa que falta evidencia del recorrido. Compilar no basta.

## Mapa del repo (v5)

| Área | Ruta | Responsabilidad |
|---|---|---|
| Core Rust puro | `crates/ciacco-core/` | Audio/DSP, player, SQLite, settings, sync, ML, plugins, API loopback |
| FFI escritorio | `crates/desktop-ffi/` | Puente `cxx` + SMTC, Discord, updater |
| FFI Android | `crates/android-ffi/` | Puente UniFFI + audio JNI |
| Escritorio | `desktop/` | Shell Qt 6.12.1 / QML / C++17 |
| Android v5 | `devices/` | App Jetpack Compose + Kotlin |
| CLI y MCP del reproductor | `cli/` | Cliente HTTP loopback y modo one-shot |
| Plugins de ejemplo | `plugins/` | `internet-radio` (incluido), `audius` (histórico, no incluido) |
| Bench | `bench/` | Arnés de rendimiento y prototipos; ver `bench/README.md` |
| Scripts | `scripts/` | MCP de desarrollo, pruebas QML, empaquetado y validación del APK |
| Sitio independiente | [website/](website/README.md) | Astro con npm y lockfile propios |

Fuera del workspace Cargo: `src-tauri/` es la app de referencia 4.6.2.

## Navegación rápida de v5

Para símbolos y relaciones usa el MCP de desarrollo `ciacco_v5` con `find`,
`refs` y `trace`. Ejecuta `refresh` si falta el índice o está desactualizado.
[Instalación y CLI alternativa](docs/desarrollo/flujo.md#navegar-el-código-con-ciacco_v5).
Para literales usa `rg -n`. Contrasta la ruta estática con el código y las pruebas.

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
  `docs/desarrollo/flujo.md`.
- No ejecutes builds Debug y Release a la vez: comparten `target/cxxbridge`. Para
  rendimiento, solo Release; Debug enlaza el core sin optimizar y distorsiona.
- No hagas commits, ramas, instaladores ni releases salvo pedido explícito.
- Registra cada cambio significativo en [Cambios de v5](docs/cambios.md)
  siguiendo la [regla de documentación](docs/README.md#qué-documentar). Las
  correcciones y los retoques visuales rutinarios quedan fuera.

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

- Consulta `git show v4.6.2:README.md`, `src/` y `src-tauri/` para comparar la experiencia. No copies la arquitectura Tauri/Svelte ni migres su SQLite, `localStorage` o protocolo de sincronización.
- Comandos: `npm run check`, `npm test`,
  `cargo test --manifest-path src-tauri/Cargo.toml`. Usa `npm run tauri`, no
  `cargo tauri`.
- El [CI nativo](.github/workflows/ci.yml) bloquea la publicación automática de v5.
  Antes de etiquetar revisa [los flujos de entrega](docs/verificacion-v5.md#qué-exige-el-ci)
  y confirma que los de Tauri sigan limitados a v4.
- El remoto es `origin` (`dbqp01/ciacco`).
