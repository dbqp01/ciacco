# Ciacco v5

**En desarrollo.** Windows x64 usa el shell nativo Rust. Android comparte el núcleo y se valida por separado. El árbol Qt y el sitio Astro se retiraron; las mediciones y capturas de ese corte se conservan únicamente como antecedentes.

[Qué cambió](cambios.md) · [Qué falta](../ROADMAP.md) · [Qué se ha comprobado](verificacion/aceptacion.md)

## Por dónde empezar

| Necesito | Referencia |
|---|---|
| Usar el reproductor o editar una letra | [Windows y Studio](producto/windows.md) · [Diseño y accesibilidad](producto/diseno.md) |
| Encontrar código y depurar un cambio | [MCP de desarrollo e iteración local](desarrollo/flujo.md) · [Arquitectura](desarrollo/arquitectura.md) |
| Completar los recorridos de la interfaz Rust | [Plan de paridad funcional y responsabilidades del core](desarrollo/plan-ui-rust.md) |
| Compilar | [Windows](../crates/desktop-ui/README.md) · [Android](../devices/README.md) · [CLI](../cli/README.md) |
| Integrar un servicio | [Plugins](integraciones/plugins.md) · [Proveedores instalables](integraciones/proveedores.md) |
| Entender la ficha de artista híbrida | [Ola 3: biblioteca y fuentes](desarrollo/biblioteca-y-fuentes.md) |
| Automatizar el reproductor | [API local, CLI y MCP del reproductor](integraciones/api-local.md) |
| Investigar la reproducción compartida | [Sala experimental](desarrollo/sala-lan.md) |
| Verificar un cambio | [Comandos por tipo de cambio](verificacion-v5.md) · [Resultados por revisión](verificacion/resultados.md) |
| Medir o distribuir | [Rendimiento](verificacion/rendimiento.md) · [Distribución en Windows](verificacion/distribucion.md) |
| Entender la migración histórica a Rust | [Contratos de renderizado](desarrollo/contratos-renderer.md) · [Shell nativo Rust](../crates/desktop-ui/README.md) · [Resultados del corte](verificacion/resultados.md#shell-nativo-rust--23-de-diciembre-de-2026) |

## Qué documentar

**Cada cambio significativo se documenta en la misma entrega.** Añade una entrada
breve en [Cambios de v5](cambios.md) y enlaza el documento que explica
cómo funciona. Corrige ese documento si cambió el uso o el contrato. Agrupa
los commits de una misma función en una sola entrada.

- **Incluye** funciones nuevas o retiradas, cambios de flujo, permisos, datos, compatibilidad, contratos, comandos y decisiones técnicas duraderas que afecten al trabajo de otros.
- **Omite** correcciones que restauran el comportamiento previsto, retoques de diseño, refactorizaciones internas y ajustes de rendimiento sin consecuencias externas. Si cambian un requisito, una acción o un contrato, sí se registran.
- **Anota** fecha, área, efecto y enlace al detalle. Si alguien debe migrar datos o cambiar un comando, explica cómo. Las propuestas van a la hoja de ruta y las mediciones al registro de pruebas.

Cambiar el color del botón de actualización no requiere entrada. Exigir
un permiso nuevo para actualizar un plugin sí la requiere.

## Identificar una compilación

Consulta las versiones del [núcleo](../crates/ciacco-core/Cargo.toml), [escritorio Rust](../crates/desktop-ui/Cargo.toml) y [Android](../devices/app/build.gradle.kts); son versiones de componentes, no necesariamente la versión de distribución. La [distribución de Windows](verificacion/distribucion.md) identifica la descarga publicada. Que `main` conserve ese número no significa que sus cambios ya estén en el instalador.

Desde la raíz, usa `git status -sb` y `git log -1 --oneline`. Para un ensayo
registra los cambios locales y el SHA-256 del ejecutable en la [plantilla](verificacion-v5.md#plantilla-de-reporte).
Un resultado anterior identifica únicamente el binario que se probó.
