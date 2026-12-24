# Shell nativo Rust de Ciacco

**Experimental y parcial.** `ciacco-desktop-ui` construye una interfaz de
escritorio Windows sin QML ni Qt sobre
[`ciacco-core`](../ciacco-core/src/lib.rs).
Usa `winit` para la ventana, Direct3D 11 con DXGI `FLIP_DISCARD` para presentar
y Direct2D/DirectWrite para dibujar y componer texto. No es todavía el
escritorio predeterminado ni un reemplazo publicado de la aplicación Qt.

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

## Paridad visual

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
Para regenerar los iconos tras modificar `CiaccoGlyphs.js`, ejecuta
`node crates/desktop-ui/export-glyphs.mjs` desde la raíz. Direct2D carga las
rutas de `src/gfx/glyphs.tsv` al iniciar y conserva el recurso tipográfico
alternativo si el sistema carece de soporte SVG.

El smoke visual usa una copia temporal del perfil y no modifica el original:

```powershell
.\crates\desktop-ui\smoke.ps1 `
  -Executable .\target\release\ciacco-desktop-rs.exe `
  -Profile .\target\bench-memory-a0680ba07b834d61bc71b7ead89eb6bb\profile-art `
  -OutputDir .\target\ui-captures\smoke `
  -Width 1280 -Height 800 -Theme dark -VariedCovers
```

Para obtener la referencia Qt, repite el comando con `-QtReference`, la
ruta al ejecutable `ciacco_desktop.exe` y otra carpeta de salida. Incluye
Qt y MinGW en el PATH de la sesión. Usa el mismo perfil sintético, DPI,
tema y tamaño en cada pareja. Compara 1280 × 800 y 960 × 620 con
`-Theme dark` y `-Theme light`.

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

## Medición de referencia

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

## Límites pendientes

- Todavía no sustituye al escritorio Qt: faltan plugins y cuentas completas,
  catálogo remoto, ecualizador por dispositivo, gestión de audio avanzada,
  onboarding, empaquetado, bandeja, actualizador y recuperación de dispositivo
  gráfico.
- No están probados lector de pantalla/Narrator, recorrido completo con `Tab`,
  IME, teclas multimedia físicas, arrastrar y soltar, múltiples monitores, DPI
  mixto ni recuperación tras minimizar y reconstruir la superficie.
- La Sinestesia existe dentro de la ventana. No hay todavía letras superpuestas
  en una ventana independiente, iluminación RGB sincronizada con hardware,
  audio espacial ni integración Android.
- Faltan medición de FPS/p95, latencia de entrada, audio físico subjetivo y
  pruebas de ejecución prolongada o de memoria tras horas de uso.
- La pestaña Letra no tiene la animación de desplazamiento suave entre versos.
  Tampoco están implementados el Reproductor flotante, el Asistente de letras,
  el panel de origen de la letra ni las acciones por fila de la cola; no se
  dibujan como controles inertes.
- Las capas reducen la CPU medida de Letra a 20,92 % de un núcleo, pero suman
  unos 4,1 MiB de VRAM dedicada y no eliminan el coste de la Sinestesia ni de
  la cola animada (23,84 %). El pico de CPU de Inicio reproduciendo sigue en
  50,29 %. Sin medición de FPS/p95, no se puede afirmar fluidez a 144 Hz.
