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
| FFI Android | `crates/android-ffi/` | Puente UniFFI + audio JNI |
| Escritorio | `crates/desktop-ui/` | Shell Rust nativo de Windows (winit, Direct2D, DirectWrite, D3D11/DXGI) |
| Android v5 | `devices/` | App Jetpack Compose + Kotlin |
| CLI y MCP del reproductor | `cli/` | Cliente HTTP loopback y modo one-shot |
| Plugins | `plugins/` | Proveedores `internet-radio` (incluido) y `audius` (piloto histórico); `ciacco/` configura el MCP del reproductor y su skill, no una fuente musical |
| Bench | `bench/` | Arnés de rendimiento y prototipos; ver `bench/README.md` |
| Scripts | `scripts/` | MCP de desarrollo, empaquetado y validación del APK |

La referencia histórica de Tauri/Svelte queda en la etiqueta `v4.6.2`.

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
- Escritorio: `crates/desktop-ui/` → `CiaccoCore` mediante llamadas Rust directas. Si cambia un contrato, actualiza las capas afectadas a la vez.
- Android: Compose → UniFFI (`crates/android-ffi/`) → `ciacco-core`. Los bindings
  Kotlin generados se versionan en `devices/`.
- Para tests/CI y QA visual usa perfiles temporales o fixtures sintéticos. Para
  mediciones locales de rendimiento puedes copiar un perfil real (biblioteca de
  campo) a una ruta ignorada (`target/...` o `%TEMP%`), sin modificar el
  original ni versionar la copia; si incluye `agent.json`, tokens o cookies, no
  los uses ni los publiques. Deja el repo sin rastro de datos personales. Ver
  `docs/desarrollo/flujo.md`.
- Usa Cargo con el perfil apropiado y no ejecutes builds pesados simultáneos. Para rendimiento usa solo Release.
- No hagas commits, ramas, instaladores ni releases salvo pedido explícito.
- Registra cada cambio significativo en [Cambios de v5](docs/cambios.md)
  siguiendo la [regla de documentación](docs/README.md#qué-documentar). Las
  correcciones y los retoques visuales rutinarios quedan fuera.

## Comprobaciones frecuentes

El runbook completo con modos y criterios está en `docs/verificacion-v5.md`.

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked
cargo test --workspace --locked
```

Para escritorio, UI, smoke, empaquetado, modelos, Android y benches usa ese runbook.
El bench se mide con `bench/README.md` y nunca sustituye las pruebas de correctitud.

## Referencia histórica y publicación

- Consulta `git show v4.6.2:README.md` o `git ls-tree -r v4.6.2 -- src src-tauri` solo como referencia.
- Un push normal a `main` verifica sin publicar. Consulta el [workflow nativo](.github/workflows/ci.yml) antes de publicar; no crees etiquetas sin autorización explícita. No presupone firma Authenticode ni aceptación en hardware; consulta [distribución](docs/verificacion/distribucion.md).
- El remoto es `origin` (`dbqp01/ciacco`), con `main` como rama de desarrollo.
