# Bancos y mediciones

El shell vigente de Windows es `ciacco-desktop-ui`, nativo Rust. El escritorio Qt se retiró; los bancos Qt, sus scripts y sus resultados se mantienen aquí solo como experimentos históricos, no como receta para medir el producto actual.

## Medir el escritorio actual

1. Compilar Release: `cargo build --release -p ciacco-desktop-ui --locked`.
2. Preparar un perfil **sintético** con audio y portadas de prueba, fuera del repo o bajo una ruta ignorada. Nunca guardar tokens, cookies, `agent.json` o datos personales.
3. Ejecutar [smoke y measure del shell](../crates/desktop-ui/README.md) en ventana visible, mismo equipo, DPI, Hz, tema y efectos. Hacer tres rondas alternadas A/B cuando haya un candidato.
4. Registrar mediana y rango para arranque, aperturas, scroll, regreso, CPU, RAM privada/WS, VRAM, intervalos de frame y p95 si se instrumentaron. No inferir FPS desde CPU, ni rendimiento audiovisual desde un mock.
5. Conservar revisión, SHA-256 del binario, fixture, escala, SO, GPU y límites en [resultados](../docs/verificacion/resultados.md). La salida física y Android se prueban aparte.

## Otros bancos (experimentales/históricos)

| Ruta | Alcance |
|---|---|
| [arena](arena/README.md) | Comparativa de composición de una escena controlada y [shell integrado histórico](arena/rust-shell/README.md); no constituye la app de distribución. |
| [rust-renderer](rust-renderer/README.md) | Maqueta interactiva Windows con reloj simulado. |
| [native](native/README.md), [mock](mock/README.md), [effects](effects/README.md) | Experimentos Qt/QML de cortes anteriores; requieren su entorno histórico. |
| [mobile](mobile/README.md) | Prototipo móvil histórico; el APK actual es Compose. |

## Plantilla

```text
Fecha / revisión / binario SHA-256 / perfil de build:
Máquina / SO / GPU / resolución / DPI / Hz:
Fixture y escenario:
Medidas (cada ronda / mediana / rango):
FPS, p95 y frame máximo (si se midieron):
RAM privada / Working Set / VRAM / CPU:
No cubierto / límites:
```

El protocolo y los datos de las olas previas se conservan en [rendimiento](../docs/verificacion/rendimiento.md) y en [resultados por revisión](../docs/verificacion/resultados.md).
