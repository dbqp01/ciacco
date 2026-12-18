# Documentación de Ciacco

Empezar por aquí. Este índice separa lo **vigente** de lo **histórico** para que
ningún agente confunda un plan viejo con instrucciones actuales.

## Estado del repositorio (2026-12-15)

- **Rama activa:** `v5`. Base local: `v5.0.0-alpha.1` (`e6e6ee09`).
- **Consolidación local:** `v5` es la única rama de trabajo. La historia de la
  copia independiente `b17c35f` se conserva en el historial de la rama; sus
  cambios se revisaron y recuperaron selectivamente sobre el árbol posterior,
  que prevalece donde la interfaz o la implementación fueron reemplazadas.
  Esto no acredita que cada comportamiento histórico siga disponible ni que
  la versión Alpha 1 sea estable. Véanse el alcance y las verificaciones.
- **v5 en desarrollo:** `crates/ciacco-core` (Rust puro), `crates/desktop-ffi` (`cxx`),
  `crates/android-ffi` (UniFFI), `desktop/` (Qt 6.12.1 / QML / C++17),
  `devices/` (Jetpack Compose / Kotlin) y `cli/` (`ciacco` + `ciacco mcp`).
- **App pública 4.6.2 como referencia:** Tauri 2 + Svelte 5 en `src/` y `src-tauri/`;
  su documentación de producto es `README.md` y `ROADMAP.md`. Es la referencia de
  **diseño, features, flujos y apariencia** que v5 quiere igualar o superar con un
  estilo similar o casi idéntico, añadiendo mejoras. No se copia su arquitectura
  Tauri/Svelte ni se migra su base de datos, `localStorage` o protocolo sync.
- **v5 es un reinicio limpio:** sin compatibilidad con 4.6.2. La lista de lo
  verificado vive en `docs/checklist-producto-1.0.md`; el código puede existir antes
  de que una casilla esté marcada.

Para agentes: leer también `AGENTS.md` (raíz). Claude Code lee `CLAUDE.md`, que
apunta a esta misma fuente de verdad.

## Lectura mínima vigente

| Documento | Qué fija | Estado |
|---|---|---|
| [Alcance de la primera estable](alcance-v5.md) | Decisiones, límites y pruebas de salida para Windows nativo | Alcance de trabajo, no estado verificado |
| [Filosofía y relato](filosofia-y-relato.md) | Identidad de Ciacco, iconos y gestos para Letras y Sinestesia | Dirección de diseño; gestos por validar |
| `docs/arquitectura.md` | Capas, módulos, modelos, flujos y límites reales de v5 | Vigente |
| `docs/plan-core-desktop-devices.md` | Carta de arquitectura y decisiones de migración v5 | Vigente como plan; el avance está en el checklist |
| `docs/checklist-producto-1.0.md` | Criterios de producto y estado verificado por plataforma | Vigente |
| `docs/verificacion-v5.md` | Modos de comprobación, comandos, criterios y plantilla de reporte | Vigente |
| `docs/buenas-practicas.md` | Qué sí, qué no, flujo de desarrollo, perfiles y revisión visual/código | Vigente |
| `docs/plugins.md` | Tres niveles de conectores, frontera de licencias, contrato y UX objetivo | Vigente |
| `docs/plan-plugins.md` | Detalle de manifiesto, sandbox JS y contrato HTTP | Vigente como especificación; resumen en `docs/plugins.md` |
| `docs/reglas-uso-agentico.md` | Reglas para operar la API loopback, CLI y MCP | Vigente |
| `docs/estandares-skills-por-capa.md` | Estándares de UI nativa, colorimetría, toolchains y presupuestos | Vigente |
| `bench/README.md` | Qué bench es canónico, cuál es histórico y protocolo de medición | Vigente |
| `devices/README.md` | Compilación Android Compose y CI | Vigente |
| `cli/README.md` | Uso de la CLI y MCP | Vigente |
| `desktop/README.md` | Compilación local del shell Qt | Vigente |

## Informes de diagnóstico (vigentes por fecha; no normativos)

| Documento | Uso |
|---|---|
| `docs/auditoria-rendimiento-desktop-2026-12-14.md` | Medición del shell Qt/QML, arreglos aplicados y pendientes de rendimiento; revisar las notas de protocolo (`WorkingSet64` vs `PrivateUsage`, M2/M9 pendientes) |

## Referencia y propuestas (no normativas)

Sirven para ideas y contexto; no describen el estado actual ni obligan a implementar
todo lo que proponen.

| Documento | Uso |
|---|---|
| `docs/mejoras-ciacco-desde-sonora.md` | Backlog candidato de mejoras inspiradas en Sonora, filtrado por licencia MIT |
| `docs/informe-sonora-0.53.md` | Análisis externo de Sonora 0.53 (referencia de producto e ingeniería) |
| `docs/sesiones-y-resonancia.md` | Nota de diseño de Resonancia; conceptos aplicables a v5, no estado v5 |
| `docs/modo-infinito.md` | Idea de reproducción continua (posterior a 4.7); no implementado en v5 |
| `docs/plan-sinestesia-libreria.md` | Propuesta de librería pura de sinestesia con render GPU y núcleo testable; pendiente de bench y decisión |
| `docs/auditoria-plan-2026-12-13.md` | Auditoría previa a la ejecución v5; hallazgos históricos |

## Referencia de producto 4.6.2 (diseño/UX; no es la arquitectura ni el estado v5)

| Documento | Uso y vigencia |
|---|---|
| `README.md`, `ROADMAP.md` | Producto 4.6.2 Tauri/Svelte: features, flujos y estilo a igualar/superar en v5 |
| `docs/plan-rust-nativo.md` | Investigación previa de frameworks; sustituida por `docs/plan-core-desktop-devices.md` |
| `docs/plan-v47.md` | Alcance propuesto para 4.7.0 |
| `docs/plan-agentico.md` | Plan 4.x; la capa agéntica v5 ya vive en `agent_api` + `cli/` |
| `docs/plan-wallpaper-engine.md`, `docs/wallpaper-engine.md` | Implementación 4.6 Tauri; en v5 está diferida a post-v5.0 |
| `docs/plan-streaming-repo.md` | Propuesta de daemon `streamd`; sustituida por el modelo de `docs/plugins.md` |
| `docs/audits/2026-12-04.md` | Auditoría de 4.6.2 |

## Documentos de código que también son fuente de verdad

- `docs/reglas-uso-agentico.md` manda para cualquier agente que opere la app.
- El contrato de plugins se implementa en `crates/ciacco-core/src/plugins/`; si una
  especificación y el código difieren, abre el hueco y corrige el documento.

## Deuda documental conocida

- Los workflows `desktop-release.yml` y `android-apk.yml` siguen siendo de 4.6.x y
  se disparan con tags `v*`. Antes de publicar un tag v5 hay que revisar o retirar
  esos flujos para que no publiquen artefactos Tauri sobre una release v5.
- El `[x]` del checklist solo se actualiza con evidencia ejecutada; no se marca por
  lectura de código.
