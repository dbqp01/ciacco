# Librería de sinestesia pura — propuesta para evaluar

> [!NOTE]
> **Propuesta no normativa, no implementada.** Sirve para decidir con benches si
> compensa extraer el campo de sinestesia a una librería independiente. El estado
> vigente está en `docs/checklist-producto-1.0.md`; los criterios de medición, en
> `bench/README.md` y `docs/verificacion-v5.md` (M9).

Estado: **propuesta** (2026-12-14). No implementada, no normativa. Existe para
decidir con benches si compensa rehacer el campo de sinestesia como librería
independiente y hiperoptimizada.

## Problema actual

El campo se monta desde `desktop/qml/effects/EffectCanvas.qml` (en el shell y en
En reproducción) y vive en `SynesthesiaField.qml` + `Synesthesia.js` + un `Canvas`
2D:

- Buffer de baja resolución (240×140 en el shell, 360×210 a pantalla completa) que
  se repinta por CPU en el hilo de GUI. `FrameAnimation` corre al ritmo del vsync,
  pero `Synesthesia.js` limita el avance de escena a 24 fps en el shell y ~60 fps
  en En reproducción mientras reproduce; los medidores se muestrean a 16/33 ms. La
  textura `Canvas.Image` se resube en cada repintado.
- La escena (orbes ambientales, aurora, bokeh) se calcula en JS y se pinta con
  `Canvas`.
- La paleta de sinestesia sale de un `Canvas` muestreador de 44×44 por portada
  (`Synesthesia.js::coverPalette`). Es distinta de la paleta de acento/Theme que
  extrae `ciacco-core` (`extract_accent_palette`) y cachea `Store.qml`
  (`coverPaletteCache`).
- `Synesthesia.js` ya separa simulación y pintura, y `createScene(palette,
  randomSource)` permite inyectar la fuente aleatoria para replay; el reloj y el
  backend de dibujo viven en QML.
- Modos: `lite`, `subtle`, `reduced` y `lava`/`aurora` están en
  `SynesthesiaField`/`Synesthesia.js`. `rorschach` es hoy un camino separado en
  `EffectCanvas.qml` (`Loader` + `Repeater` de 8 `Shape`s con `store.meters` cada
  32 ms) y sigue contemplado en el checklist v5; no es solo legado.

Referencia de cómo era antes: el `BloomCanvas` WebGL2 de 4.6.2 (orbes
procedurales a 1/4, blur separable, composite y aurora) en `src/`.

### Lo medido hasta ahora (release, RTX 3050, 1920×1080 al 125 %, 144 Hz)

| Escenario | Dato |
|---|---|
| Vista estática | 0 repintados del campo: `FrameAnimation` se detiene cuando la escena asienta (el shell puede seguir animando otras cosas) |
| Vista animada / navegación | 144 fps de vsync; ~6,4 ms de trabajo por frame (el periodo a 144 Hz es ~6,94 ms; falta precisar si la cifra es trabajo o intervalo) |
| Trabajo de GPU por frame | 0–5 ms (preliminar; `QSG_RENDER_TIMING` no mide tiempo de kernel GPU) |
| Arranque hasta primer frame | ~0,15 s |
| Carga de vista pesada | 0,1–0,3 s tras los arreglos de rendimiento de diciembre de 2026 |

Falta el número aislado del `Canvas` (CPU por frame con audio sonando). El primer
bench de esta propuesta es precisamente ese. Las cifras son preliminares y deben
repetirse con el protocolo de `bench/README.md` (Release, 3 corridas, mediana y
rango).

## Objetivo

1. **Librería pura**: sin dependencias de `Theme`, `Store`, Qt ni QML; entradas y
   salidas planas. Reutilizable en escritorio, Android y web/wallpaper.
2. **Hiperoptimización del render**: CPU ≈ 0 por frame, GPU < 0,5 ms a 1080p y
   coste independiente del tamaño de ventana. La GPU se mide con timer
   queries/RenderDoc/PIX, no solo con `QSG_RENDER_TIMING`; verificar que el render
   target fijo no escale con DPI.
3. **Paridad visual** con el campo actual, comprobada con capturas diferenciales,
   antes de retirar el `Canvas`.

## No objetivos

- No sustituye al DSP ni mide audio: consume bandas ya calculadas.
- No decide un look nuevo; primero paridad, después mejoras estéticas.
- No obliga a publicar la librería fuera del repo.

## Arquitectura propuesta

Dos capas con contrato plano entre ellas.

### 1. Núcleo puro (`synesthesia-core`)

Responsable de la simulación, no del dibujo:

- paleta → colores derivados (low/mid/high, neutro sin portada),
- envolventes con ataque/decay y normalización,
- campo: orbes (posición, radio, alfa, deriva), aurora, bokeh, lavado base,
- máquina de estados de entrada/salida y modo reducido (`still`),
- semilla determinista por pista para hacer morph en vez de pop.

Contrato aproximado (JS, ver pregunta abierta sobre Rust):

```js
const scene = createScene({ palette, seed, mode: "bokeh" | "lava" });
scene.setLevels(low, mid, high, kick, pan); // primitivos o buffer reutilizado
const frame = scene.advance(dtMs); // devuelve/actualiza la vista reutilizada; sin objetos nuevos por frame
scene.still();                     // movimiento reducido
```

La API propuesta cambia el contrato actual (`createScene(palette, randomSource)`,
`begin(now, mode)`, `advance(now, packet, tuning)`, `setPalette`, `resetEntry`,
`still(tuning)`). Si se adopta, adaptar los tests existentes en
`desktop/tests/quick/tst_synesthesia*.qml` y no crear objetos por frame en
`advance`: la vista debe reutilizarse o escribirse en un buffer plano.

### 2. Renderers intercambiables

- **GPU (`ShaderEffect`)** — el objetivo. Una sola pasada de fragmento en un
  render target de baja resolución fijo (p. ej. 256×144) escalado con filtrado
  bilineal:
  - orbes como círculos analíticos con caída suave (`smoothstep`) evaluados en el
    shader,
  - aurora con 2–3 octavas de seno/ruido barato,
  - uniforms: paleta (vec4), niveles, tiempo, opacidad; sin texturas por frame.
  - **Implementación a validar:** un `ShaderEffect` normal rasteriza según su
    tamaño lógico × DPR; si se exige resolución física fija, usar
    `layer.textureSize`, `ShaderEffectSource` o un FBO propio y medir a
    100/125/200 % DPI.
- **`Canvas` (fallback)** — el código actual, solo para backend software y CI.
- **WebGL2 (futuro)** — compartir la lógica del shader y compilar una variante
  GLSL ES 3.00 para web/wallpaper; no asumir que un `.qsb` se consume tal cual en
  un navegador. Wallpaper Engine sigue diferido a post-v5.0.

## Palancas de hiperoptimización

1. Render target de baja resolución **fijo**: el coste no depende del tamaño de
   ventana ni del DPI; validar la implementación del target fijo (ver arriba).
2. **Una draw call**: fuera los bucles de orbes en JS y los items QML por orbe.
   Verificar que el shader de una pasada mantenga la paridad visual; el bloom de
   `bench/effects` usa 5 pases con blur separable.
3. Uniforms a la frecuencia de las bandas (10–30 Hz), nunca a 144; la interpolación
   fina la hace la GPU con el tiempo transcurrido.
4. Cero asignaciones por frame: sin `QVariantMap`, sin JSON, sin objetos nuevos;
   `advance` debe reutilizar la vista o escribir floats/buffer fijo.
5. Pausa real: sin ventana activa/visible, en `lite` o en movimiento reducido, el
   reloj del campo no debe consumir ni un frame.
6. 30 Hz para el fondo del shell, 60 Hz solo en En reproducción (hoy son 24/~60).
7. Paleta por pista una vez (ya existe el muestreo 44×44) y cacheada. Hoy el
   muestreo se hace en QML/JS por instancia de `SynesthesiaField`;
   `coverPaletteCache` de `Store.qml` cachea la paleta de Rust, no la de 24
   buckets. Si el núcleo pasa a Rust, unificar la extracción; si es JS, compartir
   una caché por portada.
8. Semilla determinista: cambiar de canción hace morph, no corte. Hoy
   `resetEntry()` vacía los orbes al cambiar `entryKey`; el morph con semilla es
   una mejora propuesta.
9. Solo `transform`/`opacity` en animaciones de UI; nada que relayout por frame.

## Cómo se mide

Seguir el protocolo de `bench/README.md` (Release, ventana expuesta, 3 corridas,
mediana y rango, `PrivateUsage`, `QT_ASSUME_STDERR_HAS_CONSOLE=1`) y registrar el
modo M9. Antes de optimizar, medir el coste aislado del `Canvas` actual con audio
sonando.

- **App real**: `--smoke --smoke-hold=<ms>` mantiene cada paso del smoke (por
  defecto 460 ms; para estado estable usar p. ej. 3000). `QSG_RENDER_TIMING=1`
  desglosa los tiempos del render loop (sync, render, swap) y el bloqueo del hilo
  de GUI; **no** da el tiempo de kernel GPU. Para GPU < 0,5 ms usar
  RenderDoc/PIX/NSight o GPU timer queries.
- **Techo real**: repetir con vsync desactivado y documentar el método exacto
  (`QSG_RENDER_LOOP=basic` o override del driver) verificando el frame delta.
- **Aislado**: `bench/effects` es histórico de investigación según `bench/README.md`;
  su tabla de bloom (120 fps medios, p95 13,96 ms en PySide6) es referencia del
  prototipo previo, no una medición de 4.6.2 ni un gate vigente. Si se necesita un
  bench aislado actual, crear una escena en el arnés canónico y documentarla.
- **Paridad**: capturas `--smoke` de Inicio y En reproducción, tema oscuro y claro,
  `lite`/`subtle`/`reduced` y `lava`, más los tests existentes
  `tst_synesthesia.qml`/`tst_synesthesia_field.qml` (hoy corren en `desktop_ui` con
  `QT_QUICK_BACKEND=software`). Comparar contra las capturas actuales antes de
  retirar el `Canvas`; incluir 100/125/200 % DPI.

Objetivos a validar con el bench:

| Métrica | Objetivo |
|---|---|
| CPU del hilo de GUI por frame (campo) | < 0,2 ms |
| GPU por frame a 1080p | < 0,5 ms (timer query/RenderDoc; no `QSG_RENDER_TIMING`) |
| Repintados del campo en reposo | 0 (idle global <= 2 fps y CPU total < 0,5 % según estándar) |
| 144 Hz con En reproducción abierto | 143–144 fps y p95 <= 7,9 ms |
| RAM adicional | < 5 MB |

## Plan de migración (si el bench convence)

1. Preservar los tests existentes (`tst_synesthesia.qml`,
   `tst_synesthesia_field.qml`) y extraer el núcleo de `Synesthesia.js` sin
   dependencias de Qt/QML, con tests del contrato nuevo.
2. Renderer `ShaderEffect` para el campo del shell, con `Canvas` detrás de un flag;
   validar backend software/CI y DPI.
3. Corrida de paridad por capturas en los modos listados (incluir `rorschach` si se
   conserva).
4. Cambiar la superficie completa de En reproducción.
5. Retirar el camino CPU de producción (se queda para el CI software).
6. Encapsular en `desktop/qml/effects/` o, si se decide módulo QML aparte, definir
   URI/import y target CMake; hoy todo cuelga del módulo `Ciacco.Desktop` en
   `desktop/CMakeLists.txt` (no existe `lib/synesthesia/`).

## Riesgos

- **Portabilidad del shader**: D3D11/OpenGL/Metal/Vulkan y backend software del CI.
  Con `qsb` se cubre, pero el CI debe renderizar la escena al menos una vez.
- **Render target y DPI**: un `ShaderEffect` normal escala con el DPR; confirmar
  la implementación de resolución fija y medir a 100/125/200 %.
- **Una pasada vs bloom**: el shader de una pasada es un cambio de modelo frente a
  los 5 pases con blur separable de `bench/effects`; puede perder suavidad o
  aurora. La paridad por capturas debe cubrir Inicio y En reproducción.
- **Medición de GPU**: `QSG_RENDER_TIMING` mide el render loop en CPU; el objetivo
  de < 0,5 ms en GPU necesita timer queries o un capturador externo.
- **Asignaciones por frame**: si `advance` devuelve un objeto nuevo cada vez, se
  incumple el presupuesto de cero asignaciones; la API debe reutilizar la vista.
- **CI software**: `desktop_ui` corre offscreen con `QT_QUICK_BACKEND=software`; el
  CI puede validar compilación `qsb` y fallback `Canvas`, no FPS GPU reales.
- **Deriva visual**: ya pasó al portar de 4.6.2; por eso la paridad se comprueba por
  capturas antes de borrar nada.
- **Envolventes en GPU**: si se mueven al shader se pierde control fino de
  ataque/decay; la propuesta las deja en el núcleo y pasa solo floats.
- **Dos renderers**: mantenimiento doble mientras dure la migración.

## Preguntas abiertas para la evaluación

- ¿Núcleo en **JS** (cero FFI, lo más simple hoy) o en **Rust** ("puro" de verdad y
  compartido con Android/CLI, a cambio del coste de puente)? El contrato es el mismo.
- ¿Dónde vive la paleta de 24 buckets: se mueve a Rust y se unifica con
  `extract_accent_palette`, o se comparte una caché en JS?
- ¿Resolución fija 256×144 o proporcional al tamaño con un mínimo?
- ¿Se conserva `rorschach` dentro de la librería, se queda en `EffectCanvas.qml`
  o se jubila (hoy el checklist v5 lo contempla)?
- ¿La librería se publica aparte o vive dentro del monorepo?

## Referencias en el repo

- `desktop/qml/effects/SynesthesiaField.qml`, `desktop/qml/effects/Synesthesia.js`
- `desktop/qml/effects/EffectCanvas.qml` (superficie y estados)
- `desktop/tests/quick/tst_synesthesia.qml`, `desktop/tests/quick/tst_synesthesia_field.qml`
- `desktop/CMakeLists.txt` (módulo QML `Ciacco.Desktop` y `desktop_ui`)
- `bench/effects/README.md` (prototipo histórico de shaders y números de referencia)
- `bench/README.md`, `docs/verificacion-v5.md` (protocolo y modo M9)
- `docs/estandares-skills-por-capa.md`, `docs/checklist-producto-1.0.md`
- `crates/ciacco-core/src/integrations/accent.rs` (paleta de acento actual)
- `src/` de 4.6.2 (`BloomCanvas` WebGL2) como referencia visual, no de código
