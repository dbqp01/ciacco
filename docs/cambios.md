# Cambios significativos de Ciacco v5

Este registro reúne cambios que afectan al uso, la integración o el desarrollo.
Sigue la [regla de documentación](README.md#qué-documentar). Los [resultados de pruebas](verificacion/resultados.md) identifican la revisión comprobada. Los cambios de `main` posteriores al tag no forman parte de la última descarga publicada.

## 25 de diciembre de 2026 — consolidación del escritorio Rust

- **Arquitectura de distribución.** Se retiran el shell Qt/C++/QML, su puente de escritorio y el sitio Astro. Windows usa `ciacco-desktop-ui` con el core Rust directamente; Android conserva UniFFI, la CLI su API local y el bridge su proceso separado. Véanse [arquitectura](desarrollo/arquitectura.md) y [verificación](verificacion-v5.md). El retiro no certifica paridad completa ni una release nueva; las pruebas de Qt y sus métricas anteriores son evidencia histórica, no gates del shell actual.

## 25 de diciembre de 2026

- **Interfaz Rust · estabilización de recorridos y rendimiento.** La interfaz
  nativa de [`crates/desktop-ui`](../crates/desktop-ui/README.md) corrige el
  detalle de artistas con identidad estable, homónimos, filtro y regreso desde
  álbum; conserva la biblioteca previa ante un fallo de carga y ofrece
  reintento; restaura letras solo en la base de datos sin sobrescribir un
  `.lrc` externo divergente ni sus copias; y permite añadir, quitar, reordenar
  y releer ocurrencias en listas nativas, incluidas las duplicadas, preservando
  `EXTINF`, comentarios, BOM y saltos de línea. El revelado de la letra activa
  avanza por letra según el tiempo de la línea o de las palabras anotadas. Los
  versos inactivos usan blur gaussiano Direct2D cacheado a media resolución, en
  vez de la rejilla de copias que dejaba una trama de puntos.

  La medición final a 1280×800, tema oscuro, volumen 0 y perfil sintético
  aislado reduce la CPU mediana de un núcleo, frente al corte preoptimizado,
  del 15,61 % al 9,65 % en Inicio reproduciendo, del 17,40 % al 8,75 % en Letra
  y del 13,73 % al 9,83 % en Cola; pausa y minimizado quedan en 0,00 %. Letra
  baja de 104,42 a 97,66 MiB privados y de 39,90 a 35,77 MiB de VRAM dedicada,
  con pico privado de 99,43 MiB (antes 105,59). Pasan formato, Clippy del
  workspace, 942 pruebas (3 ignoradas), 56 comprobaciones reales en tres
  arranques y los cuatro smokes 1280×800/960×620 claro/oscuro. La instancia
  real y los perfiles personales no se tocaron; sin commits ni publicación.
  `crates/desktop-ui/measure.ps1` limpia ahora la copia temporal de cada ronda
  (antes solo la última); se verificó con una ronda real sin dejar restos y se
  retiraron 41 copias de QA huérfanas en `%TEMP%`.
  Ver el [shell nativo Rust](../crates/desktop-ui/README.md).

## 24 de diciembre de 2026

- **Interfaz Rust · paridad funcional y CPU bajo demanda.** La interfaz nativa
  de [`crates/desktop-ui`](../crates/desktop-ui/README.md) incorpora resolución
  tipada de letras (intención, permiso global, A→B→A, versiones con rollback y
  restauración DB), conservación del LRC original para no perder líneas sin
  marca de tiempo, ajustes por parche parcial validados y atómicos con efectos
  efectivos, catálogo/orden/búsqueda compartidos en core, listas nativas con
  confirmación y rutas gestionadas reales, cola por ocurrencia en ambas vistas,
  plugins activables y avisos de error sin tumbar la biblioteca. La capa
  Direct2D de Inicio solo se reconstruye cuando cambia su estado visual; los
  pinceles de gradiente se reutilizan y el bucle despierta por demanda (60 Hz
  shell, 45 Hz inmersivo, monitor en transiciones/arrastre, ticks propios de
  Sinestesia a 30/45 Hz y eventos inmediatos), suspendiendo la UI al minimizar.
  Tres rondas Release a 1280×800 con perfil sintético y volumen 0 pasan Inicio
  reproduciendo de 51,59 % a 11,80 % de un núcleo (0,98 % total), Letra de
  24,76 % a 12,14 %, Cola de 29,74 % a 9,21 % y minimizado de 34,43 % a 0,00 %,
  a cambio de ~5 MiB más de RAM/VRAM en Inicio. Pasan 99 pruebas de UI, 697 de
  core (2 ignoradas), 83 comprobaciones reales en copia temporal con tres
  reinicios y los cuatro smokes 1280×800/960×620 claro/oscuro. Siguen
  pendientes plugins completos (instalar/permisos/cuentas), activación real de
  LAN/updater, edición de pistas de listas, accesibilidad y validación externa.
  Ver [shell nativo Rust](../crates/desktop-ui/README.md).
- **Interfaz experimental de Windows.** El [escritorio Rust](../crates/desktop-ui/README.md) reutiliza los iconos de Qt en Direct2D e incorpora filtros de biblioteca, selección de álbum, ajustes y temporizador. El recorrido visual admite `-QtReference` para comparar ambos ejecutables con el mismo perfil sintético.
- **Paridad visual del reproductor Rust.** La interfaz nativa de `crates/desktop-ui` incorpora el estado de reposo de «En reproducción» (portada expandida y controles ocultos), los controles reales de Luz y movimiento, Modo Lite y movimiento reducido, tipografía con pesos y tracking de QML, el ajuste de filas y letra a la referencia, la X operativa de búsqueda lateral y el editor persistente de «Colores personalizados». Dos capas Direct2D para fondo y versos inactivos reducen la CPU medida de Letra de 83,71 % a 20,92 % de un núcleo. En capturas Release con el mismo perfil sintético, el error absoluto medio RGB frente a Qt queda entre 2,41 y 7,84 sobre 255 en 1280 × 800 y 960 × 620, claro y oscuro; pasan las cuatro corridas de smoke, formato, Clippy y 88 pruebas. Tres rondas a 1280 × 800 dejan 70,53 MiB privados en Inicio y 91,50 MiB en Letra (pico 91,91), con 31,08 MiB de VRAM dedicada; la memoria sigue muy por debajo de Qt, pero aún faltan FPS/p95, controles de cola por fila, accesibilidad y plugins completos. Ver [resultados](verificacion/resultados.md#paridad-visual-del-shell-rust--24-de-diciembre-de-2026).

## 23 de diciembre de 2026

- **Laboratorio de interfaz Rust.** El [recorrido local](../bench/rust-renderer/README.md#recorrido-local) verifica la maqueta aislada y genera dos capturas temporales. El reproductor y los perfiles existentes quedan intactos.
- **Comparación gráfica.** El [banco de composición](../bench/arena/README.md) compara seis implementaciones de la misma escena en Windows y registra por separado reposo y animación.
- **Evidencia para migrar o modificar.** El [corte de arquitectura](verificacion/resultados.md#interfaz-rust-frente-a-qt-quick--23-de-diciembre-de-2026) mide el escritorio Qt real, el núcleo aislado y Qt Quick, Direct2D y QPainter sobre la misma escena. Direct2D sobre DXGI cumple el presupuesto; Lite recupera parte del coste pero no el suelo de memoria.
- **Prototipo vertical Rust integrado.** El [primer shell Rust con núcleo y audio reales](../bench/arena/rust-shell/README.md) carga 416 pistas, 104 portadas y letra local, reproduce y pausa sin redibujar. Tres rondas quedan en ~76 MiB privados frente a 295–321 MiB de Qt Quick. Retener las portadas originales suma 234 MiB y borra el margen, así que la caché acotada es requisito. A 60 Hz sostiene 60 FPS; a 144 Hz aún queda en ~109 FPS. Ver [resultados](verificacion/resultados.md#prueba-integrada-en-rust--23-de-diciembre-de-2026). No sustituye todavía al escritorio.
- **Shell nativo Rust, corte parcial.** El [crate `desktop-ui`](../crates/desktop-ui/README.md) integra Inicio, biblioteca local, reproductor, «En reproducción» de dos columnas, letra sincronizada, cola, Ajustes, temas claro/oscuro y Sinestesia con Direct2D/DXGI sin QML ni Qt. Pasan 45 pruebas, formato, Clippy y [smokes Release a 960 × 620 y 1280 × 800](verificacion/resultados.md#shell-nativo-rust--23-de-diciembre-de-2026). Tres rondas a 1536 × 816 dejan el proceso en 64,5 MiB privados en Inicio, 81,4 MiB en «En reproducción» y 82,3 MiB de pico, con 24,5–26,8 MiB de VRAM dedicada. La evidencia respalda la migración incremental, no el reemplazo de Qt: faltan FPS/p95, accesibilidad, plugins completos y recuperación.

- **No me gusta durante la reproducción.** Rechazar la pista en curso avanza una vez. La radio omite sus copias identificadas sin extender el veto al artista o al género. Ver [listas y reacciones](producto/windows.md#listas-y-reacciones-de-invitado).

- **Continuidad del streaming.** Si una pista de la cola no abre, Ciacco vuelve a pedir su URL. Puede pasar a la siguiente si sigue indisponible; se detiene tras tres filas fallidas consecutivas. Si la reproducción se corta a mitad, intenta reanudarla una vez desde la posición escuchada, sin darla por completada. La renovación de una URL cacheada por el proveedor y la posibilidad de buscar esa posición dependen de la fuente. Ver [contrato de plugins](integraciones/plugins.md).
- **Sincronización LAN · protocolo v5.** Actualiza el PC y el teléfono juntos: un cliente v4 ya no empareja ni descarga de un servidor v5. Las descargas compactas exigen el hash parcial anunciado y validan `Content-Range`; el emparejamiento guarda como servidor la URL que respondió de verdad y una vinculación fallida no sustituye la pareja activa. Sólo se aceptan destinos IP privados o `.local`. Ver [aceptación de sync](verificacion/aceptacion.md#sync).
- **Delegación y conexión.** Cancelar una delegación de letras o análisis usa su propio control y no interrumpe la sincronización en curso. Al desactivar internet o perder la conexión se detienen los servicios gestionados y las operaciones con red pendientes fallan sin tocar la reproducción local; al volver, los servicios arrancan según la configuración. Las descargas de plugins ya no bajan de HTTPS a HTTP ni reenvían cabeceras sensibles a otro origen. Ver [plugins](integraciones/plugins.md).
- **Listas locales.** La carpeta gestionada y sus listas rechazan enlaces simbólicos, junctions y rutas que salen de ella, también al listar o crear; el bloqueo de escritura se crea dentro de la carpeta canónica. Leer o editar una lista nunca escribe fuera del directorio de listas. Ver [contrato de listas](integraciones/api-local.md#listas-y-ocurrencias).
- **Escritorio.** Varias instancias pueden entregar archivos a la ventana principal sin bloquearla mientras otra conexión tarda o se corta; un envío grande espera a que el receptor termine de leer antes de salir. Un cambio de ReplayGain a mitad de búfer no mezcla ganancias y un seek durante la reproducción no pierde un aviso de promoción gapless/crossfade pendiente. El estado de Discord sigue siempre el último título capturado, aunque llegue una respuesta antigua. Ver [verificación](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#m2---escritorio-release-gate-local-de-qt).

## Después de v5.0.1 · 22 de diciembre de 2026

- **Saltos y búfer de audio.** Un seek sobre un búfer lleno reanuda con las muestras nuevas en vez de silencio, y el fundido tolera dispositivos de búfer grande. Un cambio de ReplayGain mientras el vaciado está pendiente ya no escala dos veces el audio nuevo. La posición buscada se guarda en la sesión tras una pausa breve, no en cada gesto del deslizador.
- **Biblioteca y plugins sin conexión.** Sin internet, la barra de proveedores y las portadas externas dejan de consultar la red. Los álbumes remotos conservan identidad por fuente e identificador aunque compartan clave local vacía y muestran el recuento de pistas que anuncia el proveedor. Las listas virtuales reciclan filas retirando menús y foco transitorios, y los efectos ambientales se pausan con la ventana minimizada, oculta o sin foco.
- **Lectura en Artistas.** «Leer más» y «Leer menos» despliegan el mismo texto, con sus párrafos y su fuente, sin salir del catálogo. «Ver ficha» sigue siendo una acción independiente. Ver [cómo leer la biografía](producto/windows.md#leer-la-biografía-de-un-artista).
- **Ventana de escritorio.** El tamaño mínimo se adapta al área útil del monitor en vez de exigir 620 px lógicos de alto. En pantallas cortas se puede usar la ventana sin que la barra de tareas tape el reproductor. Ver la [comparación al 200 %](desarrollo/biblioteca-y-fuentes.md#lectura-de-la-ficha-de-biblioteca-histórico-qt).
- **Artistas en escritorio.** La ficha mantiene las canciones locales mientras llegan las fuentes verificadas. Un nombre compartido no mezcla dos artistas: se exige una copia mapeada o dos lanzamientos corroborados. Sin conexión se conserva la biblioteca y, si existe, el catálogo público verificado, sin cargar imágenes externas. La base se actualiza automáticamente a la versión 8 sin convertir las coincidencias antiguas por nombre en vínculos. Ver [qué cubre la ficha y qué queda pendiente](desarrollo/biblioteca-y-fuentes.md#corte-entregado).
- **Consultas de artista.** Al cambiar de ficha, las consultas obsoletas dejan de esperar al proveedor HTTP. Las fichas comparten [dos cupos de consulta](desarrollo/biblioteca-y-fuentes.md#corte-entregado) también entre fuentes; la biblioteca sin conexión no espera esos cupos. No cambia el formato de la caché ni hace falta migrar datos.
- **Álbumes locales y de fuentes.** Con plugins activos, **Álbumes → Lanzamientos por año** reúne los lanzamientos que ya tienen año en la biblioteca o en las secciones de las fuentes. No es un calendario de estrenos. Buscar y Biblioteca conservan las ediciones por fuente; al reproducir se prefiere la copia local de cada pista con mapeo exacto, sin cambiar el orden ni quitar repeticiones. **Ver en mi biblioteca** exige corroborar la edición completa. Una lista parcial se puede escuchar, pero no guardar como álbum completo.
- **Listas en sincronización LAN.** Si el PC tiene `Mix.m3u` y `Mix.m3u8`, ambos conservan una identidad propia y se reflejan como dos listas UTF-8. No cambia la extensión de los archivos en el PC. Un receptor actualizado conserva sus copias si un servidor antiguo envía identificadores repetidos: actualiza el emisor antes de reintentar. [Prueba de reintento y baja](verificacion/aceptacion.md#sync).
- **Listas locales.** Al crear o reemplazar una lista, los identificadores repetidos conservan el orden y sus anotaciones M3U por aparición. Añadir una pista que ya está en la lista sigue sin duplicarla; **Guardar cola** conserva solo la primera aparición de cada ruta exacta. Ver el [contrato de listas](integraciones/api-local.md#listas-y-ocurrencias).
- **Verificación de rendimiento.** Además del [banco de biblioteca visible](https://github.com/dbqp01/ciacco/blob/473bc137/bench/README.md#scroll-y-latencia-del-escritorio-visible-sin-audio), el [banco de Artistas](https://github.com/dbqp01/ciacco/blob/473bc137/bench/windows-artist.ps1) mide la portada visible y la respuesta de la ficha con un proveedor sintético lento, fallido o sin conexión. La [comparación Release](verificacion/rendimiento-ola5.md) usa la misma carga de biblioteca que la [línea base](verificacion/rendimiento-ola2.md).
- **Teclado de escritorio.** Tab y Mayús+Tab no recorren controles de la ventana principal. Espacio pausa o reanuda también después de clicar Letra o Cola; en un editor sigue escribiendo. La [prueba de atajos](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_shortcuts.qml) cubre búsqueda y ecualizador. El icono nativo de Windows se incorpora al ejecutable y el empaquetador comprueba su presencia. Ambos cambios están en `main`, no en el instalador de v5.0.1.
- **Publicación.** El [workflow nativo](../.github/workflows/ci.yml) indica a GitHub CLI el repositorio de destino sin depender de un checkout en el job de publicación. El CI de `main` no publica de nuevo ni vuelve a probar el paso exclusivo de tags.

## v5.0.1 · 22 de diciembre de 2026

- **Windows x64.** La [release v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) incluye instalador, portable y `SHA256SUMS.txt` del [run del tag](https://github.com/dbqp01/ciacco/actions/runs/50976087505). Los jobs de Rust, Windows y Android pasaron; el job de publicación falló y los archivos se publicaron después. No incluye APK de usuario ni acredita firma de Windows.
- **Artistas.** La [ficha híbrida de escritorio](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_artist_hybrid.qml) puede incorporar pistas y álbumes de una fuente corroborada para el artista local; el nombre solo no justifica unir homónimos. La colección local sigue disponible sin conexión.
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
