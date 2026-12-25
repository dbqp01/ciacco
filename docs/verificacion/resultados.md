# Resultados por revisión

Los ensayos se documentan por revisión. Los comandos Qt/CTest, QML, Astro y sus rutas corresponden al árbol histórico de cada ensayo; no son ejecutables como gates de la interfaz Rust actual. Consulta [verificación vigente](../verificacion-v5.md).

Cada ensayo describe el binario indicado. Para actualizar la [aceptación](aceptacion.md), añade aquí la fecha, la revisión, el entorno, los pasos y los límites siguiendo la [plantilla](../verificacion-v5.md#plantilla-de-reporte).

## Paridad visual del shell Rust · 24 de diciembre de 2026

**Parcial.** Mide la fidelidad de composición de `crates/desktop-ui` frente a
capturas de la aplicación Qt real. No acredita la migración completa ni
sustituye el [corte funcional del 23 de diciembre](#shell-nativo-rust--23-de-diciembre-de-2026).

Máquina: Windows 11 Pro 26300, i5-12450HX, RTX 3050 Laptop 6 GB, 1920 × 1080 a
144 Hz, escala 125 %. `main` con cambios locales sin confirmar. Binario
`target/release/ciacco-desktop-rs.exe`, 28 555 472 bytes (27,23 MiB), SHA-256
`2D9E3D3D73B690A3207D24A67F72979514A653AC52D4AD188D4098E462B79B49`.

### Material y método

- Perfil sintético de 416 pistas y 104 portadas en
  `target/bench-memory-a0680ba07b834d61bc71b7ead89eb6bb/profile-art`. Cada
  recorrido copia el perfil a `%TEMP%`, genera portadas variadas, cambia la ruta
  de la primera pista a un FLAC copiado con ocho versos sincronizados y usa
  `volume=0`. La copia se borra al terminar. No se tocó ningún perfil personal.
- Cuatro recorridos Release con `crates/desktop-ui/smoke.ps1`: 1280 × 800 y
  960 × 620 lógicos (1600 × 1000 y 1200 × 775 físicos), tema oscuro y claro. Se
  comparan con las capturas Qt reales de `target/ui-captures/compare-qt*`,
  tomadas con el mismo perfil sintético y tamaños. Las capturas Rust finales
  están en `target/ui-captures/parity11-*`.
- Métrica: error absoluto medio RGB por píxel, 0–255, sobre todos los píxeles
  del cliente, sin excluir el chrome ni aplicar máscaras. Un valor menor indica
  mayor parecido de color y composición; no mide legibilidad, accesibilidad ni
  rendimiento.
- Los recorridos buscan el mismo estado cuando el arnés lo permite:
  `05b-now-queue` se captura tras aparcar el puntero en la barra de título,
  esperar 2,25 s y dejar que la portada se expanda; `04-now-playing` se toma al
  comienzo de la reproducción. `05-now-lyrics` puede variar respecto de la
  referencia Qt porque esta se capturó durante la transición de verso, y
  `06-queue` porque el recorrido Rust venía de una prueba de seek (1:19) frente
  a 0:05 en Qt.

### Resultados de composición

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
| En reproducción · Cola (reposo) | 2,75 | 5,61 | 4,36 | 6,13 |
| Cola lateral | 6,30 | 5,94 | 6,96 | 6,97 |
| Media de las once parejas | 4,55 | 4,31 | 5,81 | 5,31 |

Mejoras frente a las corridas previas disponibles en `target/ui-captures`, que
no son todas del mismo corte:

| Escena | Antes | Después |
|---|---:|---:|
| 05b-now-queue · 1280 oscuro | 7,26 | 2,75 |
| 05b-now-queue · 1280 claro | 16,63 | 5,60 |
| 05b-now-queue · 960 oscuro | 15,10 | 4,37 |
| 05b-now-queue · 960 claro | 14,63 | 6,14 |
| 04-now-playing · 1280 oscuro | 3,32 | 2,97 |
| 04-now-playing · 1280 claro | 10,27 | 4,63 |
| 04-now-playing · 960 oscuro | 15,74 | 4,90 |
| 04-now-playing · 960 claro | 11,50 | 5,78 |

La mayor variación está en el estado de reposo de «En reproducción». Antes la
portada mantenía 376 dp y los controles seguían visibles en la pestaña Cola;
ahora la portada crece hasta ~443,7 dp en 1280 × 800 y el borde superior del
bloque de título y metadatos coincide con Qt a 1 px en la captura de
1600 × 1000 (`y = 718` frente a `717`). En la letra, la caja de línea y el
espaciado entre versos se ajustaron a la métrica de Qt.

En la iteración final, las mejoras visibles más claras respecto de `parity8`
fueron Canciones (5,64 → 5,38 en 1280 oscuro y 6,68 → 6,35 en 960 oscuro),
Artistas (5,99 → 5,93 y 7,64 → 7,53), Búsqueda (3,87 → 3,83; 6,25 → 5,28 en
960 oscuro) y el título activo de la cola lateral. En Artistas, el kicker
«TU MÚSICA» y el índice «02» quedaron en `y = 37..48` físicos, la misma caja
que Qt a 1280 × 800. La letra activa usa peso 650 y tracking −0,55 como QML:
la anchura visible del verso de prueba coincide a 1 px; su MAE directo no es
concluyente porque la captura Qt de `05-now-lyrics` cae a mitad de la
animación de cambio de verso. En `09-search` la X de limpiar ocupa
`x = 227..235`, igual que Qt, y un clic real en `09b-search-cleared` vacía la
consulta y deja la vista de búsqueda vacía.

Verificación funcional: `cargo test -p ciacco-desktop-ui --lib --locked` da
**88 aprobadas, 0 fallidas**. `cargo fmt -p ciacco-desktop-ui -- --check` y
`cargo clippy -p ciacco-desktop-ui --all-targets --locked -- -D warnings` pasan;
solo quedan los dos avisos del `cpal` vendorizado, fuera del crate. Los cuatro
recorridos de `smoke.ps1` terminan con `smoke ok: 0` y cubren portada del dock,
Escape, F, L, pestaña Cola, silencio, seek, búsqueda, cambio de tema y
guardar/vaciar cola. El recorrido ancho también limpia la búsqueda con la X.

### Memoria y CPU del Release actual

Tres rondas con `crates/desktop-ui/measure.ps1` a 1280 × 800 lógicos, tema
oscuro y audio con volumen 0. Se comparan con las tres rondas del mismo tamaño
del 23 de diciembre que ya estaban registradas.

| Fase | Privada 23 dic MiB | Privada final MiB | VRAM 23 dic MiB | VRAM final MiB | CPU 23 dic % | CPU final % |
|---|---:|---:|---:|---:|---:|---:|
| Inicio | 64,22 | 70,53 | 22,03 | 24,79 | 0 | 0 |
| Canciones en reposo | 66,00 | 71,16 | 21,98 | 24,87 | 0 | 0 |
| Scroll de Canciones | 68,08 | 73,97 | 21,57 | 25,03 | 13,25 | 14,98 |
| Inicio reproduciendo | 76,19 | 81,61 | 22,93 | 25,62 | 40,45 | 50,29 |
| En reproducción · Letra | 79,81 | 91,50 | 24,24 | 31,06 | 32,69 | **20,92** |
| En reproducción · Cola | 79,84 | 90,38 | 24,32 | 31,01 | 37,61 | 23,84 |
| En reproducción en pausa | 79,52 | 89,27 | 24,32 | 31,01 | 0 | 0 |
| Inicio en pausa | 79,48 | 88,95 | 24,32 | 31,01 | 0 | 0 |

Pico privado: 81,82 → 91,91 MiB. VRAM dedicada máxima: 24,32 → 31,08 MiB;
compartida máxima: 5,92 MiB. Residente máximo: 81,34 MiB. La inversión en dos
capas fuera de pantalla suma unos 4,1 MiB de VRAM dedicada frente al corte
inmediatamente anterior sin capas y reduce el pico privado de 93,80 a
91,91 MiB. Aun así,
el proceso sigue por debajo de la referencia Qt del 23 de diciembre (206,83 MiB
privados en Inicio y 304,46 MiB en «En reproducción»; 57,91 y 70,76 MiB de
VRAM).

La CPU medida en Letra es 20,92 % de un núcleo lógico y la privada mediana
91,50 MiB (medias por ronda 89,87–91,90 MiB; el detalle está en
`summary.json`). Sin las capas, la misma vista medía 83,71 %. La Cola baja de
44,97 a 23,84 %.
`profile.rs`, activado solo con `CIACCO_UI_PROFILE=1`, atribuyó antes el coste
a los pases de DirectWrite de los versos difuminados; ahora se dibujan una vez
en una textura D2D y se componen, mientras el verso activo y su palabra se
siguen dibujando en vivo. Inicio reproduciendo sigue siendo el pico de CPU
(50,29 %) por la Sinestesia; no hay medición de FPS/p95 que acredite fluidez a
144 Hz.

### Límites

1. La comparación cubre composición y color con un único perfil sintético; no
   cubre otro hardware, perfiles reales, letras remotas ni cuentas.
2. No se midió FPS ni p95 (PresentMon devuelve acceso denegado sin privilegios).
   La CPU no acredita fluidez.
3. La pestaña Artista no tiene captura Qt de esta tanda. Tampoco se comparan
   hovers de Qt que el arnés deja activos en algunas filas, ni los controles
   ausentes en Rust (Reproductor flotante, Asistente de letras, origen de la
   letra y acciones por fila de la cola). El editor hexadecimal de «Colores
   personalizados» sí está implementado y cubierto por pruebas de módulo y
   estado, pero el smoke visual no opera sus campos.
4. El salto de verso en Letra es inmediato; no se reprodujo la animación de
   desplazamiento de Qt. Esto también explica parte del MAE de `05-now-lyrics`,
   donde la captura Qt queda a mitad de transición.
5. No se repitieron todavía las pruebas de accesibilidad, IME, arrastrar y
   soltar, multimonitor, recuperación gráfica ni ejecución prolongada. La
   decisión de mantener Qt como escritorio principal no cambia con esta pasada.

## Shell nativo Rust · 23 de diciembre de 2026

**Parcial.** `crates/desktop-ui` implementa un shell de escritorio completo sobre
[`ciacco-core`](../../crates/ciacco-core/src/lib.rs) con Direct3D 11, DXGI
`FLIP_DISCARD`, Direct2D y DirectWrite, sin QML ni Qt. Incluye Inicio, navegación
local, búsqueda, Ajustes, reproductor, vista «En reproducción» de dos columnas,
letra sincronizada, Cola, Artista, tres modos de Sinestesia, carátulas y temas
claro/oscuro. No es todavía el escritorio predeterminado ni una migración
cerrada. El contrato y el alcance están en el
[README del crate](../../crates/desktop-ui/README.md) y en los
[contratos propuestos](../desarrollo/contratos-renderer.md).

Máquina: Windows 11 Pro 26300, i5-12450HX, RTX 3050 Laptop 6 GB, 1920 × 1080 a
144 Hz, escala 125 %. Git `main` en `2fe70857`, con los cambios locales del
shell y la documentación. Binario
`target/release/ciacco-desktop-rs.exe`, 28 042 240 bytes (26,74 MiB), SHA-256
`DC1054EBB906C0C8FBFA7C7D8F984432F7279CA35C96FCCCA11DA5F21DAD3693`.

### Material y método

- Perfil sintético de 416 FLAC y 104 portadas en
  `target/bench-memory-a0680ba07b834d61bc71b7ead89eb6bb/profile-art`. Cada ronda
  copia el perfil a `%TEMP%`, elimina bloqueos y sesión de la copia, inyecta ocho
  versos sincronizados y usa `volume=0` para abrir el audio real sin ruido. La
  copia se borra al terminar. No se modificó ningún perfil personal.
- Tres rondas nuevas con `crates/desktop-ui/measure.ps1` a 1536 × 816 lógicos
  (1920 × 1020 físicos), tema oscuro y audio activado. El proceso se muestrea
  cada ~140 ms con `PrivateMemorySize64`, `WorkingSet64`, tiempo de CPU y el
  contador `GPUProcessMemory` de Windows (`DedicatedUsage` y `SharedUsage`) cada
  ~750 ms. Se recorren arranque, Inicio, Canciones, scroll, Inicio reproduciendo,
  «En reproducción», Cola, pausa y regreso a Inicio. Una ronda diagnóstica
  adicional usa tema claro.
- `cargo test -p ciacco-desktop-ui --locked`: **45 aprobadas, 0 fallidas**.
  `cargo fmt -p ciacco-desktop-ui -- --check` y
  `cargo clippy -p ciacco-desktop-ui --all-targets --locked -- -D warnings`
  pasan, con dos avisos del `cpal` vendorizado fuera del crate.
- `crates/desktop-ui/smoke.ps1` con el Release final a 960 × 620 y 1280 × 800,
  en claro y oscuro, con 104 carátulas variadas y ocho versos. Comprueba con
  clic real portada del dock, `Escape`, `F`, `L`, pestaña Cola, silencio y
  restauración de volumen, seek, búsqueda, Ajustes y cambio de tema. El seek
  mueve la posición de 0:05 a 1:15 y la letra cambia de verso. No se hizo
  escucha física ni prueba de teclas multimedia del equipo.

### Resultado

Mediana de tres rondas. En cada fase se promedia la memoria y la CPU de la
ronda; la tabla muestra la mediana de esas medias y el rango entre rondas.
CPU es el porcentaje de un núcleo lógico.

| Fase | Privada MiB | Residente MiB | VRAM dedicada MiB | CPU de un núcleo |
|---|---:|---:|---:|---:|
| Arranque | 64,47 (64,22–65,61) | 59,92 | 24,53 | 1,64 % |
| Inicio | 64,48 (64,22–65,61) | 59,92 | 24,53 | 0 % |
| Canciones en reposo | 66,59 (66,49–67,59) | 61,66 | 24,49 | 0 % |
| Scroll de Canciones | 68,80 (68,71–69,67) | 63,25 | 24,07 | 10,70 % |
| Inicio reproduciendo | 77,61 (76,11–78,14) | 74,64 | 25,43 | 48,50 % |
| En reproducción · Letra | 81,37 (80,00–81,76) | 76,84 | 26,74 | 35,72 % |
| En reproducción · Cola | 81,57 (80,06–81,83) | 76,98 | 26,82 | 36,61 % |
| En reproducción en pausa | 81,50 (79,73–81,82) | 76,66 | 26,82 | 0 % |
| Inicio en pausa | 81,46 (79,68–81,77) | 76,58 | 26,82 | 0 % |

Pico privado de todo el recorrido: **82,29 MiB**. Pico residente: 81,35 MiB.
VRAM dedicada máxima: 26,82 MiB. VRAM compartida máxima: 4,01 MiB. La ronda
clara dio 63,97 MiB en Inicio, 80,92 MiB en «En reproducción» y 26,82 MiB de
VRAM máxima. La medición de 1280 × 800 en tres rondas dio 64,22 MiB en Inicio,
79,81 MiB en «En reproducción» y 81,82 MiB de pico privado.

### Contraste con el escritorio Qt

La [referencia Qt de este documento](#interfaz-rust-frente-a-qt-quick--23-de-diciembre-de-2026)
se midió en la misma máquina y resolución lógica con 417 pistas y 71 portadas,
audio real, perfil local y tres rondas. No es un perfil idéntico. La comparación
es de orden de magnitud y debe repetirse con el mismo fixture cuando se cierre
la paridad.

| Fase | Qt privada MiB | Shell Rust privada MiB | Diferencia | Qt VRAM MiB | Rust VRAM MiB | CPU Qt | CPU Rust |
|---|---:|---:|---:|---:|---:|---:|---:|
| Inicio | 206,83 | 64,48 | −142,35 (−68,8 %) | 57,91 | 24,53 | 1,51 % | 0 % |
| Inicio reproduciendo | 287,77 | 77,61 | −210,16 (−73,0 %) | 62,60 | 25,43 | 51,77 % | 48,50 % |
| En reproducción | 304,46 | 81,37 | −223,09 (−73,3 %) | 70,76 | 26,74 | 40,55 % | 35,72 % |
| Inicio en pausa | 287,53 | 81,46 | −206,07 (−71,7 %) | 62,69 | 26,82 | 14,13 % | 0 % |

La VRAM de Qt es la de una ronda completa con contadores GPU, no una mediana de
tres. La CPU de Qt es la mediana de tres rondas de un recorrido distinto. La
comparación de CPU no permite concluir una mejora de fluidez porque no se midió
FPS ni p95. La diferencia de memoria y VRAM sí es consistente en todas las
fases y rondas, y se mantiene al añadir la vista «En reproducción» con
Sinestesia y la cola. El ejecutable Rust pesa 26,74 MiB frente a 55,41 MiB del
`ciacco_desktop.exe` Qt de `target/qt-release`, una diferencia de archivo, no
del paquete instalado.

### Lectura y límites

1. **El ahorro de memoria sobrevive al shell completo.** El proceso queda entre
   ~64 y ~82 MiB privados en un recorrido que incluye 416 pistas, 104 portadas,
   audio, letra, cola y Sinestesia. Frente a Qt reduce ~142–223 MiB privados y
   ~33–44 MiB de VRAM dedicada en las fases comparadas.
2. **La pausa detiene el coste de dibujo.** CPU medida en pausa: 0 % de un
   núcleo, frente a 14,13 % en la referencia Qt de Inicio en pausa. La memoria
   no baja al pausar porque las carátulas y la escena quedan retenidas, igual
   que en Qt.
3. **No hay visto bueno para retirar Qt.** El shell no cubre todavía plugins y
   cuentas, catálogo remoto, ecualizador por dispositivo, accesibilidad/Narrator,
   IME, teclas multimedia físicas, arrastrar y soltar, multi-monitor, bandeja,
   actualizador, recuperación de dispositivo gráfico ni letras superpuestas en
   ventana independiente. Tampoco se midió FPS/p95. PresentMon 2.6.1 está
   instalado, pero la captura ETW exige privilegios administrativos o pertenecer
   a `Performance Log Users` y devolvió acceso denegado.
4. **Decisión de esta iteración.** Continuar el desarrollo del shell Rust como
   rama experimental y mantener Qt como producto y referencia visual. El margen
   de ~3,5× menos RAM privada y ~2,5× menos VRAM dedicada justifica la
   migración incremental. La sustitución completa necesita paridad funcional,
   accesibilidad, medición de cadencia y pruebas de recuperación.

Artefactos ignorados por Git: `target/bench-native-ui/dark-1536x816-r3/summary.json`,
`target/bench-native-ui/dark-1280x800-r3/summary.json`,
`target/bench-native-ui/light-1536x816-r1/summary.json`,
`target/ui-captures/smoke17-dark`, `smoke17-light`, `smoke17-960-dark` y
`smoke17-960-light`.

## Prueba integrada en Rust · 23 de diciembre de 2026

**Parcial.** Primer prototipo vertical que ejecuta en un mismo proceso el
[`ciacco-core`](../../crates/ciacco-core/src/lib.rs) real con audio, el
[`rust-shell`](../../bench/arena/rust-shell/README.md) y un renderer
Direct2D/Direct3D 11 + DXGI + DirectWrite, sin QML ni Qt. Máquina de
referencia: Windows 11 Pro 26300, i5-12450HX, RTX 3050 Laptop 6 GB, 1920 × 1080
a 144 Hz. `target/release/ciacco-rust-shell.exe` SHA-256
`24BE3C79726E72EFF947534218B3F6FFE4962209A58C1F6E316CA8E624D02789`.

### Material y método

- Fixture sintético generado con `bench/windows-memory.ps1`: 416 FLAC, 104
  portadas de 768 × 768 y una letra `.lrc` local. Perfil copiado a una carpeta
  nueva por ronda; volumen 0 para abrir el audio sin ruido. Cero red, agentes y
  sincronización.
- El perfil se indexó con el escritorio Qt y se midió en él una ronda de
  referencia a 1920 × 1080 físicos (`target/bench-memory-a068…/1-full`) con
  QML/D3D11, `--smoke`, `--qa-frame-count` y audio real.
- Tres rondas nuevas del prototipo, ventana borderless de 1920 × 1080
  físicos, 416 pistas cargadas, 104 miniaturas más una portada grande, letra
  local, barras de nivel reales del motor y audio activo. `measure-integrated.ps1`
  rechaza si las pistas/portadas faltan, si la posición no avanza o si la pausa
  no la retiene.
- `cargo build --release --locked`: correcto con `opt-level=3`, LTO thin,
  `codegen-units=1`, strip. `cargo clippy --lib --locked -- -D warnings`,
  `cargo test --lib --locked render::tests` (3 pruebas), y
  `cargo tree -i cpal` resolviendo `vendor/cpal`. El snippet de render se probó
  aislado y el crate entero compiló en Release.
- Sigue abierta la instancia de Ciacco del usuario durante las mediciones; no
  se manipula. Los archivos temporales no se versionan.

### Resultado integrado y comparación con Qt Quick

Mediana de tres rondas del prototipo. `Privada` promedio y rango de los
promedios; el pico mayor de las tres se indica aparte. Memoria en MiB, CPU en
porcentaje de un núcleo lógico.

| Fase del prototipo | Privada media (rango) | Residente media | VRAM dedicada | CPU activa | FPS |
|---|---:|---:|---:|---:|---:|
| Biblioteca en reposo | 62,43 (62,15–64,23) | 56,93 | 25,31 | 0 % | ~1 |
| Scroll de 416 pistas | 70,36 (70,25–71,01) | 62,90 | 26,89 | 23,45 % | 69,9¹ |
| En reproducción | **76,23** (76,00–77,34) | 70,47 | 29,12 | 13,55 % | 60,0 |
| Pausa | **76,75** (76,69–77,82) | 71,08 | 29,13 | 0 % (0 cuadros) | 0 |

¹ El scroll pide 60 cuadros/s. El contador incluye los redibujados adicionales
de la llegada de portadas, de ahí el valor ~70.

El pico de privada en scroll fue mediana 73,91 MiB (rango 73,05–74,02). Las
104 miniaturas (más la grande) ocuparon 3,17 MiB
lógicos de texturas al final. Se cargaron las 104 portadas en las tres rondas,
la letra tuvo 2 líneas y `playback` avanzó de ~20–190 ms hasta ~9,8–10,0 s.
La pausa mantuvo la posición sin un solo redibujado en las tres rondas. El
cambio de fase a pausa se confirmó con 0–0,42 % de CPU.

Añadir una caché sin límite de todas las disposiciones DirectWrite de la
biblioteca bajó CPU a ~14 % pero sumó ~11 MiB privados (82,6 MiB activos). Se
acotó a una cola FIFO de 256 disposiciones: el proceso final queda en 76,2 MiB
activos y reduce CPU a 13,55 %; 59,96–60,10 FPS en las tres rondas.

| Fase equivalente en Qt Quick | Privada | Residente | VRAM dedicada | CPU | FPS |
|---|---:|---:|---:|---:|---:|
| Inicio | 198,98 | 189,63 | 57,55 | 1 % | 0 |
| Canciones | 211,86 | 203,52 | 54,53 | 32,78 % | 139,86 |
| En reproducción | **321,02** | 302,29 | **73,24** | 19,95 % | 110,55 |
| Inicio en pausa | 294,75 | 293,90 | 62,48 | 7,49 % | 17,58 |

Frente al escritorio Qt en la fase de reproducción, el prototipo reduce
**244,79 MiB de RAM privada (−76,3 %)**, **231,82 MiB de residente (−76,7 %)**
y **44,12 MiB de VRAM dedicada (−60,2 %)**. En pausa reduce 218,00 MiB privados
y deja de redibujar. En la referencia de biblioteca reduce 149,43 MiB privados
frente a Canciones de Qt. La comparación de CPU no favorece al prototipo en
cadencia: Qt produce más cuadros por segundo y el coste por cuadro de
DirectWrite aún es mejorable. Tras anclar los cuadros a una rejilla fija de
60 Hz, el prototipo obtuvo 59,96–60,10 FPS en las tres rondas. Una ronda con
objetivo 144 Hz alcanzó 109,1 FPS en reproducción (19,75 % de CPU, 75,46 MiB
privados) y 102,8 FPS en scroll (40,19 % de CPU, 70,52 MiB privados). Qt Quick
alcanzó 110,55 FPS en reproducción con 19,95 % de CPU y una interfaz más
completa. El prototipo aún no iguala la cadencia a 144 Hz. La ganancia
demostrada es de memoria y de redibujado detenido en pausa.

### Coste oculto comprobado: caché de portadas

Una ronda diagnóstica con `--full-cover-cache` retuvo las 104 portadas
decodificadas a 768 × 768 en RAM (245 366 784 B ≈ 234 MiB). El proceso subió a:

| Fase con caché completa | Privada | VRAM dedicada | CPU |
|---|---:|---:|---:|
| Biblioteca en reposo | 297,98 MiB | 25,33 MiB | 0,42 % |
| Scroll | 306,03 MiB | 26,58 MiB | 25,88 % |
| En reproducción | 311,48 MiB | 29,12 MiB | 15,94 % |
| Pausa | 311,94 MiB | 29,12 MiB | 0 % |

La caché de retratos completos borra casi todo el ahorro y queda en el rango
del escritorio Qt. Por tanto, el resultado favorable exige redimensionar en
segundo plano, subir solo miniaturas/portada visible, liberar las copias CPU y
acotar el presupuesto. El prototipo usa 24 MiB lógicos y mantiene ~3,2 MiB de
texturas; su reemplazo es básico, aún sin LRU fina.

### Lectura

1. **El ahorro se mantiene al integrar el núcleo real**, no era solo efecto de
   una escena aislada ni del proceso de `arena`. Con 416 pistas, audio real,
   portadas y letras, el prototipo queda en ~76 MiB privados frente a 295–321
   MiB del escritorio Qt.
2. **La ganancia es condicional a una caché de imágenes disciplinada.** Retener
   las 104 portadas originales suma 234 MiB y aproxima el prototipo a Qt. Es la
   primera trampa real que podía invalidar la conclusión.
3. **Todavía no autoriza una migración completa.** El prototipo no implementa
   Inicio, Álbumes, Artistas, Búsqueda, Cola, EQ, Ajustes, Studio, plugins
   remotos, Sinestesia/Lava/Rorschach, accesibilidad, IME, teclado multimedia,
   bandeja, updater ni multi-monitor. La caché acotada de disposición ya
   sostiene 60,0 FPS, pero a 144 Hz el prototipo se queda en ~109 FPS y el coste
   por cuadro sigue siendo superior al de Qt. Hay que optimizar antes de decidir.
4. **Continuar el prototipo es razonable; declarar terminada la migración no.**
   El siguiente corte debe añadir las vistas/efectos que faltan y medir CPU,
   p95, teclado/foco y accesibilidad sobre el mismo perfil. Si esos costes
   mantienen el proceso por debajo de ~100–140 MiB y la cadencia aceptable,
   migrar el shell gana sentido; si la caché o los efectos lo devuelven a
   ~200–250 MiB, Qt Quick sigue siendo la opción sensata.

Artefactos: `bench/arena/out/integrated-0cf21798e133485b9de873279009f641`
(tres rondas de medición), `.../integrated-32ad22d4dfdd489bad7a75ded32f88f2`
(ronda con las cuatro capturas), `.../integrated-3926026f13a34fe5a61b197ea4c62128`
(diagnóstico de caché completa), `.../integrated-7e76c4efdc584272a64ee215a2454034`
(diagnóstico a 144 Hz) y `target/bench-memory-a0680ba07b834d61bc71b7ead89eb6bb/1-full`
(referencia Qt). Las copias de perfil bajo `out/` son sintéticas y están
ignoradas por Git.

## Interfaz Rust frente a Qt Quick · 23 de diciembre de 2026

**Parcial.** Windows 11 Pro 26300, i5-12450HX, RTX 3050 Laptop 6 GB
(controlador 32.0.16.2140), 1920 × 1080 a 144 Hz, escala del 125 %. Rust y Cargo
1.99.1 GNU, Qt 6.12.1 con MinGW 15.1.0. Rama `main` en `2fe70857` con los
cambios locales de laboratorio y sitio. Es un ensayo de arquitectura y coste,
no una aceptación del reproductor ni una migración realizada.

### Motores aislados

Tres procesos nuevos por variante, en Release y con el orden inicial rotado.
Cada uno dibuja la misma escena `Flores` de 1120 × 700 durante 10 s en pausa y
10 s animando a 60 Hz. Privada y residente son medianas en MiB. VRAM es memoria
dedicada del proceso según el contador `GPUProcessMemory` de Windows. CPU es
el porcentaje de un núcleo lógico. El rango entre corchetes es mínima–máxima
de las tres rondas.

| Binario | Privada pausa / activa | Residente activa | VRAM activa | CPU pausa / activa | FPS / p95 | Veredicto |
|---|---:|---:|---:|---:|---:|---|
| `qt-painter` | 14,20 / 14,51 | 29,54 | contador GPU ausente | 0 / 28,61 % [28,37–28,71] | 60 / 17,16 ms | Pasa |
| `d2d-dxgi` | 61,73 / 61,65 [61,06–61,93] | 51,64 | 16,54 | 0 / 7,44 % [7,10–8,33] | 60 / 17,17 ms | Pasa |
| `d2d` | 64,80 / 63,41 [62,51–64,19] | 50,72 | 16,60 | 0,31 % / 2,47 % [2,47–4,95] | 60 / 17,20 ms | Supera 64 MiB en pausa |
| `qtquick` | 66,79 / 67,58 [67,35–68,90] | 66,41 | 19,30 | 0,31 % / 13,61 % [11,47–14,55] | 62,6 / 21,16 ms | Supera 64 MiB privados. Una ronda alcanzó 1,54 % en pausa. |

- `qt-painter` usa QPainter sobre QImage y softbuffer. Es la referencia de
  mínima memoria. No se le asigna instancia GPU, por lo que la celda queda
  vacía en vez de inventar un cero medido.
- `d2d-dxgi` usa Direct3D 11, swap chain DXGI `FLIP_DISCARD` e
  `ID2D1DeviceContext`. Libera las copias CPU después de subir las texturas.
  Pasa el presupuesto de memoria y mantiene 60 FPS.
- `qtquick` es un `QQuickWindow` propio con `QQuickItem` y nodos
  `QSGSimpleTextureNode` sobre D3D11. Aísla el scene graph de Qt Quick y el
  trabajo de sus texturas. No carga el árbol QML del escritorio real.
- En el corte anterior, `tiny-skia` gastó ~14,9 MiB privados pero solo
  alcanzó 30 FPS con ~59 % de un núcleo. `femto` (~75 MiB activos), `macro-ui`
  (~121 MiB) y `wgpu-ui` (~322 MiB) superaron el presupuesto de memoria.

Los binarios medidos en este corte fueron `qt-painter.exe`
`24CDB0E5D5CE4B0DFAD97DDEC8B613B95BCB51F9CD5455E21A3722D8F4B31E35`,
`d2d-dxgi.exe`
`BE1C5F786DD314B38A25996956BDC7B322C1ADEAB616BFA50254C7193C7F116B`,
`d2d.exe` `B0B438675BADD8AE471D0E4B63489A7641505FC68ABF4464603F731F16571E94`
y `qtquick.exe`
`D2179E64AEC34CD9E82509AC16FDE3EEB84E5E0B3B16FA972AC8552E00C23847`.

### Escritorio real, núcleo y modo Lite

Se copió la biblioteca real a `%TEMP%` mediante una copia consistente de SQLite,
sin `agent.json`, plugins, sesión ni red, con volumen reducido al 8 %. El
perfil original no se modificó. Había otra instancia de Ciacco abierta por el
usuario y no se cerró: afecta la variabilidad de CPU y p95, no la memoria del
PID que se mide. Se recorrió con `--smoke --qa-frame-count --qa-probe-ms=150
--smoke-hold=3200` y audio real activado.

Tres recorridos completos con el escritorio `target/qt-release/ciacco_desktop.exe`
(SHA-256 `349A26CD3F49501CC1FEFBA1685EEE0C07F16EF496DF34FF1627D8CA1F784A6C`),
417 pistas locales y 71 portadas:

| Fase | Privada mediana (rango) | Residente mediana | CPU de un núcleo mediana (rango) |
|---|---:|---:|---:|
| Inicio | 206,83 MiB (206,82–209,82) | 194,78 MiB | 1,51 % (1,49–4,52) |
| Reproducción tras pulsar | 219,65 MiB (217,78–222,76) | 215,44 MiB | 28,57 % (24,63–35,79) |
| Canciones | 215,59 MiB (214,76–219,08) | 204,29 MiB | 27,55 % (25,41–30,39) |
| Inicio reproduciendo | 287,77 MiB (285,41–294,05) | 288,52 MiB | 51,77 % (39,57–58,27) |
| Inicio en pausa | 287,53 MiB (285,34–294,32) | 288,54 MiB | 14,13 % (12,91–16,37) |
| En reproducción | 304,46 MiB (300,45–312,42) | 288,09 MiB | 40,55 % (25,16–47,23) |

Otras fases: Cola 271,57 MiB, Ecualizador 274,98 MiB, Estudio de letras
292,10 MiB y Álbumes 241,33 MiB. En una ronda completa con contadores GPU,
la memoria dedicada fue 57,91 MiB en Inicio, 54,88 en Canciones, 62,69 en
Inicio en pausa, 62,60 reproduciendo y 70,76 en «En reproducción». El perfil
vacío por `windows-memory.ps1` dio 169,86–218,18 MiB privados y 50–54,95 MiB
dedicados según la fase.

En un recorrido diagnóstico con `bloomIntensity=off`, la memoria no bajó:
Inicio 211,27 MiB, Inicio reproduciendo 284,18 MiB y «En reproducción»
311,54 MiB. Con `liteMode=true` y sin bloom, un recorrido separado dio:

| Fase con Lite | Privada | VRAM dedicada | CPU de un núcleo |
|---|---:|---:|---:|
| Inicio | 177,01 MiB | 42,18 MiB | 1,00 % |
| Canciones | 190,41 MiB | 42,34 MiB | 34,24 % |
| Inicio reproduciendo | 254,66 MiB | 45,35 MiB | 3,96 % |
| Inicio en pausa | 252,69 MiB | 45,35 MiB | 2,31 % |
| En reproducción | 257,40 MiB | 43,93 MiB | 19,77 % |

Lite ahorra unos 29–51 MiB privados y 12–27 MiB de VRAM en esas fases, a costa
de desactivar efectos y buena parte de las animaciones. Es un único recorrido
diagnóstico, sin mediana de tres, y no implica que la interfaz conserve su
identidad o cadencia completas.

El núcleo aislado se midió con `target/release/ciacco.exe` recompilado en este
pase (SHA-256 `6A287E2A862BD56959BDE6A847E786AAA260210E94C04D1D228F54A50D74BA29`):

| Proceso del núcleo | Privada | Residente | CPU de un núcleo |
|---|---:|---:|---:|
| `daemon --no-audio`, perfil vacío | 5,61 MiB | 12,18 MiB | 0 % |
| `daemon`, perfil vacío, audio abierto sin reproducir | 5,18 MiB | 11,62 MiB | 0 % |
| `daemon` reproduciendo un FLAC local real | 8,03 MiB | 22,65 MiB | 1,82 % |

En la reproducción del FLAC, `playback` confirmó `playing=true` y la posición
avanzó hasta 8 102 ms durante la ventana de muestreo. No se hizo escucha
subjetiva ni análisis de cortes; el perfil de audio real se usó solo para medir.

### Lectura para decidir

1. **Modificar Qt Quick tiene techo bajo para memoria.** La aplicación real
   usa 206–304 MiB privados frente a 67–69 MiB del scene graph aislado, unos
   5–8 MiB del núcleo y 16–19 MiB de VRAM del renderer Rust. El coste extra
   dominante no está en la GPU ni en el núcleo, sino en el modelo QML y sus
   recursos vivos. Lite recupera ~30–51 MiB, pero deja el suelo en 177–257 MiB.
2. **La migración tiene margen demostrado.** Direct2D sobre DXGI cumple todos
   los cortes de la escena: 61,65 MiB privados activos, 16,54 MiB de VRAM,
   7,44 % de un núcleo y 60 FPS. Sumar el núcleo medido da una referencia
   inferior a ~70 MiB antes de modelos y cachés, frente a 304 MiB del ahora
   «En reproducción». Es una proyección, no una medición conjunta todavía.
3. **QPainter es referencia de mínima memoria, no el destino acordado.**
   14,51 MiB privados y 28,61 % de un núcleo no justifican por sí solos una
   nueva interfaz dependiente de Qt. `tiny-skia` en Rust no alcanzó la cadencia
   con el redibujado actual.
4. **Recomendación.** Conservar Qt Quick como producto y referencia visual,
   usar Lite solo como mitigación, y construir el siguiente prototipo vertical
   integrado en Rust con `ciacco-core` + Direct2D sobre DXGI antes de decidir
   una sustitución completa. Comparar accesibilidad, listas, efectos, audio
   físico y recuperación tras minimizar en esa segunda fase.

Reproducir el corte aislado desde `bench/arena` con el `PATH` de Qt/MinGW
descrito en su [README](../../bench/arena/README.md):

```powershell
cargo fmt --all -- --check
cargo clippy --release --workspace --locked --all-targets -- -D warnings
cargo test --release --workspace --locked
cargo build --release --workspace --locked
./measure.ps1 -Engines qt-painter,d2d,d2d-dxgi,qtquick
```

Artefactos: CSV de motores en `bench/arena/out/351bd854-66a3-4296-978b-278a42c304f5`
y `bench/arena/out/8162d945-0303-4122-9a24-9e8af9fb5711` para Qt Quick con
copias CPU liberadas; recorridos reales en `bench/arena/out/real-tour-*`.
Los datos personales solo existen en `%TEMP%` y no forman parte del repositorio.

## Maqueta Rust · 23 de diciembre de 2026

**Parcial.** `main` en `2fe70857` con maqueta y contratos locales sin seguimiento,
cambios previos de documentación y sitio. [Recorrido](../../bench/rust-renderer/README.md)
independiente de M1–M9. Binario Release `ciacco-mock.exe` con SHA-256
`08B0D9C9D763441C47F7A63C9AA3AE19F116B8B90882920B0989E3748C8A414C`.

| Área | Observación local |
|---|---|
| Equipo | Windows 11 Pro 26300, i5-12450HX, RTX 3050 Laptop 6 GB, controlador 32.0.16.2140, 1920 × 1080 a 144 Hz. Escala aparente 125 % por el ancho de ventana. |
| Maqueta | PowerShell 7.7, Rust y Cargo 1.99.1 GNU x64, rustfmt 1.10.0, Clippy 0.1.99, GCC/G++ WinLibs 16.2.0 en PATH, Macroquad 0.4.16. |
| Herramientas adicionales | Qt 6.12.1 con MinGW 15.1.0 del kit, CMake 4.4.3, Ninja 1.13.2, Python 3.12.10 y FFmpeg 9.0.2. Para [Qt](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/README.md) anteponer su MinGW en la consola de compilación. Windows Kits 10 registrado sin Include/Lib verificables, MSVC sin confirmar. |
| Móvil | En `C:\Android` hay JDK 21.0.13.1, SDK 37.1, build-tools 36.0.0 y NDK 30.0.16248370. ADB 37.0.1 en PATH, destinos Rust Android arm64 y x86_64 instalados. Configurar rutas por sesión según [Android](../../devices/README.md). |
| Delegación | Magpie ofreció `opencode-go/deepseek-v4.1-flash` y la delegación integrada con ese ID devolvió `hasTimedLyrics`, `lyric` y el truncado en `FloatingPlayer.qml`, comprobados en líneas 32, 40 y 383. Sin variante Free ni sesión CLI adicional. |
| Verificación | `check.ps1` pasó formato, Clippy, 4 pruebas, build y lectura de PNG. Inspección visual de 1120 × 700 y 420 × 820 en carpetas temporales distintas. |
| Ventana | Con ratón, Flores avanzó desde 1:16, pausa a 1:30, salto a 1:18 mantenido al abrir Cola. Pastel Room a 0:00 con nueva letra y portada, conservadas al estrechar a vertical. Espacio y flecha derecha simulados sin efecto visible. Repetir con teclado físico y foco confirmado. |
| Pausa inicial | Un proceso, tres intervalos consecutivos de 5 s tras espera de 5 s. CPU en % de un núcleo lógico 23,07 / 31,54 / 37,12. Privada 183,33 MiB en los tres. Residente 148,02 / 146,02 / 146,02 MiB. |

La repetición con `CARGO_TARGET_DIR` temporal vacío también pasó. El segundo
ejecutable tuvo SHA-256 `7F6EED8636169EB599AB9AA311CB0A3B12DDE91B4941159095D95FE2C978A22A`.
Los PNG de cada orientación coincidieron byte por byte según SHA-256.
La interacción y el muestreo corresponden al primer ejecutable.

La maqueta solicita cuadros en pausa. Muestreo exploratorio sin aislamiento de
carga ni control de energía. Faltan réplicas independientes, GPU, VRAM, tiempos
de cuadro y escena Qt equivalente. Sin conclusión de ahorro o causalidad.
Sin core, audio, perfil, dispositivos externos, superposición ni ejecución Android.

## Ola 10 · 23 de diciembre de 2026

Windows 11 x64, Rust GNU, Qt 6.12.1 / MinGW 15.10. Release en `target/qt-release` sobre la base `93f77cba` más el parche local de Ola 10 (sin `website/`). Perfiles temporales, fixture sintético de 416 FLAC y 104 portadas, 1536 × 816 lógicos al 125 % y pantalla de 144 Hz. No se ejecutó escucha física ni pruebas en Android.

| Comprobación | Resultado y límites |
|---|---|
| M1 · Integridad | `git diff --check` y `cargo fmt --all -- --check` limpios. `cargo clippy --workspace --locked -- -D warnings` aprobado (solo 2 avisos de la dependencia local `cpal`). |
| M1 · `cargo test --workspace --locked -j 1` | `ciacco-core` **534 aprobadas, 0 fallidas, 2 ignoradas** (incluye 57 de audio, 62 de `db::tests` y 51 de `sync::tests` en los módulos dirigidos); `desktop-ffi` **75 aprobadas, 0 fallidas, 1 ignorada**; CLI y puentes sin fallos. Las pruebas nuevas cubren seek con promoción pendiente, preload tras EOF/DecodeError, ReplayGain sin carrera, listas con enlaces, protocolo de sync v5, emparejamiento y descargas de plugins. |
| M1 · QML aisladas | `python -I scripts/test-quick.py`: **96 aprobadas, 0 fallidas**. |
| M2 · CTest | **3 de 3 suites**. `desktop_startup` **10/10** (incluye entrega grande, drenado hasta EOF y cliente atascado sin bloquear); `desktop_ui` **977 aprobadas, 0 fallidas, 8 omitidas** (shader nativo y fixture opcional); `desktop_smoke` aprobado. |
| M9 · Banco de biblioteca | 3 rondas: p95 **9 ms**, **144,0 fps** (668–687 cuadros), memoria privada de scroll **255,7–258,4 MiB** (pico 260,3–262,4), primera portada escrita 1 463–2 239 ms, última 1 587–2 336 ms, índice y portadas listos 2 015–2 988 ms, primer cuadro 1 020–1 289 ms. `lastRow` 124 frente a 135 histórica por diferencia de geometría/DPI, no por regresión de código; sin regresión frente a Olas 5–6. |
| M9 · Banco de Artistas | 3 rondas × 3 escenarios sin fallos. Lento: primer mosaico mediana 61,02 ms (56,96–61,11), portada visible 74,87, reproducir 69,77, biografía verificada 862,03, expandir 18,31, páginas 643,89 / 648,98, volver 51,74; 9 consultas de catálogo y 2 páginas. HTTP 503: 57,69 / 72,68 / 78,24 / volver 46,52; 1 consulta y 0 imágenes. Sin conexión: 58,81 / 76,97 / 75,69 / volver 48,37; 0 consultas. Sin POST. Todas las medianas quedan dentro de los rangos de Ola 5. |
| Binarios Release | `ciacco_desktop.exe` SHA-256 `f040cec4cfe9be2eaa88434b7372a11b233c59df5690c25b3b0d81c18c285838`; `ciacco_ui_tests.exe` `82f073c47c382501c85ab0b8bfdbdae41dece10649bae13af2c6c943118eb5ea`. |

## CI de v5.0.1 y de `main` posterior

- **Etiqueta `v5.0.1` · `e25d1ed4`.** El [run de la etiqueta](https://github.com/dbqp01/ciacco/actions/runs/50976087505) completó las tres suites CTest, la inferencia CLAP con el modelo, el empaquetado de Windows y los jobs de Rust y Android. La [publicación](distribucion.md#descarga-publicada) se recuperó aparte; el run conserva su fallo de publicación.
- **`main` · `3bdf0a13`.** [Rust, Windows y Android aprobados](https://github.com/dbqp01/ciacco/actions/runs/50983169065). Windows pasó las tres suites CTest, 96 pruebas QML aisladas y la verificación del despliegue; no generó una nueva release. El ensayo CLAP de la etiqueta no se repitió en este push. Estos resultados no son escucha física, prueba de una tecla multimedia real ni aceptación en un Android físico.

## Evidencia del 19 de diciembre de 2026

**Windows 11 x64 · `workstation-v5-candidate` · `32873af6` · resultado parcial.**
El escritorio y el ejecutor de interfaz se compilaron en Release con Qt 6.12.1
y GCC 15.1.0, desde una copia del commit sin las ediciones locales. M1 se
ejecutó en `a5318d73` con Rust 1.99.1 GNU. Se comprobó que el workspace de
Rust, los scripts y las dependencias de ese pase eran idénticos en ambos
commits. Se usaron perfiles temporales, proveedores simulados y renderizado
offscreen por software salvo donde se indica lo contrario.

| Comprobación | Resultado y límites |
|---|---|
| [M1 · Núcleo, puentes y CLI](../verificacion-v5.md#m1---core-rust-y-cli-workspace-completo) | Formato y Clippy aprobados. Dos avisos en la dependencia local `cpal`. Cargo registró **514 aprobadas, 0 fallidas, 3 ignoradas**. La [prueba de NTFS](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#detección-de-archivos-en-windows) pasó aparte. Sin ejecutar la consulta pública de artistas ni la inferencia CLAP. |
| Herramientas y controles | Pasaron las 8 pruebas de `scripts/tests/test_dev.py` y las 96 pruebas QML aisladas de `scripts/test-quick.py`. |
| [M2 · CTest](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#m2--escritorio-release-gate-local-de-qt) | **2 de 3 suites aprobadas**. `desktop_startup` pasó sus 7 casos y `desktop_smoke` completó el arranque con radio de prueba. `desktop_ui` registró **829 aprobadas, 6 fallidas y 3 omitidas**. CTest terminó con código 8. |
| Casos omitidos | Pasaron **los tres por separado** con el mismo ejecutor. [Vigilancia](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#detección-de-archivos-en-windows) con `CIACCO_TEST_LIBRARY_WATCH=1`, [álbum remoto y desenfoque](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#álbum-remoto-y-desenfoque-de-la-letra) con proveedor temporal nuevo y escritorio privado de Windows respectivamente. Se pidió D3D11 sin identificar el adaptador. |
| [M4 · Capturas](../producto/diseno.md#capturas-de-referencia) | Diez FLAC silenciosos con LRC. Dos pasadas, con y sin portada sintética, en 1536 × 864 y 960 × 620. **104 capturas**, 26 por combinación. Los seis pasos de búsqueda, selección, letra, salto, retorno y tema claro con movimiento reducido pasaron en las cuatro ejecuciones. Sin salida física, medición de GPU, lector de pantalla ni DPI mixto. |
| [M5 · Despliegue](../verificacion-v5.md#m5--empaquetado-windows-no-publica) | La comprobación de módulos Qt del CI pasó sobre 98 archivos y las importaciones del ejecutable. `package.py --verify-only` verificó el arranque aislado. `windeployqt` buscó bibliotecas en `PATH`, no encontró `dxcompiler.dll` ni `dxil.dll` y omitió traducciones por falta de `translations/catalogs.json`. Sin instalador ni firma. |
| [M8 · Proveedor de ejemplo](../integraciones/proveedores.md#comprobar-el-ejemplo-sin-reproducir-audio) | La CLI de pruebas rechazó la búsqueda con `defaultEnabled: false`. En un segundo perfil con el ejemplo habilitado, devolvió `toma-1`, una página siguiente vacía y `audio/wav` al resolver. El ID desconocido falló. Sin peticiones de audio. |
| Cuenta y cola | Pasaron la [lectura de cuenta](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_native_account_library.qml) y las [pruebas de Anterior, inserción y descarga](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_functional_regressions.qml). Se probaron denegación, reintento y respuesta tardía con servicios de prueba. Sin cuenta externa. |
| Sitio independiente | `npm ci` y `npm run build` generaron la página estática. El [diagnóstico aislado](https://github.com/dbqp01/ciacco/blob/473bc137/website/README.md#cómo-repetir-la-revisión-de-tipos-sin-tocar-el-proyecto) con `@astrojs/check` 0.9.12 y TypeScript 5.9.3 revisó 25 archivos sin errores, con dos sugerencias por parámetros sin usar en [Lyrics.astro](https://github.com/dbqp01/ciacco/blob/473bc137/website/src/components/Lyrics.astro). Estas herramientas aún no forman parte del lockfile del sitio. |

### Fallos de la suite de interfaz

Las repeticiones de diagnóstico usaron copias temporales de las pruebas.
Sus resultados sirven para localizar el problema. **Ese pase falló en `32873af6`**. Se conserva para reproducir el diagnóstico, no como estado de `main`; para el resultado integrado, consulta la sección anterior.

| Recorrido | Qué se observó | Qué comprobar antes de cerrar |
|---|---|---|
| [Géneros y favoritas](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_local_collections.qml) | La prueba activa «Ver canciones» en un estado transitorio. Al cargarse «Sin género», no aparece `songLove`. | En la copia pasó al elegir el grupo, comprobar el ID de la pista, entrar en Canciones por teclado y verificar la favorita al volver. |
| [Cola y radio](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_plugin_native_flow.qml) | La prueba espera tres filas. Hay cinco con la [radio simulada](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/fixtures/native_music_source.py). | Pasó al comprobar las tres rutas originales en orden y esperar después `radio-a` y `radio-b`. Conservar las comprobaciones de cancelación, reintento y letras. |
| [Barra lateral](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_sidebar.qml) | La prueba de `sources` espera «Fuentes». La ventana se identifica como «Plugins». | Confirmar nombre y destino juntos. Al cambiar solo la expectativa de texto, la suite de la barra pasó. |
| [Controles de plugins](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_plugin_controls.qml) · **2 casos** | Ambos buscan «Reproducir Nube» y no llegan a activar el control. | Con «Reproducir ahora: Nube» pasaron la cancelación, la recuperación del foco y la espera de una operación ya confirmada. |
| [Ajustes](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_settings.qml) | En 960 × 620, `test_silent_samples_are_opt_in` falla al comprobar la posición de «Luz y movimiento». Por separado pasó. | Repetir tras recorrer las demás secciones. Comprobar que el encabezado llegue al borde superior y que la vista previa solo se active a petición. Mantener abierta la causa de la diferencia. |

Con [M2](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#m2--escritorio-release-gate-local-de-qt) configurado,
repite cada archivo desde la raíz y conserva el informe de la suite completa.

```powershell
python -I scripts/dev.py ui local_collections --build-dir target/qt-release
python -I scripts/dev.py ui plugin_native_flow --build-dir target/qt-release
python -I scripts/dev.py ui sidebar --build-dir target/qt-release
python -I scripts/dev.py ui plugin_controls --build-dir target/qt-release
python -I scripts/dev.py ui settings --build-dir target/qt-release
```

**Otros diagnósticos.** Qt avisó de una dependencia circular en el texto
del [asistente de letras](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/components/LyricsAssistant.qml),
enteros sin valor en la [bienvenida](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/OnboardingJourney.qml)
y señales ausentes en dobles de prueba. En las cuatro ejecuciones M4 el
adaptador offscreen solo indicó que no admite `raise()`. El
[script histórico de Audius](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#m8--plugins) falló con el
proveedor desactivado. Ese resultado es independiente de las seis pruebas
de interfaz y de los casos de `sessionOnly` que pasaron en M1.

| Binario Release de `32873af6` | SHA-256 |
|---|---|
| `ciacco_desktop.exe` | `414542cc395199e5c437176ff7f0da2a81ad37ef07ec6fb57029a6fe3123a5d7` |
| `ciacco_ui_tests.exe` | `b76c06d7f94f0f3395f8829e6fe2c736745010fda69ffd027e118ec953e79d4b` |
