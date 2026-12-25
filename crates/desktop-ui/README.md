# Shell nativo Rust de Ciacco

**Shell Windows vigente en desarrollo.** `ciacco-desktop-ui` construye una interfaz de
escritorio Windows sin QML ni Qt sobre
[`ciacco-core`](../ciacco-core/src/lib.rs).
Usa `winit` para la ventana, Direct3D 11 con DXGI `FLIP_DISCARD` para presentar
y Direct2D/DirectWrite para dibujar y componer texto. Es el único shell Windows del árbol actual; no es todavía una release publicada ni implica paridad completa con la aplicación Qt histórica.

## Qué integra

- Arranque real de `CiaccoCore` con SQLite, ajustes, `Player` y `AudioEngine`;
  carga de biblioteca fuera del hilo de interfaz, persistencia de sesión y
  reproducción local con audio real.
- Ventana adaptable a partir de 960 × 620 lógicos, con barra de título propia,
  áreas de arrastre, botones de ventana, hover, hit testing, rueda y teclado.
- Navegación local: Inicio, Álbumes, Artistas, Canciones, Listas, Favoritas,
  Géneros, Carpetas, Búsqueda, Plugins y Ajustes.
- Inicio con saludo horario, resumen de biblioteca, «Mezclar mi música»,
  recientes, artistas prominentes y accesos a la biblioteca.
- Reproductor inferior y vista «En reproducción» de dos columnas. La columna
  izquierda reúne portada, metadatos, transporte, seek, ajustes y volumen. La
  derecha ofrece Letra sincronizada, Cola y Artista, con verso activo resaltado,
  atenuación gradual, ajuste de líneas largas y desplazamiento de la cola. Tras
  1,6 s sin interacción la vista entra en reposo, la portada se expande y los
  controles se desvanecen, como en `NowPlayingView.qml`; el salto entre versos
  es inmediato y no reproduce la animación de desplazamiento de Qt.
- Ajustes reales de «Luz y movimiento» (Sinestesia, Lava y Rorschach; Apagado,
  Sutil e Intenso), Modo Lite, movimiento reducido y saltos a cada sección en
  ventana compacta, persistidos en el core. Inicio y las cabeceras de
  biblioteca usan los pesos, el tracking y la jerarquía de QML; recientes y
  artistas se recalculan al cambiar la biblioteca o el historial, no por cuadro.
- Portada y acento extraídos de la carátula, tema claro/oscuro, contraste
  calculado y paleta de marca. La caché de texturas tiene un presupuesto de
  32 MiB y redimensiona las imágenes fuera del hilo de dibujo.
- Sinestesia dentro de la ventana con modos Bokeh, Lava y Rorschach sobre los
  niveles reales del motor y una máscara que protege la columna de lectura.
- Marca vectorial, iconos compartidos con QML, volumen con silencio y restauración,
  búsqueda de posición sin comandos duplicados y métricas de proceso/GPU
  reproducibles.
- «Colores personalizados» en Ajustes es un editor real: acepta `#RRGGBB` para
  acento y respaldo, valida, aplica y persiste el cambio en el núcleo. Sus
  pruebas de interfaz y estado están automatizadas; el smoke visual todavía no
  opera el editor.
- **Paridad funcional en curso (24 de diciembre).** El núcleo resuelve la
  intención de letras (normal, local estricta, actualización y comparación),
  conserva el LRC original al reeditar, versiona con respaldo/rollback y
  restaura el intercambio en SQLite. La UI incorpora origen y estados de
  letra, editor LRC con Ctrl+Enter, alineado local cancelable, parches
  parciales de ajustes validados y atómicos, listas nativas crear/renombrar/
  borrar, selector de carpeta y escaneo cancelable, cola por ocurrencia con
  quitar/mover/guardar/limpiar y plugins activables. Instalar plugins, cuentas,
  LAN/actualizador activos, edición de pistas de listas y accesibilidad
  completa siguen fuera de este corte.

## Paridad visual histórica (referencia Qt)

La pasada del 24 de diciembre de 2026 comparó capturas Release con la
referencia Qt real sobre el mismo perfil sintético: 416 pistas, 104 portadas
variadas y ocho versos sincronizados, a 1280 × 800 y 960 × 620 lógicos, tema
oscuro y claro, escala 125 %. La diferencia es el error absoluto medio RGB por
píxel (0–255) sobre todos los píxeles del cliente, sin recortes:

| Escena | 1280×800 oscuro | 1280×800 claro | 960×620 oscuro | 960×620 claro |
|---|---:|---:|---:|---:|
| Inicio | 3,75 | 3,24 | 3,96 | 3,41 |
| Álbumes | 3,77 | 2,52 | 4,47 | 3,43 |
| Canciones | 5,38 | 3,34 | 6,35 | 3,50 |
| Artistas | 5,93 | 4,78 | 7,53 | 6,12 |
| Ajustes | 4,32 | 4,28 | 5,69 | 5,58 |
| Búsqueda | 3,83 | 2,41 | 5,28 | 3,47 |
| Canciones reproduciendo | 6,27 | 5,37 | 6,71 | 6,25 |
| En reproducción · apertura | 2,97 | 4,63 | 4,85 | 5,72 |
| En reproducción · Letra sincronizada | 4,78 | 5,23 | 7,76 | 7,84 |
| En reproducción · Cola en reposo | 2,75 | 5,61 | 4,36 | 6,13 |
| Cola lateral | 6,30 | 5,94 | 6,96 | 6,97 |
| Media de las once parejas | 4,55 | 4,31 | 5,81 | 5,31 |

Las capturas finales están en `target/ui-captures/parity11-*` y las referencias
Qt en `compare-qt*`, ignoradas por Git. En `05-now-lyrics` la referencia Qt
puede estar a mitad de su animación de cambio de verso; por eso el MAE de esa
escena no mide por sí solo la tipografía. El encuadre, la anchura del verso
activo y el ajuste de líneas sí se verificaron por separado. `04-now-playing` y
`05b-now-queue` son las parejas de estado más cercano. El método y los límites están en
[`docs/verificacion/resultados.md`](../../docs/verificacion/resultados.md#paridad-visual-del-shell-rust--24-de-diciembre-de-2026).

## Comandos

Desde la raíz del repositorio:

```powershell
cargo fmt -p ciacco-desktop-ui -- --check
cargo test -p ciacco-desktop-ui --locked
cargo clippy -p ciacco-desktop-ui --all-targets --locked -- -D warnings
cargo build --release -p ciacco-desktop-ui --locked
```

`clippy` solo muestra dos avisos del `cpal` vendorizado, fuera del crate.
Direct2D carga las rutas de `src/gfx/glyphs.tsv` al iniciar y conserva el recurso tipográfico alternativo si el sistema carece de soporte SVG. Los recursos se mantienen en el shell Rust.

El smoke visual usa una copia temporal del perfil y no modifica el original:

```powershell
.\crates\desktop-ui\smoke.ps1 `
  -Executable .\target\release\ciacco-desktop-rs.exe `
  -Profile .\target\bench-memory-a0680ba07b834d61bc71b7ead89eb6bb\profile-art `
  -OutputDir .\target\ui-captures\smoke `
  -Width 1280 -Height 800 -Theme dark -VariedCovers
```

Para un A/B actual, conserva dos binarios Rust y repite con el mismo perfil sintético, DPI, tema y tamaño. La antigua comparación Qt corresponde a una revisión anterior.

El recorrido común captura Inicio, Álbumes, Artistas, Ajustes, Búsqueda,
Canciones, reproducción, Letra, Cola, temporizador y panel lateral. Rust
también ejercita el cambio de tema, filtro local, atajos, silencio, posición
y la X de limpiar la búsqueda lateral con un clic real. Comprueba el contenido de las imágenes, porque el código de
salida solo confirma que el recorrido terminó. La reproducción y los
efectos animados pueden quedar en fotogramas distintos.

Para medir memoria, VRAM y CPU con el perfil sintético:

```powershell
.\crates\desktop-ui\measure.ps1 `
  -Executable .\target\release\ciacco-desktop-rs.exe `
  -Profile .\target\bench-memory-a0680ba07b834d61bc71b7ead89eb6bb\profile-art `
  -OutputDir .\target\bench-native-ui\dark-1536x816-r3 `
  -Width 1536 -Height 816 -Theme dark -Rounds 3
```

El script copia el perfil a `%TEMP%`, inyecta ocho versos en la copia si
`sqlite3` está disponible, usa volumen 0 para no emitir sonido y elimina la
copia al terminar. La salida agrupa Inicio, Canciones, scroll, Inicio
reproduciendo, «En reproducción», Cola, pausa y regreso a Inicio. Nunca se
deben versionar perfiles reales ni datos de usuario.

## Medición histórica de referencia (corte anterior)

La tabla siguiente es del corte final del 24 de diciembre de 2026, con el
Release que ya incluye las capas Direct2D y los ajustes de esta pasada.

Windows 11 Pro 26300, i5-12450HX, RTX 3050 Laptop 6 GB, 1920 × 1080 a 144 Hz,
escala 125 %. Perfil sintético de 416 pistas y 104 portadas, audio real con
volumen 0, ventana de 1280 × 800 lógicos (1600 × 1000 físicos). Tres rondas;
se muestra la mediana del promedio por fase y, entre paréntesis, el rango de
las tres medias. MiB y porcentaje de un núcleo lógico.

| Fase | Privada | Residente | VRAM dedicada | CPU de un núcleo |
|---|---:|---:|---:|---:|
| Inicio | 70,53 (70,29–71,65) | 63,50 | 24,79 | 0 % |
| Canciones | 71,16 (70,96–72,32) | 64,55 | 24,87 | 0 % |
| Scroll de Canciones | 73,97 (73,47–74,90) | 66,92 | 25,03 | 14,98 % |
| Inicio reproduciendo | 81,61 (80,92–82,55) | 78,61 | 25,62 | 50,29 % |
| En reproducción (Letra) | 91,50 (89,87–91,90) | 81,19 | 31,06 | 20,92 % |
| En reproducción (Cola) | 90,38 (88,94–90,75) | 80,16 | 31,01 | 23,84 % |
| En reproducción en pausa | 89,27 (88,56–90,20) | 79,72 | 31,01 | 0 % |
| Inicio en pausa | 88,95 (88,28–90,00) | 79,52 | 31,01 | 0 % |

Pico privado de todo el recorrido: **91,91 MiB**. Pico residente: 81,34 MiB.
VRAM dedicada máxima: 31,08 MiB; compartida máxima: 5,92 MiB.

El Release final mide 28 555 472 bytes (27,23 MiB), SHA-256
`2D9E3D3D73B690A3207D24A67F72979514A653AC52D4AD188D4098E462B79B49`.
Incluye dos capas fuera de pantalla en Direct2D: el fondo ambiental a media
resolución y los versos inactivos a resolución completa. La letra activa, los
controles y la Sinestesia siguen dibujándose en vivo. Frente al corte anterior
sin capas, la CPU de Letra baja de 83,71 % a 20,92 % de un núcleo, la Cola de
44,97 % a 23,84 %, el pico privado baja de 93,80 a 91,91 MiB y la VRAM dedicada
sube de 26,95 a 31,08 MiB. El perfil opcional `CIACCO_UI_PROFILE=1` permite
atribuir tiempo por componente sin activar más controles ni servicios. El `ciacco_desktop.exe` Qt de
referencia en `target/qt-release` mide 55,41 MiB. La comparación completa con
Qt está en
[`docs/verificacion/resultados.md`](../../docs/verificacion/resultados.md#paridad-visual-del-shell-rust--24-de-diciembre-de-2026).

No se midió la cadencia FPS/p95 en esta pasada. PresentMon 2.6.1 está instalado,
pero su captura ETW devolvió acceso denegado sin privilegios administrativos o
pertenencia a `Performance Log Users`. La CPU medida corresponde a un proceso
que sigue solicitando cuadros al refresco del monitor mientras reproduce.

## Cierre integrado — CPU bajo demanda (24 de diciembre)

El Release integrado de este cierre mide 28 804 608 bytes, SHA-256
`C4FB0B118C34994F218D34C283F405A0821133FECA915A0C0CDCBE52A4E96D01`.
Se midió con el mismo perfil sintético, 1280 × 800, oscuro, volumen 0, tres
rondas y `crates/desktop-ui/measure.ps1` (que ahora registra CPU total,
minimizado y usa Espacio para pausar tras Letra, evitando la carrera con la
barra oculta en reposo). La mediana de CPU de un núcleo pasa de 51,59 % en
Inicio reproduciendo a 11,80 %, de 24,76 % a 12,14 % en Letra, de 29,74 % a
9,21 % en Cola y de 34,43 % a 0,00 % minimizado. En porcentaje total de 12 CPU
lógicos: 4,30→0,98, 2,06→1,01, 2,48→0,77 y 2,87→0,00.

El coste es memoria: Inicio reproduciendo queda en 85,21 MiB privados,
77,41 residentes y 31,03 de VRAM dedicada; Letra 96,09 / 81,11 / 33,95; Cola
93,38 / 81,16 / 34,36; pausa en Letra 90,56 / 79,83 / 34,36. En dos de tres
rondas el pico privado fue 95,15–96,41 MiB; una ronda tuvo un pico transitorio
de 106,77 MiB al abrir Letra (residente máximo 92,35 y VRAM 34,42 MiB; base
90,49 / 81,31 / 31,18). Sigue muy por debajo de la referencia Qt del 24 de
diciembre (~288–304 MiB privados, ~63–71 MiB de VRAM), aunque la capa de Inicio
añade ~5 MiB mientras reproduce.

El perfil `CIACCO_UI_PROFILE=1` atribuye la mejora a cachear la región estática
de Inicio sólo mientras reproduce (invalidada por revisión visual, tema,
biblioteca, portadas, scroll, hover, pista, DPR y tamaño), cachear pinceles de
gradiente con opacidad normalizada, componer/restaurar transformaciones de
iconos dentro de capas y despertar por demanda: 60 Hz para la barra del shell,
45 Hz inmersivo, frames de monitor durante fundidos/arrastre y 250 ms con
movimiento reducido. `effect_next_tick` se incluye como cota para no perder
ticks de Sinestesia (30 Hz shell, 45 Hz inmersivo); los eventos siguen
pidiendo cuadro inmediato y no hay límite global de FPS. La ronda final de
perfil muestra `end_draw` 590–779 µs y `present` 169–180 µs por cuadro; antes
el trabajo estaba repartido en main/barra/lateral (~2 ms/cuadro).

Evidencia: `target/bench-native-ui/integrated-final5-1280x800-r3/`,
`integrated-final5-profile-r1/`, `target/ui-captures/core-ui/estado.md`,
`target/ui-captures/core-ui/verificacion/recorridos-reales-final/`
(83 comprobaciones reales, tres ejecuciones, Ctrl+Enter real, relectura de
ajustes/listas/letras/cola y hashes originales intactos), los cuatro
`smoke-cierre-*` y las capturas `home-playing-cierre/*`. El editor LRC
conserva las líneas sin marca de tiempo gracias a `raw_lrc`; el renderer
compone la transformación del glifo sobre la capa en vez de sustituirla.

## Estabilización y caché de letras (25 de diciembre)

La Release final de esta ronda mide 29 172 224 bytes, SHA-256
`A52647273F13BC4B5951170329A5D1610C1FE75C486CD3C5FE6D7196AEAE3EB8`.
Los recorridos reales en copia temporal pasan 56/56 comprobaciones en tres
arranques: detalle de artistas con homónimos, filtro, álbum y regreso;
biblioteca con fallo recuperable y reintento que conserva los datos previos;
listas nativas con altas deduplicadas, quitar/reordenar ocurrencias duplicadas
y relectura tras reiniciar; y restauración de letras solo en la base de datos
con `.lrc` externo divergente y copias de seguridad intactos. Un aviso
persistente explica qué se restauró y qué ocurrió con el archivo externo.

La letra activa revela letras progresivamente según el tiempo de la línea o
de las palabras anotadas. Los versos inactivos se dibujan con un blur
gaussiano Direct2D cacheado a media resolución y efecto reutilizado, sin la
trama de puntos de la rejilla anterior. Se añadió una caché acotada de anchuras
de texto y el evento `CoreEvent::PlaybackChanged` usa una caja para no agrandar
todo el enum, conservando su contrato JSON.

Tres rondas a 1280×800, tema oscuro, volumen 0 y perfil sintético aislado
dejan la CPU mediana de un núcleo (antes → final) en 15,61 → 9,65 % en Inicio
reproduciendo, 17,40 → 8,75 % en Letra, 13,73 → 9,83 % en Cola, 4,55 → 0,00 %
en Letra en pausa, 0,00 % en Inicio en pausa y 1,29 → 0,00 % minimizado.
La memoria privada de Letra baja de 104,42 a 97,66 MiB, la VRAM dedicada de
39,90 a 35,77 MiB y el pico privado de 105,59 a 99,43 MiB. Inicio reproduciendo
retiene 3,04 MiB privados más que la base por su capa estática cacheada.
El perfil confirma `main_view=1 µs` con Inicio cacheado, `now_total` 132–154 µs
y `end_frame` 618–748 µs; una sonda de 6 s en pausa y minimizado registra
`frames=0`. No hay tope global de FPS ni cambios en Sinestesia o audio.

Evidencia: `target/bench-native-ui/estabilizacion-final-1280x800-r3/`,
`estabilizacion-final-profile-r1/`, `target/ui-captures/core-ui/estado.md`,
`target/ui-captures/core-ui/verificacion/estabilizacion/recorridos-r9/`,
`probe-paused-final.log` y `final-{dark,light}-{1280x800,960x620}/`.

`measure.ps1` elimina la copia temporal aislada al terminar cada ronda, no solo
la última, validando que la ruta resuelta siga bajo `%TEMP%` con prefijo
`ciacco-ui-measure-*`. Una ronda de comprobación
(`target/bench-native-ui/measure-cleanup-check-r1/summary.json`, 10 fases, SHA
final) no dejó restos; también se retiraron 41 copias huérfanas de rondas
anteriores.

## Límites pendientes

- Pendientes de paridad en la interfaz actual: faltan plugins y cuentas completas,
  catálogo remoto, ecualizador por dispositivo, gestión de audio avanzada,
  onboarding, empaquetado, bandeja, actualizador y recuperación de dispositivo
  gráfico.
- Continúan sin validez lector de pantalla/Narrator, recorrido completo con
  `Tab`, IME, teclas multimedia físicas, arrastrar y soltar, múltiples monitores,
  DPI mixto ni recuperación tras pérdida de dispositivo. Sí se comprobó
  suspensión/reanudación al minimizar con la ventana y el PID propios.
- La Sinestesia existe dentro de la ventana. No hay todavía letras superpuestas
  en una ventana independiente, iluminación RGB sincronizada con hardware,
  audio espacial ni integración Android.
- Faltan medición de FPS/p95, latencia de entrada, audio físico subjetivo y
  pruebas de ejecución prolongada o de memoria tras horas de uso.
- La pestaña Letra no tiene la animación de desplazamiento suave entre versos.
  El Reproductor flotante, el Asistente de letras y la edición de pistas de
  listas siguen pendientes; la cola ya tiene acciones por fila, que se
  verificaron en la tira y en la pestaña Cola. El editor LRC aún no implementa
  selección/portapapeles completo.
- Sin medición de FPS/p95, la CPU no acredita fluidez. Las mejoras de este
  cierre reducen el coste por cuadro y despiertan según la animación visible;
  cualquier requisito de refresco exacto a 144 Hz para la barra deberá
  contrastarse con una captura de presentación (PresentMon requiere permisos
  ETW de los que esta sesión carece).
