# Cambios significativos de Ciacco v5

Este registro reúne cambios que afectan al uso, la integración o el desarrollo.
Sigue la [regla de documentación](README.md#qué-documentar). Los [resultados de pruebas](verificacion/resultados.md) identifican la revisión comprobada. Las entradas de esta sección no certifican una publicación.

## En desarrollo

### 20 de diciembre de 2026

- **Repositorio.** La app Tauri/Svelte y sus flujos de empaquetado salen de `main`. El código histórico queda en `v4.6.2`; el CI nativo de Windows y Android sigue en `main`.

- **Integridad y reproducción.** Una lectura incompleta ya no se interpreta como un borrado durante la sincronización. Vaciar la cola devuelve un error si la sesión no se puede guardar. El motor distingue los errores de decodificación del fin de pista y atiende la pausa mientras espera un paquete HTTP. Ver [arquitectura](desarrollo/arquitectura.md).

- **Gustos y exclusiones.** Corazón para «Me gusta» y «No me gusta» para canciones locales, pistas de plugins y artistas. Consulta [cómo funcionan](producto/windows.md#listas-y-reacciones-de-invitado).
- **Pistas de invitado.** Puedes guardar pistas de servicios compatibles en listas locales. Las reacciones privadas influyen en las siguientes sugerencias automáticas sin escribir en la cuenta del proveedor. Ver [listas y reacciones](producto/windows.md#listas-y-reacciones-de-invitado). Referencias `fc478d14`, `27df2094` y `bacf9441`.
- **Documentación.** El [índice](README.md) agrupa las guías por tarea. Cada cambio significativo se registra aquí junto con el enlace a su guía.
- **Radio de una fuente.** El reproductor puede pedir más recomendaciones antes de agotar la cola. Conserva las inserciones manuales y comprueba que la respuesta siga correspondiendo a la sesión. Ver [condiciones y límites](integraciones/plugins.md#continuidad-de-la-cola-remota) y [flujo de escritorio](desarrollo/arquitectura.md#escritorio). Referencias `b5ad69e0` y `ca8f8567`.
- **Navegación del código.** El MCP local `ciacco_v5` permite encontrar símbolos, referencias y rutas entre QML, C++, Rust y Kotlin. La [CLI de desarrollo](desarrollo/flujo.md#navegar-el-código-con-ciacco_v5) consulta el mismo índice. Herramienta local del árbol de trabajo, independiente del reproductor.

### 19 de diciembre de 2026 · Después del ensayo de Windows

- **Inicio y Buscar.** Inicio agrupa la escucha reciente. Buscar encuentra listas locales y presenta canciones de un artista desde las fuentes compatibles, con paginación. Ver [cómo buscar](producto/windows.md#buscar-música) y el [contrato de proveedores](integraciones/plugins.md). Referencias `c1dd74ba`, `17a77a57` y `82d3cbd8`.
- **Plugins.** Servicios reúne instalados y disponibles. El gestor selecciona versiones compatibles y permite revisar la actualización desde la ficha, incluido el consentimiento cuando corresponde. Ver [fuentes y cuentas](producto/windows.md#fuentes-y-cuentas) y [preparación de proveedores](integraciones/proveedores.md). Referencias `7da4f1fe` y `5c258342`.

El punto de partida de este registro es el [ensayo de `32873af6`](verificacion/resultados.md#evidencia-del-19-de-diciembre-de-2026).
