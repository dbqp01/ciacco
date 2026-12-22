# Bench nativo de Ciacco — C++ / Qt Quick 6.12

Arnés en C++ que carga el **mismo QML** que `bench/mock/qml/Mock.qml`, sin
Python en el proceso. Sirve para medir la viabilidad real de la UI completa a
60 y 144 fps con cargas realistas (listas de 20, 416 y 5000 pistas, scroll,
cola, ventana flotante, sinestesia, la pasada de animación y ciclo de vistas),
sin el suelo de PySide6.

## Compilar

Desde la raíz, usa Git Bash con Qt 6.12.1 MinGW, el kit `mingw1510_64`, CMake y Ninja. `bench/qt_archives/` es una caché local opcional, no un requisito del repositorio.

```bash
cd bench/native
export PATH="/c/Qt/Tools/mingw1510_64/bin:/c/Qt/6.12.1/mingw_64/bin:$PATH"
cmake -S . -B build -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH=C:/Qt/6.12.1/mingw_64
cmake --build build
```

`CMakeLists.txt` compila `main.cpp` y define `MOCK_QML_DIR` apuntando a
`../mock/qml`. En Windows enlaza `psapi` para la RAM.

## Uso

```bash
./build/ciacco_bench.exe --suite
./build/ciacco_bench.exe --view nowplaying --seconds 6 --shot
./build/ciacco_bench.exe --view tracks --load 416 --scroll --interval 6 --seconds 6
./build/ciacco_bench.exe --view home --interval 6 --seconds 6
./build/ciacco_bench.exe --interactive   # sin medir
```

Opciones: `--view`, `--theme dark|light`, `--seconds`, `--warmup`, `--interval`
(ms del tick), `--load N` (catálogo sintético), `--stopped`, `--no-effects`,
`--no-syn` (sin capa de sinestesia), `--queue`, `--floating`, `--scroll`,
`--cycle`, `--shot`, `--suite`, `--tour`, `--interactive`, `--no-vsync`,
`--basic-loop`, `--out DIR`.

`--suite` escribe `out/suite-native.json` y una línea por escenario en consola:
FPS medio, p05, p95 de frame, CPU de un núcleo y del total, RAM, exposición y
ticks/s. `--shot` guarda `out/native-<label>.png`.

El exe es GUI: `qWarning`/`qDebug` (y por tanto los errores de QML y los
`Loader` en `Error`) van a OutputDebugString, **no a la consola**. Para verlos
al medir, exporta `QT_ASSUME_STDERR_HAS_CONSOLE=1` antes de lanzar el bench;
sin eso una vista puede estar sin cargar y la corrida parece limpia.

## Método

- Ventana 1536×864 lógicos a 125 % → 1920×1080 físicos, D3D11 confirmado
  (`graphicsApi() == 4`), monitor de 144 Hz, RTX 3050 Laptop 6 GB, i5-12450HX,
  Windows 11, corriente alterna.
- **Un solo driver C++**: un `QTimer` llama `store.tick()` y mueve el scroll una
  vez por tick. El `Timer` QML interno se detiene al arrancar la medición para
  que no sumen dos timers (el artefacto de 89 fps de la primera versión).
- A 16 ms el driver da ~62,5 ticks/s; a 6 ms da ~166,7 ticks/s y vsync recorta
  las presentaciones a 144. `ticks/s` se imprime para distinguir una medida
  real de una ventana ocluida (FPS ≫ ticks con CPU ~0,5 %).
- FPS y p95 desde `QQuickWindow::frameSwapped`; CPU desde `GetProcessTimes`
  (kernel+usuario) sobre tiempo de pared; RAM desde `GetProcessMemoryInfo`;
  exposición con `isExposed()` cada 100 ms.
- 6 s de medida + 1,5 s de warmup por escenario; `home-idle` usa 4 s de warmup
  para que no le afecte el decodificado de portadas del escenario anterior.
- Tres corridas completas de la suite; la tabla es la **mediana** de las tres.
- **Con animación continua, las filas de 60 presentan a 144.** Mientras hay
  reproducción, al menos un `Behavior`/`SequentialAnimation` (el anillo del
  play, el pulso de la portada) pide frames cada vsync, así que el tick de
  16 ms solo limita la frecuencia con la que cambia el estado: la ventana se
  pinta a refresco de pantalla igual. «60» en un nombre significa tick de
  16 ms, no 60 presents.
- La suite encadena 23 escenarios en **un solo proceso** y la CPU por fila
  deriva con la edad del proceso (albums-60 ~4 % vs nowplaying-144 ~33 % de un
  núcleo con trabajo comparable): la CPU de una fila no es comparable con la de
  otra posición. Para coste por escenario mandan las corridas en proceso limpio
  (sección Animación); los FPS sí son estables entre corridas.

## Resultados (mediana de 3 suites, sinestesia y animación activadas)

| Escenario | FPS med | p05 | p95 ms | CPU 1 núcleo | CPU total | RAM |
|---|---:|---:|---:|---:|---:|---:|
| home-60 | 144,0 | 144 | 7,5 | 11,0 % | 0,91 % | 163 MB |
| home-60-nosyn | 144,0 | 144 | 7,4 | 10,4 % | 0,87 % | 160 MB |
| home-144 | 144,0 | 144 | 7,4 | 8,4 % | 0,70 % | 160 MB |
| home-144-nosyn | 143,9 | 143 | 7,4 | 10,7 % | 0,89 % | 160 MB |
| albums-60 | 144,0 | 144 | 7,5 | 4,2 % | 0,35 % | 162 MB |
| artists-60 | 143,9 | 144 | 7,4 | 2,9 % | 0,24 % | 163 MB |
| tracks-20-60 | 143,9 | 144 | 7,4 | 9,4 % | 0,78 % | 164 MB |
| tracks-416-60 | 144,0 | 144 | 7,4 | 16,2 % | 1,35 % | 165 MB |
| tracks-scroll-416-60 | 144,0 | 144 | 7,8 | 24,5 % | 2,04 % | 167 MB |
| tracks-scroll-416-144 | 143,9 | 143 | 7,9 | 27,9 % | 2,32 % | 167 MB |
| tracks-scroll-416-144-nosyn | 143,9 | 144 | 7,8 | 32,8 % | 2,73 % | 167 MB |
| tracks-5000-60 | 144,0 | 144 | 7,5 | 29,8 % | 2,48 % | 179 MB |
| tracks-scroll-5000-60 | 143,9 | 144 | 7,8 | 34,3 % | 2,86 % | 182 MB |
| nowplaying-60 | 144,0 | 144 | 7,4 | 31,0 % | 2,58 % | 183 MB |
| nowplaying-144 | 144,0 | 144 | 7,4 | 33,4 % | 2,78 % | 165 MB |
| nowplaying-144-nosyn | 144,0 | 144 | 7,4 | 36,7 % | 3,06 % | 149 MB |
| nowplaying-lite-60 | 143,9 | 144 | 7,4 | 33,0 % | 2,75 % | 137 MB |
| queue-60 | 143,5 | 143 | 7,4 | 33,3 % | 2,78 % | 129 MB |
| floating-60 | 144,0 | 144 | 7,5 | 34,4 % | 2,87 % | 138 MB |
| cycle-60 | 143,2 | 141 | 7,5 | 33,3 % | 2,77 % | 143 MB |
| cycle-144 | 143,5 | 143 | 7,4 | 30,7 % | 2,56 % | 140 MB |
| cycle-fast-144 | 142,7 | 141 | 7,5 | 32,8 % | 2,73 % | 142 MB |
| home-idle | 1,8 | 1 | 513,2 | 1,8 % | 0,15 % | 142 MB |

Las 23 filas mantienen el refresco (143,2–144,1 de media; p95 ≤ 7,9 ms) con la
animación completa y el bloom. `nowplaying-lite-60` ya no cae a 63: Lite apaga
los efectos, no las animaciones, así que el anillo del play sigue pidiendo
frames. `cycle-fast-144` (cambio de vista cada 450 ms) es la única fila por
debajo de 143 de media: 142,7 con p05 141; el p95 sigue en 7,5 ms, son frames
sueltos durante las entradas, no una caída sostenida. En reposo (`home-idle`) no
se anima nada: 1,3–1,8 fps y 0,15 % del CPU total.

Arranque medido: ~0,75 s (motor QML + primera ventana + Loader; no es el cold
start de la app real).

**Rangos de CPU entre las tres corridas** (la máquina no estaba aislada):
home-144 7,8–9,4 %; scroll-416-144 26,6–32,6 %; nowplaying-144 33,4–34,9 %;
cycle-144 30,7–36,2 %; cycle-fast-144 31,0–38,3 %; home-idle 0,5–1,8 %. Los FPS
no se mueven en ninguna (142,7–144,1). La dispersión es del entorno
(planificador P/E, carga de fondo, frecuencia) y de la edad del proceso, no
caídas de la UI; por eso se reporta mediana y rango, no una cifra única.

## Sinestesia (bloom reactivo)

`qml/Synesthesia.qml` + `shaders/synesthesia.frag` reproducen el bloom de la
app real de forma barata: 28 orbes se dibujan en una etapa a ¼ de resolución
(oculta), un `ShaderEffectSource` la captura con `live:false` y la escala
aditiva sobre el fondo; el color sale del acento de la portada y se mueve con
las bandas sintéticas kick/low/mid/high del `Store`. Los uniforms y el
`scheduleUpdate()` se actualizan una vez por tick desde `Connections` (sin
bindings continuos).

**A/B con las filas `-nosyn` adyacentes a su par** (mediana de 3 suites; las
corridas intercaladas una por proceso, anteriores a las animaciones, daban el
mismo veredicto: 143,1–144,1 fps y CPU dentro del ruido):

| Tick | Escenario | Capa | FPS | p95 ms | CPU 1 núcleo |
|---|---|---:|---:|---:|---:|
| 6 ms | home-144 | on | 144,0 | 7,4 | 8,4 % |
| 6 ms | home-144 | off | 143,9 | 7,4 | 10,7 % |
| 6 ms | nowplaying-144 | on | 144,0 | 7,4 | 33,4 % |
| 6 ms | nowplaying-144 | off | 144,0 | 7,4 | 36,7 % |
| 6 ms | tracks-scroll-416-144 | on | 143,9 | 7,9 | 27,9 % |
| 6 ms | tracks-scroll-416-144 | off | 143,9 | 7,8 | 32,8 % |
| 16 ms | home-60 | on | 144,0 | 7,5 | 11,0 % |
| 16 ms | home-60 | off | 144,0 | 7,4 | 10,4 % |

- **A 144 no hay coste medible**: los FPS quedan clavados con o sin capa y la
  CPU on/off cae dentro del ruido; las filas `off` salen incluso algo más
  calientes porque van después de su par en el mismo proceso.
- **Ya no existe el artefacto 125-vs-63 del A/B viejo**: aquel «a 60 la cadena
  del bloom duplica presents» se midió antes de la pasada de animación. Hoy
  cualquier fila con reproducción presenta a vsync (144) por las animaciones,
  con o sin bloom y también en Lite; el tick de 16 ms solo limita los cambios
  de estado. Para un cap real de 60 habría que apagar las animaciones (modo
  reducir movimiento), no la capa de bloom.
- **RAM**: +5–10 MB en procesos limpios (162 vs 149–159 MB); la suite mezcla
  órdenes y no es comparable.
- Es un mock: las bandas son senoidales, no audio real; falta validar con el
  motor alimentando kick onset y RMS de verdad.

Capturas: `out/native-syn-home.png` (bloom sutil en Inicio) y
`out/native-syn-nowplaying.png` (bloom sobre el backdrop del Now Playing).

## Animación

El movimiento del cliente Svelte de referencia se recreó en el mock con `Behavior`,
`ParallelAnimation`/`SequentialAnimation` y transforms, con las duraciones
medidas en la UI Svelte. La regla de oro: **el pulso del beat va en un binding
directo y el hover va en un `Scale`/`Translate` aparte**, nunca un `Behavior`
sobre una propiedad que el tick reescribe (reiniciaría la animación 60 veces
por segundo).

- **Shell**: entrada de vista 200 ms (opacidad + 10 px), footer 200 ms, cola
  200 ms con scrim de 160 ms, toast 200/160 ms, hover de controles de ventana
  100 ms.
- **Navegación**: fondo e indicador del ítem activo con `Behavior`, icono con
  spring de 340 ms en hover (escala 1,12 y rotación −6°), marca Ciacco 260 ms
  (1,08 y −8°).
- **Inicio**: cuerpo 320 ms, portada del héroe 720 ms con 110 ms de retardo y
  `scale: 1 + 0,02·kick`; tarjetas con entrada escalonada de 35 ms (300 ms,
  OutCubic); top artistas con hover de 110 ms.
- **Tarjetas y listas**: hover 190 ms (escala 1,02), play 0,6→1 con OutBack,
  fila actual con tres barras de ecualizador vivas alimentadas por kick/low/mid.
- **Now Playing**: entrada 420 ms, subrayado de pestañas deslizante de 340 ms
  con OutBack, letra activa a 22 px con progreso karaoke.
- **Footer**: anillo de pulso del play de 2800 ms en bucle, portada
  `1 + 0,025·kick`, hover del play 1,08.
- **Flotante**: entrada 220/180 ms al mostrarse, pulso de portada y press/hover
  del play.
- Todas las animaciones dependen de `playing`; en pausa el mock queda
  estático (1,3–1,8 fps, 0,15 % del CPU total).

**Verificación.** `--tour` genera las nueve capturas sin errores de QML y las
corridas en proceso limpio dan 143,3–144,1 fps con p95 7,4–7,6 ms en Inicio,
Now Playing y scroll de 416; la suite completa queda en la tabla de arriba.
Coste en proceso limpio con todo animado: ~34 % de un núcleo (2,9 % total) con
tick de 6 ms; con tick de 16 ms, 5,2 % (home), 8,4 % (nowplaying) y 12,0 %
(scroll 416) — las mismas 144 presentaciones cuestan menos porque el estado
cambia 62 veces/s en vez de 167 y la interpolación por frame es barata.

**Un fallo que este pase destapó**: un `Behavior on pixelSize` en la letra del
Now Playing apuntaba a una propiedad inexistente (`Text` solo tiene
`font.pixelSize`); el error abortaba la instanciación del componente entero y
el `Loader` quedaba en `Error` sin pintar nada. Como el exe es GUI, el
`qWarning` iba a OutputDebugString y la corrida parecía limpia. Lección doble:
`Behavior` solo sobre propiedades directas del ítem (o de un transform), y
medir QML con `QT_ASSUME_STDERR_HAS_CONSOLE=1` para ver los errores.

**Trade-off**: con animación continua no hay forma barata de capar a 60 fps
presentando menos: el render loop queda activo a vsync mientras haya algo
animado. Si la app quiere 60 estable con menos consumo, necesita un modo
«reducir movimiento» que apague las animaciones (o un `QSG_RENDER_LOOP` con
throttle); el mock demuestra que a 144 el coste es de un hilo y no crece con la
carga de la biblioteca.

## A/B contra el harness de Python

Mismo escenario `home` alternando Python y nativo, 4 s cada uno (medido antes
de la pasada de animación; el suelo de Python no cambia con ella, pero hoy
ambos presentarían 144 mientras haya animación):

| Corrida | Python FPS | Python CPU 1 núcleo | Nativo FPS | Nativo CPU 1 núcleo |
|---|---:|---:|---:|---:|
| 1 | 62,6 | 10,43 % | 63,1 | 5,09 % |
| 2 | 62,3 | 10,82 % | 63,2 | 1,17 % |
| 3 | 62,3 | 10,44 % | 63,1 | 4,70 % |

Python paga un suelo estable de ~10,5 % de un núcleo (intérprete + event loop +
HUD) y 190 MB de RAM con ~0,82 s de arranque; el nativo baja a 1,2–5,1 % en
corridas tranquilas y 157 MB con ~0,74 s. En corridas posteriores el nativo
subió a 8–15 % por carga del sistema: la comparación honesta es «el nativo
cuesta menos que el suelo de Python», no un multiplicador fijo.

## Lectura

- **144 fps es viable con la UI entera animada**: mediana 143,2–144,1 en las 23
  filas, p95 ≤ 7,9 ms. La única excepción es `cycle-fast-144` (vista nueva cada
  450 ms) con 142,7 de media y p05 141 por frames sueltos de las entradas; el
  p95 sigue en 7,5 ms. El Now Playing con blur + bloom + entrada animada
  también se sostiene en 143,9–144,0.
- **El coste es un hilo**: el trabajo de QML (bindings, layout, texto,
  animaciones) corre en el hilo GUI; el render D3D11 va aparte. A 144 el gasto
  total es 0,24–3,06 % del CPU de 12 hilos según escenario y edad del proceso;
  en proceso limpio, 25–36 % de un núcleo con tick de 6 ms y 5–12 % con tick de
  16 ms (mismas 144 presentaciones, menos cambios de estado). No hay
  paralelismo que explotar sin repartir la UI.
- **Las filas de 60 presentan a 144**: con animación continua el vsync manda y
  el tick solo limita la actualización de estado. El viejo «125 con bloom vs 63
  sin él» desapareció junto con el p95 de 14 ms: ahora todas las filas de 60
  quedan en 143,2–144,1 con p95 7,4–7,8. Lite también presenta 144 aunque apague
  los efectos, porque las animaciones no dependen de ellos.
- **Scroll**: el reciclado de delegates no añade caídas; a tick de 6 ms,
  143,9 con p95 7,9 (416) y 143,9 con p95 7,8 (5000). A tick de 16 ms, 144,0
  con p95 7,8.
- **5000 pistas**: la RAM sube ~15 MB sobre 416 (179–182 vs 163–167) y los FPS
  no cambian (143,9–144,0); el ListView recicla. No hay que temer bibliotecas
  grandes.
- **Efectos**: con las animaciones en marcha, el A/B de sinestesia a 144 queda
  dentro del ruido (on/off 143,9–144,0 fps; la CPU `off` sale igual o algo más
  caliente por posición). El cuello no son los shaders.
- **Reposo**: 1,3–1,8 fps y 0,15 % del CPU total; ninguna animación corre en
  pausa, el driver deja de pedir frames y la captura no se actualiza sin cambio
  de fase.

## Límites

- Es un mock: no hay motor de audio y el reloj de la UI no viene del audio. La
  sinestesia existe ya pero sobre bandas senoidales del `Store`, no sobre el
  kick onset y los RMS reales; el coste del pipeline gráfico es el medido
  aquí, el de alimentarlo con audio real está sin medir.
- El QML se compila en runtime; la app real puede precompilar con
  `qmlcachegen` y ganar arranque, no FPS.
- No se midió GPU (contadores, VRAM) ni consumo; solo CPU/RAM del proceso.
- No hay modo «reducir movimiento»: las animaciones se apagan con `playing`,
  no con `effects`/`lite`, así que Lite no baja los presents. Si la app real
  quiere un cap de 60 con bajo consumo, necesita ese interruptor aparte.
- `--no-vsync` y `--basic-loop` existen para aislar artefactos; las cifras de la
  tabla son el render loop threaded con vsync, el de una app real.
- La ventana always-on-top puede quedar ocluida por otra topmost; si una corrida
  da FPS ≫ ticks/s con CPU ~0,5 %, se descarta y se repite.
