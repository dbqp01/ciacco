# Cambios significativos de Ciacco v5

Este registro reúne cambios que afectan al uso, la integración o el desarrollo.
Sigue la [regla de documentación](README.md#qué-documentar). Los [resultados de pruebas](verificacion/resultados.md) identifican la revisión comprobada. Los cambios de `main` posteriores al tag no forman parte de la última descarga publicada.

## Después de v5.0.1 · 22 de diciembre de 2026

- **Saltos y búfer de audio.** Un seek sobre un búfer lleno reanuda con las muestras nuevas en vez de silencio, y el fundido tolera dispositivos de búfer grande. Un cambio de ReplayGain mientras el vaciado está pendiente ya no escala dos veces el audio nuevo. La posición buscada se guarda en la sesión tras una pausa breve, no en cada gesto del deslizador.
- **Biblioteca y plugins sin conexión.** Sin internet, la barra de proveedores y las portadas externas dejan de consultar la red. Los álbumes remotos conservan identidad por fuente e identificador aunque compartan clave local vacía y muestran el recuento de pistas que anuncia el proveedor. Las listas virtuales reciclan filas retirando menús y foco transitorios, y los efectos ambientales se pausan con la ventana minimizada, oculta o sin foco.
- **Lectura en Artistas.** «Leer más» y «Leer menos» despliegan el mismo texto, con sus párrafos y su fuente, sin salir del catálogo. «Ver ficha» sigue siendo una acción independiente. Ver [cómo leer la biografía](producto/windows.md#leer-la-biografía-de-un-artista).
- **Ventana de escritorio.** El tamaño mínimo se adapta al área útil del monitor en vez de exigir 620 px lógicos de alto. En pantallas cortas se puede usar la ventana sin que la barra de tareas tape el reproductor. Ver la [comparación al 200 %](desarrollo/biblioteca-y-fuentes.md#lectura-de-la-ficha-de-biblioteca).
- **Artistas en escritorio.** La ficha mantiene las canciones locales mientras llegan las fuentes verificadas. Un nombre compartido no mezcla dos artistas: se exige una copia mapeada o dos lanzamientos corroborados. Sin conexión se conserva la biblioteca y, si existe, el catálogo público verificado, sin cargar imágenes externas. La base se actualiza automáticamente a la versión 8 sin convertir las coincidencias antiguas por nombre en vínculos. Ver [qué cubre la ficha y qué queda pendiente](desarrollo/biblioteca-y-fuentes.md#corte-entregado).
- **Consultas de artista.** Al cambiar de ficha, las consultas obsoletas dejan de esperar al proveedor HTTP. Las fichas comparten [dos cupos de consulta](desarrollo/biblioteca-y-fuentes.md#corte-entregado) también entre fuentes; la biblioteca sin conexión no espera esos cupos. No cambia el formato de la caché ni hace falta migrar datos.
- **Álbumes locales y de fuentes.** Con plugins activos, **Álbumes → Lanzamientos por año** reúne los lanzamientos que ya tienen año en la biblioteca o en las secciones de las fuentes. No es un calendario de estrenos. Buscar y Biblioteca conservan las ediciones por fuente; al reproducir se prefiere la copia local de cada pista con mapeo exacto, sin cambiar el orden ni quitar repeticiones. **Ver en mi biblioteca** exige corroborar la edición completa. Una lista parcial se puede escuchar, pero no guardar como álbum completo.
- **Listas en sincronización LAN.** Si el PC tiene `Mix.m3u` y `Mix.m3u8`, ambos conservan una identidad propia y se reflejan como dos listas UTF-8. No cambia la extensión de los archivos en el PC. Un receptor actualizado conserva sus copias si un servidor antiguo envía identificadores repetidos: actualiza el emisor antes de reintentar. [Prueba de reintento y baja](verificacion/aceptacion.md#sync).
- **Listas locales.** Al crear o reemplazar una lista, los identificadores repetidos conservan el orden y sus anotaciones M3U por aparición. Añadir una pista que ya está en la lista sigue sin duplicarla; **Guardar cola** conserva solo la primera aparición de cada ruta exacta. Ver el [contrato de listas](integraciones/api-local.md#listas-y-ocurrencias).
- **Verificación de rendimiento.** Además del [banco de biblioteca visible](../bench/README.md#scroll-y-latencia-del-escritorio-visible-sin-audio), el [banco de Artistas](../bench/windows-artist.ps1) mide la portada visible y la respuesta de la ficha con un proveedor sintético lento, fallido o sin conexión. La [comparación Release](verificacion/rendimiento-ola5.md) usa la misma carga de biblioteca que la [línea base](verificacion/rendimiento-ola2.md).
- **Teclado de escritorio.** Tab y Mayús+Tab no recorren controles de la ventana principal. Espacio pausa o reanuda también después de clicar Letra o Cola; en un editor sigue escribiendo. La [prueba de atajos](../desktop/tests/quick/tst_shortcuts.qml) cubre búsqueda y ecualizador. El icono nativo de Windows se incorpora al ejecutable y el empaquetador comprueba su presencia. Ambos cambios están en `main`, no en el instalador de v5.0.1.
- **Publicación.** El [workflow nativo](../.github/workflows/ci.yml) indica a GitHub CLI el repositorio de destino sin depender de un checkout en el job de publicación. El CI de `main` no publica de nuevo ni vuelve a probar el paso exclusivo de tags.

## v5.0.1 · 22 de diciembre de 2026

- **Windows x64.** La [release v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) incluye instalador, portable y `SHA256SUMS.txt` del [run del tag](https://github.com/dbqp01/ciacco/actions/runs/50976087505). Los jobs de Rust, Windows y Android pasaron; el job de publicación falló y los archivos se publicaron después. No incluye APK de usuario ni acredita firma de Windows.
- **Artistas.** La [ficha híbrida de escritorio](../desktop/tests/quick/tst_artist_hybrid.qml) puede incorporar pistas y álbumes de una fuente corroborada para el artista local; el nombre solo no justifica unir homónimos. La colección local sigue disponible sin conexión.
- **Iteración local.** Hay comprobaciones dirigidas de audio y controles QML con `scripts/dev.py`; no sustituyen el [runbook de verificación](verificacion-v5.md).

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
