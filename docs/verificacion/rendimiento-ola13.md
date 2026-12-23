# Ola 13: coste del catálogo y CPU durante la reproducción

**Resultado.** Con 4.992 pistas locales, abrir Canciones pasa de 262 a 149 ms y el pico de memoria privada de la ruta de 362 a 352 MiB. El pico de CPU de apertura baja en los tres pares. No hay una reducción general demostrada de CPU, VRAM ni memoria estable tras iniciar reproducción. Esa primera acción se hace más lenta en el catálogo grande.

## Método

- A: `999069dc`, EXE SHA-256 `BB9CCD58AB6125714E9677B1440F0FC2F8F03A64150B8513A8C23486623378A3`. B: candidato Release Fase 1, SHA-256 `CFD87663EB77FC1A2538490E4C4BED0BC9BD13CE8157BA9940E7A0E834546F14`.
- Windows, Qt 6.12.1, D3D11/NVIDIA, 12 procesadores lógicos, 1536×816 lógicos, DPR 1,25, 144,002 Hz. Dos catálogos sintéticos: 416 pistas/104 portadas; 4.992 pistas/rutas distintas con las mismas 104 portadas. No se leyó el perfil del usuario.
- Tres pares por tamaño, orden AB/BA/AB, 12 procesos válidos, sin build concurrente. Cada arranque: copia nueva de la misma base sintética, caché QML vacía, tema oscuro, efectos intensos y modo ligero desactivado. API de agente y sync desactivados, sin red ni plugin habilitado. Primer cuadro = proceso nuevo, **no** arranque frío del SO después de reiniciar.
- Ruta: Inicio en pausa → Canciones → reproducir la primera pista (tono sintético local de 150 s, volumen de aplicación 0,02; salida WASAPI habitual) → scroll de 90 pasos → Inicio → Álbumes → Canciones → pausar → repetir el scroll. En todas las rondas se avanzó de la fila 0 a la 124 en cada scroll. Se verificaron ventana activa/expuesta y reloj de reproducción. Tres intentos previos con pérdida de foco quedaron excluidos.
- CPU = tiempo del proceso / tiempo transcurrido / 12; el 9 % equivale a 1,08 núcleos. Los picos son máximos de ventanas que abarcan **al menos** 125 o 500 ms, no uso sostenido. Memoria privada y working set mediante contadores de proceso; VRAM dedicada por PID (GPU Process Memory). Tiempos de navegación con UI Automation, hasta hallar la primera fila visible en la entrada inicial; el regreso mide la invocación/confirmación del control de navegación. Las medianas A/B por columna no necesariamente difieren por la mediana de los deltas pareados.

## A/B Release: medianas

| Métrica | 416 A | 416 B | 4.992 A | 4.992 B |
|---|---:|---:|---:|---:|
| Primer cuadro (ms) | 820 | 858 | 1.183 | 1.052 |
| Abrir Canciones, primera fila visible (ms) | 134,69 | 138,11 | 262,04 | 148,79 |
| Regreso a Canciones (ms) | 114,21 | 100,53 | 244,25 | 155,90 |
| Primera invocación de reproducción (ms; no latencia audible) | 94,67 | 98,42 | 187,54 | 231,92 |
| Máx. privado en la ruta (MiB) | 256,93 | 253,34 | 361,56 | 351,77 |
| Máx. working set en la ruta (MiB) | 254,56 | 252,08 | 358,11 | 345,05 |
| Privado: primera apertura de Canciones en pausa (MiB) | 217,76 | 212,64 | 284,31 | 268,49 |
| Privado: Canciones reproduciendo (MiB) | 219,95 | 217,89 | 309,27 | 311,97 |
| Working set: Canciones reproduciendo (MiB) | 217,65 | 216,20 | 304,22 | 306,44 |
| VRAM dedicada: Canciones reproduciendo (MiB) | 55,47 | 55,34 | 55,58 | 55,82 |
| Privado / WS: scroll reproduciendo (MiB) | 226,44 / 222,92 | 226,29 / 223,00 | 311,89 / 305,93 | 313,31 / 307,62 |
| VRAM dedicada: scroll reproduciendo (MiB) | 55,45 | 55,48 | 55,73 | 55,88 |
| CPU en Canciones reproduciendo (%) | 1,83 | 1,62 | 1,81 | 1,70 |
| CPU en Inicio / Álbumes reproduciendo (%) | 1,69 / 1,87 | 1,58 / 2,13 | 1,74 / 2,08 | 2,18 / 2,29 |
| CPU en scroll reproduciendo (%) | 3,92 | 4,20 | 4,07 | 3,82 |
| CPU en scroll en pausa (%) | 3,74 | 3,17 | 3,43 | 4,07 |
| CPU p95 en scroll reproduciendo, ventanas ≥500 ms (%) | 5,25 | 5,23 | 5,22 | 5,42 |
| CPU máx. apertura Canciones, ≥125 ms (%) | 8,90 | 6,93 | 9,01 | 6,08 |
| CPU máx. apertura Canciones, ≥500 ms (%) | 3,99 | 4,33 | 5,44 | 3,78 |
| CPU máx. regreso a Inicio reproduciendo, ≥125 ms (%) | 8,35 | 6,08 | 7,04 | 11,14 |
| Hilos, máximo de la ruta | 55 | 56 | 56 | 55 |

En 4.992 pistas, los tres deltas pareados al abrir Canciones fueron −109,02, −113,25 y −135,56 ms; memoria privada en primera apertura: −23,48, −14,90 y −15,48 MiB. En cambio, invocar reproducción tardó **+49,66 ms** de mediana pareada en el catálogo grande. El inicio efectivo del audio no se midió con captura PCM: no confundir ese coste del control con latencia del endpoint. El primer cuadro de 416 fue ruidoso (−55, +7, +142 ms); no se declara mejora de arranque.

**Cadencia:** un par adicional con 4.992 pistas y trazado Qt separado durante el mismo scroll reproduciendo, A/B: 143,79 / 143,99 FPS, p50 7 / 7 ms, p95 8 / 9 ms, máximo 15 / 15 ms. Son intervalos del render loop de Qt, no tiempos de presentación física ni garantía universal de 144 Hz. Las trazas no se mezclaron con las doce rondas de CPU.

## Qué dispara el pico

En la apertura de Canciones de la base grande, las ventanas máximas de las tres rondas consumieron **156/156, 172/188 y 156/172 ms de CPU en GUI/proceso** (tiempo de CPU, no duración de pared). En el candidato fueron 109/125, 62/78 y 62/109. Eso sitúa la mayor parte del pico reproducido en el hilo GUI al abrir el catálogo, no en el decodificador. El disco, la red y el estado del perfil real pueden producir otros picos: estos experimentos no identifican el pico original observado por el usuario. No hubo pilas ETW; el resto de cada ventana corta no se asigna a una función por conjetura.

En scroll activo de 4.992 pistas el hilo nominal `QSGRenderThread` acumula 1.281 → 938 ms y la GUI 500 → 594 ms (medianas por fase). Un control diagnóstico separado en la base de 416, alternando efectos intensos/apagados **solo en el perfil sintético**, midió Inicio activo 1,54 → 1,06 % y Canciones activa 1,38 → 1,11 %. El pico de navegación continuó con los efectos apagados. Los temporizadores de Sinestesia, glass y transporte son trabajo activo observable, pero activación no demuestra que un binding concreto cause el pico. No se modificó el renderizador ni la calidad.

Control de solo lectura en Now Playing, A/416: ventana activa, 9,15 s de muestreo, 2,32 % CPU medio, pico de 3,86 % en ventanas de ~400 ms. Tiempo acumulado de hilos: GUI 234 ms, QSG 938 ms y otros 1.391 ms; 1.281 ms de este último grupo corresponden a hilos cuya dirección de inicio está en el driver NVIDIA, no a una pila de llamadas analizada. Un único escenario de prueba, no un perfil de todos los visualizadores o del perfil del usuario. Tampoco hay evidencia de que se regenere todo el catálogo en cada tick del reproductor.

## Heap: qué se retiene y cuándo

En un par trazado de la aplicación real con 4.992 pistas, el último GC de apertura de Canciones dejó **28,806 → 20,603 MiB** de objetos regulares V4; al iniciar reproducción, **32,203 → 32,860 MiB**. Objetos grandes correspondientes: 0,500 → 0,125 MiB en apertura y 0,563 → 0,313 MiB al iniciar reproducción. El modelo evita el coste especulativo al abrir; una ruta de reproducción que necesita el conjunto ordenado todavía lo materializa. Son cifras de todo el motor QML tras un GC observado, no un censo por archivo.

Microbanco independiente, sin render, tres procesos por tamaño: Rust real sobre la misma estructura sintética → JSON → `QByteArray` → `QJsonDocument` → `QVariantMap`. Se conservan las representaciones que retiene el puente y se reproducen en un `QQmlEngine` las etapas espejo del catálogo, índice JS por ID y lista ordenada materializada. Se fuerza GC entre etapas. El tamaño JSON de esos fixtures del microbanco fue de 404.754 / 4.432.904 bytes. La memoria privada de la siguiente tabla incluye capacidad de allocators; **no se suman estas etapas** para predecir memoria total de la app.

| Etapa incremental aislada | 416 pistas | 4.992 pistas |
|---|---:|---:|
| Crear respuesta Rust desde core arrancado: privado (MiB) | +1,39 | +10,20 |
| Retener copia QByteArray adicional: privado (MiB) | +0,39 | +4,24 |
| Parsear QJsonDocument después de liberar respuesta Rust: privado (MiB) | +2,21 | +23,02 |
| Construir QVariantMap con árbol QJson aún vivo: privado (MiB) | +2,75 | +30,15 |
| Core arrancado → JSON/variante retenidos sin árbol QJson: privado (MiB) | +5,41 | +38,78 |
| Espejo → índice JS por ID → lista ordenada: V4 regular vivo tras GC (MiB) | 2,04 → 2,73 → 3,43 | 17,11 → 26,32 → 34,19 |

**Siguiente paso.** Medir una acción de reproducción que reciba el orden desde el modelo nativo sin construir el conjunto entero de objetos en JS. Verificar la semántica completa de la cola y el primer clic con 4.992 pistas; después medir una carga incremental/por ID en el límite FFI. Catalogar aparte el pico de regreso a Inicio con trazas por pila antes de modificar bindings o efectos. Este banco no cubre un catálogo híbrido de proveedores activos ni el perfil personal, ni justifica cambiar efectos o declarar una reducción general del pico de ~9 %.

## Fase 1 y deuda restante

`TrackCatalog` comparte por valor implícito el `QVariantList` del puente y mantiene un índice de ID a fila, duración y selecciones top-N/favoritos nativas. El `TrackListingModel` de Canciones conserva una proyección de índices y su generación de filas compartidas; los delegados piden una sola fila. Al ordenar sin cambiar el número de filas se notifica el dato de cada posición, sin perder el viewport ni mantener el menú abierto sobre otra identidad. El catálogo híbrido y las carpetas mantienen la ruta JS anterior, sin volver a convertir todos sus objetos a QVariant. No cambia el contrato FFI ni Rust. `Store.qml` pasa de 6.499 a 6.478 líneas; conserva aún el espejo general `tracks` para consumidores existentes. El Release real informó snapshots de 397.656 / 4.371.440 bytes, diferentes de los del microbanco.

En Fase 2, probar un transporte de IDs ordenados desde el modelo (preservar `playLocalRow`, modo estación, cola manual, filtros, shuffle, y límite de contexto), seguido de una proyección incremental nativa de álbumes/artistas y de un contrato FFI que evite retener JSON más QVariant más V4 para catálogos completos. Medir cada corte por separado, también con fuentes activas y homónimos. La conversión de `scene.frame` a QVariantMap por cuadro en el bokeh del shell es una hipótesis separada para un microbanco de paridad de uniforms; no se atribuyó causalmente ni se tocó Sinestesia, Now Playing o LyricDepth.

## Validación de corrección

Build Release de escritorio y pruebas nativas: salida 0. TrackBrowser 14/0/0; pruebas nuevas de catálogo, recambio de generación, identidad, orden y destrucción. `python -I scripts/test-quick.py`: 96/0/0 (1,163 s). El CTest inicial tuvo 983/4/9 en Qt Quick (484,14 s totales); tres pruebas de geometría/carga asíncrona se sincronizaron sin reducir sus assertions y la cuarta pasó aislada. La segunda suite tuvo 986/1/9 (467,51 s); el único fallo, StageMotion al cerrar Now Playing, pasó tres veces aislado sin modificar esa escena ni su test. El CTest final pasó 3/3 en 477,15 s: startup 27,05 s (10/0/0), Qt Quick 432,55 s (987/0/9) y smoke 17,53 s. `git diff --check` limpio. Rust y sus interfaces intactos; no se ejecutaron sus gates. Las correcciones de tests no cambiaron el binario medido.
