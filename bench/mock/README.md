# Mock funcional de Ciacco — Qt 6.12 / Qt Quick

Prototipo histórico de la UI de Ciacco sobre Qt Quick 6.12.1
(PySide6 solo arranca la ventana y mide; QML y el render son C++). No hay
backend: la reproducción es simulada, pero la navegación, la búsqueda, la cola,
los ajustes, el Now Playing y el reproductor flotante funcionan de verdad dentro
del mock.

El objetivo era ver **cómo se siente la app entera**, cuántas funciones caben y
cuánta CPU cuesta a 60 fps, después de que el bench de efectos aislados dejara
la CPU sin medir.

El mock y sus cifras no acreditan rendimiento ni funcionalidades del escritorio
v5. Para medir el ejecutable actual usa el [protocolo del escritorio real](https://github.com/dbqp01/ciacco/blob/473bc137/bench/README.md#medir-la-memoria-del-escritorio-real-en-windows).

## Capturas

- `out/tour/contact-sheet.png` reúne las vistas del recorrido. Las capturas de `out/` se generan localmente.
- `out/tour/home.png`, `albums.png`, `artists.png`, `tracks.png`, `settings.png`,
  `search.png`, `nowplaying.png`, `queue.png`, `home-light.png`.
- `out/tour/floating-window.png` — ventana flotante real, aparte del mock.
- `out/suite.json` — resultados crudos de FPS/CPU/RAM por escenario.

## Qué se puede hacer

**Vistas**

- **Inicio**: saludo, estadísticas, héroe «En reproducción» con la portada real,
  progreso, Aleatorio/corazón/play, «Escuchado recientemente», Top artistas y
  tarjeta de letra con la línea actual.
- **Álbumes**: grid de 13 portadas reales + panel de detalle con portada grande,
  Reproducir/aleatorio/cola y tracklist clicable.
- **Artistas**: grid de artistas derivado de los álbumes; clic busca ese artista.
- **Canciones**: tabla ordenable por título, artista, álbum y duración; fila
  actual, play por fila y corazones.
- **Búsqueda**: filtra álbumes y canciones por título, artista o álbum;
  `Ctrl+K` enfoca el buscador.
- **Ajustes**: tema oscuro/claro, 6 acentos, portadas cuadradas, efectos,
  modo Lite, crossfade, gapless, reproductor flotante, motor de letras
  Lite/Turbo/Studio y tarjeta de biblioteca.
- **Now Playing**: fondo desenfocado de la portada, portada grande, transporte,
  ola de progreso en shader, pestañas Letra / A continuación / Artista, letra
  tipo karaoke por línea y clic en una línea para saltar.
- **Cola**: drawer lateral con «Ahora suena», siguientes, quitar y vaciar.
- **Flotante**: ventana 360×440 transparente, sin marco, always-on-top y
  arrastrable, con portada, letra actual, progreso y transporte.
- **Shell**: ventana sin decoración, drag, minimizar/maximizar/cerrar, toasts y
  atajos (`Espacio`, `Esc`, `Ctrl+←/→`, `Ctrl+K`).
- **Sinestesia**: bloom aditivo de 28 orbes a ¼ de resolución, en el color del
  acento de la portada, sobre el fondo del Inicio y del Now Playing; lo mueven
  las bandas kick/graves/medios/agudos simuladas.
- **Animación**: el movimiento de la app real, replicado con `Behavior`/
  `ParallelAnimation` y las duraciones medidas en Svelte — nav 380 ms, iconos
  340 ms con spring, héroe 720 ms + 110 ms de retardo, entrada de vista 200 ms,
  hover de tarjetas 190–240 ms, subrayado de pestañas 340 ms con overshoot,
  cola 200 ms, anillo de pulso del play 2,8 s y entrada escalonada de tarjetas
  (35 ms por tarjeta). La portada y los ecualizadores laten con el kick; todo
  se apaga con `playing` para no animar en reposo.

**Reproducción simulada**

- Play/pausa, siguiente/anterior, seek en la barra o en la ola, volumen/mute,
  aleatorio, tres modos de repetición, avance automático, cola con añadir/quitar
  y corazón persistente en la sesión. Las bandas del visualizador son senoidales
  (no hay audio real).

**Lo que es solo mock**

- Géneros, Carpetas y Listas están deshabilitados.
- Temporizador, ecualizador y «Reescanear» solo muestran un toast.
- Las estadísticas (416/70/70/23,8) y la fecha del saludo son fijas.
- No hay motor de audio, ni letras reales salvo las de «La Casa Verde» (copiadas
  de la captura real); el resto usa letras genéricas.
- 13 álbumes y 20 pistas de muestra, no las 416 canciones reales.

## Comparación histórica con la app de referencia

La comparación usa `src/app.css` y `website/public/assets/shots/` del cliente Svelte histórico (etiqueta `v4.6.2`), no las vistas Qt de `main`.

| Pieza | App real | Mock | Estado |
|---|---|---|---|
| Fondo / acento | `#000` / `#ededed`; claro `#2563eb` | Igual | ✅ |
| Tipografía | Segoe UI Variable; títulos con serif | Segoe UI Variable + Palatino Linotype | ✅ |
| Shell | sidebar 216, footer 88, drag strip 32, márgenes 24 | Igual | ✅ |
| Radios | tarjeta 8, portada 5, héroe 16 | Igual (configurable cuadrado) | ✅ |
| Portadas | WebP 200×200 reales; «La Casa Verde» de la captura | 13 portadas reales + crop real | ✅ |
| Navegación | Inicio/Álbumes/Artistas/Canciones/Letras/Ajustes | Igual + buscador y búsqueda | ✅ |
| Home | héroe, stats, shelf, top artistas, letra | Recreado con los mismos bloques | ✅ |
| Playback bar | portada 60, transporte central, seek, volumen | Recreado; iconos y medidor simplificados | 🟡 |
| Now Playing | backdrop blur, letra a la derecha, tabs | Igual; karaoke por línea, no por palabra | 🟡 |
| Álbum | detalle al abrir | Master-detail en la misma vista | 🟡 |
| Ajustes | tarjetas reales | Interpretación con los mismos controles | 🟡 |
| Flotante | 360×440 transparente, sin marco, topmost | Igual, verificado | ✅ |
| Pills flotantes | Solo buscador, Play/Shuffle y play circular | Respetado | ✅ |

Diferencias de alcance, no de motor: el mock no implementa arrastrar y soltar,
menús contextuales, colapso de sidebar, letras por palabra, ni las vistas de
Géneros/Carpetas/Listas. La estructura y los tokens sí son los de la app.

## Rendimiento

**Método.** Ventana 1536×864 lógicos a 125 % → 1920×1080 físicos. Always-on-top
para que Windows no la ocluya; `exposed_fraction` fue 1,0 en todas las corridas.
El movimiento se genera con un `Timer` QML de 16 ms (~62,5 presents/s), no con
el refresco de 144 Hz. FPS con `frameSwapped`; CPU con el delta de
`time.process_time()` dividido por el tiempo de pared; RAM RSS del proceso.
6 s de medida + 1,5 s de warmup por escenario.

Estas cifras son del harness de Python y llevan su suelo (~10,5 % de un núcleo
incluso en Inicio). El mismo QML medido en C++ (`bench/native/`) da 1,2–5,1 %
en corridas tranquilas, 157 MB y 143–144 fps sostenidos; esa es la referencia
para comparar este mock sin Python, no para la app real. La tabla es anterior a la sinestesia y a la pasada de
animación; con ambas, las 23 filas del bench nativo quedan en 143,2–144,1 fps
(mediana de 3 suites) y en reposo el mock sigue a 1,3–1,8 fps. Con animación
continua el tick de 16 ms ya no capa los presents: la ventana pinta a 144 por
vsync y el tick solo limita los cambios de estado (5–12 % de un núcleo; con
tick de 6 ms sube a 25–36 %). Detalle en `bench/native/README.md`.

**CPU en dos unidades.** «núcleo» = porcentaje de un solo hilo lógico;
«total» = porcentaje del CPU de 12 hilos. Para una app de escritorio la segunda
es la que se compara con el resto del sistema; la primera es la que sufre si hay
un solo hilo cargado.

| Escenario | FPS medio | p05 FPS | p95 frame | CPU 1 núcleo | CPU total | RAM |
|---|---:|---:|---:|---:|---:|---:|
| Inicio reproduciendo | 62,7 | 62,0 | 24,0 ms | 10,8 % | 0,90 % | 189 MB |
| Álbumes | 62,6 | 61,0 | 22,9 ms | 10,6 % | 0,88 % | 194 MB |
| Canciones | 62,8 | 62,0 | 23,1 ms | 11,3 % | 0,94 % | 195 MB |
| Now Playing (efectos) | 62,2 | 60,3 | 24,2 ms | 9,8 % | 0,82 % | 209 MB |
| Now Playing (Lite) | 62,7 | 60,3 | 23,8 ms | 10,6 % | 0,88 % | 201 MB |
| Inicio + cola | 62,5 | 60,3 | 23,0 ms | 13,7 % | 1,14 % | 203 MB |
| Inicio + flotante | 62,6 | 60,3 | 23,1 ms | 18,1 % | 1,51 % | 217 MB |
| Inicio en pausa | 1,0 | 0,0 | — | 1,55 % | 0,13 % | 211 MB |

Arranque: 0,75–0,9 s, incluyendo arrancar Python, cargar QML y el Loader; no es
el cold start de la app real. RAM: el proceso incluye PySide6 (el suelo del
harness medido en el bench de efectos era 112 MB); el contenido QML añade
~75–105 MB. El arranque y la RAM no son directamente trasladables a C++.

**Lectura**

- **60 fps se sostiene**: media 62,2–62,8, p05 ≥ 60,3. El p95 de frame de
  ~23–24 ms es jitter del timer de 16 ms contra vsync de 144 Hz, no una caída
  sostenida; no se ve stutter en las capturas ni en la ventana.
- **Efectos visuales: coste cero medible.** Now Playing con blur + shader
  (9,8 %) y Lite sin ellos (10,6 %) quedan dentro del ruido. El blur del
  backdrop es estático y se cachea; la ola es un shader pequeño. Repetido en
  corridas sueltas: 8,4–10,5 % vs 11,4–11,8 % de un núcleo. El coste dominante
  no es el efecto, es refrescar bindings (progreso, barras, letra) 60 veces/s.
- **Reposo real**: 1,55 % de un núcleo y 6 frames en 6 s (solo el HUD). El timer
  se detiene con la reproducción; no hay busy-loop.
- **Flotante**: +7 puntos de un núcleo por la segunda ventana animada; 1,51 % del
  total. Es el precio de dos superficies a 60 fps, no del blur.
- **La cola** añade ~3 puntos de núcleo por la lista y el scrim; sigue por debajo
  del 1,2 % total.
- **El gate de «≤2 % de un núcleo reproduciendo» no se cumple en el harness**
  (10–14 %). El total sí queda por debajo del 1,2 %. Para cerrar el gate hay que
  medir la app C++ real, no este mock con Python; si el objetivo es 2 % de un
  núcleo, habrá que bajar la frecuencia de actualización de animaciones o
  actualizar solo lo visible.

**Caveats**

- En corridas sueltas sin HUD, Qt puede presentar hasta ~77 fps porque el Timer
  de 16 ms no es un cap duro del compositor; el suite, que es la referencia
  comparable, se mantiene en 62,2–62,8. La CPU apenas cambia entre ambos casos.
- No hay callbacks de audio; en la app real el reloj de la UI vendrá del motor y
  añadirá su propio coste (Rust, barato pero no cero).
- No se midió GPU; el bench de efectos ya mostró que los shaders no son el
  cuello. Aquí el interés era CPU.

## Reproducir

```bash
cd bench
python -m venv .venv
.venv/Scripts/pip install PySide6 psutil
cd mock
../.venv/Scripts/python main.py --suite --seconds 6 --warmup 1.5
../.venv/Scripts/python main.py --tour
../.venv/Scripts/python main.py --interactive
```

Casos sueltos:

```bash
../.venv/Scripts/python main.py --view nowplaying --seconds 6
../.venv/Scripts/python main.py --view nowplaying --no-effects
../.venv/Scripts/python main.py --view albums --theme light --screenshot out/albums-light.png
```

`--suite` escribe `out/suite.json`; `--tour` escribe `out/tour/*.png`. El shader
de la ola se copia de `bench/effects/shaders/wave.frag.qsb`.

## Archivos

- `main.py` — harness, escenarios, tour y medición de CPU/FPS/RAM.
- `qml/Mock.qml` — ventana principal, shell, Loader, cola, toasts y atajos.
- `qml/Store.qml` — estado central: reproducción, cola, búsqueda, tema, ajustes.
- `qml/Theme.qml`, `qml/Data.qml` — tokens y catálogo de muestra.
- `qml/HomeView.qml`, `AlbumsView.qml`, `ArtistsView.qml`, `TracksView.qml`,
  `SearchView.qml`, `SettingsView.qml`, `NowPlaying.qml`, `QueuePanel.qml`,
  `FloatingMock.qml`.
- `qml/AlbumCard.qml`, `SeekBar.qml`, `Toggle.qml`, `IconButton.qml`,
  `NavItem.qml`, `Sidebar.qml`, `PlaybackBar.qml`, `SettingCard.qml`,
  `ViewHeader.qml`.
- `qml/Synesthesia.qml` + `shaders/synesthesia.frag(.qsb)` — capa de bloom
  reactiva (captura a ¼, actualizada solo cuando cambia la fase).

## Límites conocidos

- Es un mock: no lee la biblioteca real, no decodifica audio y no persiste nada.
- Las letras genéricas no están sincronizadas con ninguna canción; solo las de
  «La Casa Verde» tienen tiempos reales.
- El karaoke es por línea (clip horizontal), no por palabra con feather; el bench
  de efectos ya demostró la variante por palabra en shader.
- La vista de álbum usa master-detail; la app real puede abrir un detalle aparte.
- El footer no implementa arrastrar la portada, menús contextuales ni cola de
  audio real.

**Conclusión histórica del prototipo:** la UI simulada cabía en Qt Quick sin perder el look, con ~25
funciones interactivas, 62 fps sostenidos en el harness de Python y 143–144 fps
en el bench nativo con sinestesia y la animación completa (mediana de 3 suites;
129–183 MB de RAM). El coste por frame está en los bindings/repaints y en
mantener el render loop a vsync mientras hay animación, no en los shaders: en
proceso limpio, 5–12 % de un núcleo con tick de 60 y 25–36 % con tick de 144;
en reposo, 1,3–1,8 fps y 0,15 % del CPU total. Es un upper bound del harness, no
la medición final de la app C++; el bench nativo (`bench/native/README.md`) es
una referencia del mock sin el suelo de Python, no del producto actual.
