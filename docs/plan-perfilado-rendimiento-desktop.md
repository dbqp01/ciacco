# Plan de perfilado de Ciacco v5 en Windows

**Primera tarea.** Atribuir los 169–184 MiB privados que siguen comprometidos al volver a Inicio y pausar, y el máximo muestreado de 503 MiB con Cola abierta. Medir Ajustes y Cola por separado antes de cambiar sus `Loader` o el render. Preservar el aspecto, las transiciones y la reproducción actual.

## Punto de partida

El Release de referencia se midió en `69dd6c1a` con instrumentación local de QA, Windows 11, Qt 6.12.1, D3D11, 1536 × 816 lógicos a 125%, 416 FLAC y 104 portadas. Las cifras son memoria privada comprometida. El conjunto residente llegó a una mediana de 336 MiB en el paso de Cola y de 342 MiB al regresar a Inicio. Registrar ambos contadores y la VRAM dedicada y compartida como series independientes. [Informe y datos originales](../target/diagnostico-ram-ciacco.md) · [Protocolo reproducible](../bench/README.md#medir-la-memoria-del-escritorio-real-en-windows)

| Observación | Qué prueba hacer primero |
|---|---|
| Inicio con biblioteca, 248 MiB. Inicio vacío, 170 MiB. | Comparar antes de QML, primer cuadro e Inicio estable, con y sin catálogo. |
| Ajustes añadió 86–89 MiB después de Búsqueda. En vacío también añadió 92 MiB. | Abrir Ajustes directamente desde Inicio con el transporte pausado. Mantener fija la primera pestaña. |
| El paso de Cola promedió 487 MiB de mediana y llegó a 503 MiB. El recorrido vuelve a Ajustes → Biblioteca al abrirla. | Abrir Cola desde Inicio y luego desde Ajustes, con la misma cola cargada. Medir el cambio de pestaña sin abrir Cola como control. |
| Inicio final en pausa, 423 MiB. La variante sin portadas terminó en 381 MiB. Sinestesia apagada terminó en 423 MiB. | Medir lo que queda al cerrar cada vista. Usar portadas y Sinestesia apagada como controles puntuales del banco. |

**Hito propuesto.** Llegar a 300 MiB privados o menos al volver a Inicio y pausar, y a un máximo muestreado de 400 MiB o menos en el mismo recorrido completo. Priorizar el primer candidato que recupere al menos 50 MiB privados en el pico o en Inicio final de forma repetible. El dato de 400–500 MiB describe un escenario del recorrido, por lo que también hay que medir cuánto dura el pico y con qué frecuencia reaparece.

## 1. Aislar la memoria retenida

1. Leer `AGENTS.md`, comprobar `git status` y conservar el arnés local `bench/windows-memory.ps1` y las sondas de QA que lo acompañan. Construir Release según [M2](verificacion-v5.md#m2--escritorio-release-gate-local-de-qt). Registrar commit, cambios locales, SHA del binario y perfil. Usar un perfil sintético con una pista larga, cola preparada y efectos activos. Mantener el mismo tamaño, DPR, backend, salida de audio y biblioteca entre control y candidato.
2. Reproducir primero el tour `full` y correr `empty` como control. El arnés reinicia el proceso entre corridas y produce `startup.log`, `samples.json` y `phases.csv`. Si los resultados difieren materialmente de la referencia, fijar una nueva línea base emparejada antes de comparar candidatos.

   ```powershell
   .\bench\windows-memory.ps1 -Executable .\target\qt-release\ciacco_desktop.exe -Variant full,empty
   ```

3. El tour actual es acumulativo. Extender su ruta de QA con una secuencia dirigida o reproducirla en una instancia de prueba con marcas de tiempo. Correr cada caso en su propio proceso. Las primeras rutas son `Inicio → Ajustes → Inicio`, `Inicio → Cola → Inicio`, `Inicio → Ajustes Biblioteca → Audio → Biblioteca` y `Ajustes → Cola → Ajustes`. Después aplicar el mismo guion a Ecualizador, Reproduciendo y Studio si queda un delta importante. Medir con el transporte pausado en ambos extremos y repetir el caso ganador reproduciendo. Usar la misma pista y el mismo tamaño de cola en cada pareja.
4. Marcar el instante de la acción, `Loader.Ready` o primer cuadro con contenido, final de la animación de cierre y estado estable. Guardar muestras externas de `PrivateUsage` y residente a 100–200 ms en ventanas cortas de apertura/cierre para ver el pico. Medir retención tras 10 y 60 s de la salida. Repetir al menos diez ciclos de abrir y cerrar dentro del mismo proceso y comparar el primero, quinto y décimo. Una meseta tras el primer uso apunta a caché o a capacidad reservada. Un aumento sostenido obliga a seguir recursos vivos y comprobar que el mismo patrón se repite en procesos nuevos.
5. Tomar instantáneas de VMMap en Inicio, vista estable y regreso estable, con el mismo PID. Si crece `Heap` o `Private Data`, corroborar con una traza corta WPR de `Heap usage` o `VAlloc usage` según la clase observada. En WPA filtrar por PID, intervalo y pila de asignación, y comparar asignaciones pendientes entre los puntos. Guardar símbolos suficientes para reconocer módulos y pilas. Si coincide con un aumento de GPU dedicada o compartida, capturar por PID y adaptador y correlacionar las superficies o etapas con la apertura. Las categorías de VMMap orientan el siguiente experimento, mientras que la atribución requiere la traza o una variante que aísle el recurso. Usar las pasadas instrumentadas para atribución y las pasadas limpias para comparar cifras. [VMMap](https://learn.microsoft.com/en-us/sysinternals/downloads/vmmap) · [Perfiles de recursos de WPR](https://learn.microsoft.com/en-us/windows-hardware/test/wpt/recording-for-resource-based-analysis)

## 1.1 Atribución medida (2026-12-18)

Release local `target/qt-release`, Qt 6.12.1, D3D11, fixture de 416 FLAC y 104
portadas reutilizado (`-FixtureRoot`), transporte pausado en ambos extremos, una
ruta por proceso, muestreo cada 150 ms. Cifras de memoria privada comprometida en
MiB; `residente` y `VRAM` dedicada son la mediana de la fase. Todas las rutas se
validaron con muestras en `route-retained-10` y `route-retained-60`.

| Escenario | Antes | Pico | +10 s | +60 s | Residente (antes → +60 s) | VRAM dedicada (antes → +60 s) | Recurso |
|---|---:|---:|---:|---:|---:|---:|---|
| Inicio en proceso nuevo | 278.2 | — | — | — | 257.1 | 83.3 | Suelo de referencia |
| Inicio → Ajustes → Inicio | 278.6 | 291.4 | 283.9 | 279.4 | 255.8 → 244.1 | 82.3 → 88.0 | Nulo a 60 s (+0,8) |
| Inicio → Cola → Inicio | 279.6 | 294.4 | 290.0 | 285.1 | 250.2 → 258.5 | 82.6 → 83.5 | +5,5 |
| Ajustes → Cola → Ajustes | 276.9 | 303.2 | 269.5 | 264.9 | 256.0 → 258.5 | 82.6 → 67.0 | Nulo (−12) |
| Inicio → Ecualizador → Inicio | 277.3 | 274.9 | 272.3 | 268.0 | 257.5 → 241.0 | 82.9 → 83.0 | Nulo (−9,3) |
| Inicio → Estudio → Inicio | 278.5 | 275.3 | 271.6 | 270.1 | 256.1 → 247.7 | 83.0 → 82.3 | Nulo (−8,4) |
| Inicio → Géneros → Inicio | 277.0 | 291.8 (307.6 al cerrar) | 303.9 | 299.0 | 259.6 → 278.0 | 82.4 → 85.3 | **+22,0** |
| Inicio → Reproduciendo → Inicio | 281.1 | 330.7 | 306.7 | 303.6 | 248.3 → 263.4 | 82.2 → 93.2 | **+22,5** |
| Inicio → Ajustes → Biblioteca → Audio → Biblioteca | 278.6 | 392.2 (Audio) | 332.6 | 314.6 | 256.9 → 244.2 | 83.2 → 118.3 | **+36,0** |
| Inicio → Biblioteca (Álbumes → Canciones → Artistas → Géneros) → Inicio | 278.7 | 363.4 (al cerrar) | 359.1 | 352.6 | 256.9 → 316.1 | 82.3 → 89.8 | **+73,9** |

Diez ciclos dentro del mismo proceso, mismo arranque y misma ruta:

| Ciclos | 1 | 2 | 3 | 4 | 5 | 10 | Retención +60 s |
|---|---:|---:|---:|---:|---:|---:|---:|
| Álbumes abrir/cerrar (privada) | 310.2 | 321.2 | 322.9 | 326.5 | 332.2 | 330.3 | 308.3 |
| Reproduciendo abrir/cerrar (privada) | 342.5 | 342.9 | 343.6 | 345.7 | 344.6 | 345.5 | 303.5 |
| Reproduciendo abrir/cerrar (residente) | 293.1 | 292.5 | 293.3 | 279.8 | 275.4 | 275.8 | 242.4 |

Datos crudos, un directorio por tanda: línea base
`target/bench-memory-a63bba2edc9143059c34704626186b26`, matriz de rutas
`...-c5aa3395a4484e3ea01589789148988a`, biblioteca y géneros
`...-422072c2bad54b0b96d729e2b9247958`, diez ciclos
`...-f4064820f7ac4a7e931caac3bd54af99`, sondas `...-d626987efdd243c18ea0da8866bbf1ce`
(`gc`), `...-5754321a954e47388266af25808bb911` (pestillos),
`...-8a95bcea4ccf496aab679e19713ea4bd` (caché de imágenes),
`...-098a7aff423d4b18972a1ba7387e821a` (heap) y
`...-8b8e75bbfeef465d8c4ef2fc8d7a9b19` (`no-art` y `empty`).

**Lectura.** Ninguna ruta crece de forma sostenida: Álbumes hace meseta en el
quinto ciclo y Reproduciendo es plana desde el primero, así que no hay fuga por
ciclo; lo que queda es caché y capacidad comprometida. La retención aislada se
suma y explica el Inicio del tour: 278 de suelo + 74 (Biblioteca) + 36 (pestañas
de Ajustes) + 22 (Géneros) + 22,5 (Reproduciendo) + 5,5 (Cola) ≈ 438 frente a los
424 medidos en el tour completo, con solapamiento entre vistas. Es una atribución,
no una recuperación: §1.2 muestra cuánto de eso se recupera de verdad (18 MiB).

El pico de 490–503 con Cola abierta **no es de la Cola**: en un proceso nuevo la
Cola sola llega a 294 desde Inicio. Tampoco lo explica el catálogo: el tour
completo hasta el paso de Cola acumula 241 MiB sobre Inicio con 416 pistas y 246
con la biblioteca vacía. Es coste fijo de construir las vistas y sus superficies;
por eso el máximo de 400 MiB no se consigue optimizando el panel de Cola ni el
tamaño de la biblioteca.

La mayor parte de la retención de Biblioteca aparece al **abrir Ajustes →
Biblioteca**, no en las pestañas de la propia biblioteca: la pestaña cuesta +73
desde Inicio y Audio añade después +40,6 sobre ella. Al volver a Biblioteca tras
Audio no baja (392,2 → 392,2), lo que descarta que el coste sea del panel de Audio
y lo sitúa en el contenido de biblioteca conservado por Ajustes.

Orden real del tour completo en un proceso, en MiB privados (de `samples.json`, no
del CSV, que sale alfabético): Inicio 249,0 → Canciones 255,3 → reproducir 247,6
→ Álbumes 281,2 → Carpetas 286,2 → Artistas 304,8 → Géneros 316,3 → Buscar 331,3
→ **Ajustes Biblioteca 422,6 (+91,3)** → **Audio 473,7 (+51,1)** → Apariencia
433,2 → Sync 438,1 → Acerca 452,4 → **Cola 490,9 (+38,5)** → Ecualizador 472,8 →
Reproduciendo 455,3 → Studio 465,2 → Letras IA 453,0 → Inicio reproduciendo
427,9 → Inicio en pausa 425,8 → fin 421,7. Esos tres saltos suman 181 MiB; el
resto de pasos oscila alrededor de esa base y al volver a Inicio quedan 426.

El «Ajustes añadió 86–89 MiB» del punto de partida era una cifra acumulada del
tour: abrir Ajustes desde Inicio cuesta +12,8 y se recupera entero a los 60 s. Lo
que retiene Ajustes es su pestaña de biblioteca, no el panel ni las pestañas de
preferencias.

La VRAM dedicada sube con las vistas pesadas (82 en Inicio → 153 en Reproduciendo
→ 170 en Acerca y Sync) y no vuelve a 82 al cerrar: sobreviven superficies de
GPU. En vacío el suelo es 53,4 en Inicio; con catálogo sube a 71,6 y con portadas
a 76,9: 18 MiB de texturas por el catálogo y 5 por las portadas. El contador de
GPU no respondió en algunas muestras (fila en cero); esas filas se excluyeron de
las medianas.

## 1.2 Sondas de atribución ejecutadas

Cada sonda es un interruptor de QA que solo existe con `--smoke`; el binario es el
mismo y el fixture no cambia. Se compara la retención a 10 y 60 s de la misma
ruta.

| Sonda | Qué apaga | Biblioteca +10 / +60 | Reproduciendo +10 / +60 | Ajustes (pestañas) +60 |
|---|---|---:|---:|---:|
| Control | — | 359.1 / 352.6 | 306.7 / 303.6 | 314.6 |
| `--smoke-gc` | Basura JS: dos `gc()` al salir | 351.9 / 343.9 | 301.1 / 299.1 | — |
| `--qa-drop-latches` | Los cuatro `Loader` retenidos (Ajustes, Géneros, Reproduciendo, Cola), descargados 3 s después de salir | 348.6 / 337.9 | 314.0 / 300.9 | 313.8 |
| `--qa-no-image-cache` | `Image.cache` de las portadas (`CoverArt`) | 352.5 / 346.4 | 303.9 / 300.9 | — |

La cuarta sonda, `-HeapTrim`, pide a Windows `HeapCompact` y limpieza del conjunto
residente. La privada a +60 s queda en 346,7 frente a 352,6 del control (−5,9,
dentro del ruido), pero el residente cae de 316 a 49,7 MiB y se queda ahí: solo
mueve páginas al archivo de paginación. No es una optimización y se descarta como
candidato; sirve como prueba de que la brecha entre privada y residente es
paginación, no objetos vivos.

**Resultado que cambia el plan.** Descargar los `Loader` retenidos —la hipótesis
que la tabla de §2 ponía primera— recupera 14,7 MiB en Biblioteca, 2,7 en
Reproduciendo y 0,8 en Ajustes: 18 MiB en total frente a los 80 que sugerían las
rutas aisladas. La GPU dedicada tampoco baja al descargarlos. La basura JS y la
caché de imágenes aportan otros 3–9 MiB cada una. Ninguna sonda se acerca al
criterio de 50 MiB, así que **la retención no la posee ninguna vista viva**: es
caché compartida del proceso y memoria libre que sigue comprometida en el heap.

Eso también explica la forma de los diez ciclos: al cerrar, la vista se destruye y
el asignador conserva las páginas; residente baja (293 → 275 en Reproduciendo)
mientras la privada se queda. Medir solo privada convierte esa reserva en una
fuga aparente. Para decidir un candidato hay que exigir las dos series.

## 1.3 De dónde salen los 63 MiB del catálogo

El tour `no-art` (416 pistas, sin portadas) arranca en 234,6 MiB y el `empty` en
171,3: el catálogo cuesta 63 MiB. El snapshot JSON que el núcleo entrega mide
**401 KB**, así que no es el payload. El rastro de etapas de `main.cpp`
(`CIACCO_QA_STARTUP_TIMING=1`) lo reparte así, en MiB privados:

| Etapa | `empty` | `no-art` | Diferencia |
|---|---:|---:|---:|
| `core_ready` (núcleo Rust listo) | 9,1 | 12,9 | +3,8 |
| `qml_begin` (motor QML) | 17,0 | 21,0 | +4,0 |
| `qml_return` (objetos QML creados) | 62,1 | 91,5 | **+29,4** |
| `shell_attached` / `first_frame` | 164,5 | 221,9 | **+57,4** |

Con portadas, el arranque sube otros 14 MiB (249,0 frente a 234,8) y la VRAM
dedicada pasa de 53,4 (vacío) a 71,6 (`no-art`) y 76,9 (con portadas).

El coste se reparte: +3,8 con el núcleo listo, +4,0 al iniciar el motor, **+29,4
al terminar de crear los objetos QML** y +28,0 al construir la ventana y la
portada de Inicio (130,4 − 102,4 entre `qml_return` y `shell_attached`).

La mitad aparece al crear objetos: `Store.qml` expone `tracks`, `albums`,
`artists` y `genres` como listas de mapas y cada consumidor las recorre en sus
bindings. Con 401 KB de JSON, 29 MiB de objetos implican varias copias y
conversiones por pista, no una. Es el experimento que el plan ya contemplaba:
roles por demanda con una fuente de datos, medido con este mismo corte por
etapas.

## 1.4 Estado y siguientes experimentos

Establecido con medidas repetibles:

- **El tour crece a saltos de vista, no al reproducir.** Leído en orden de
  muestras (el CSV sale alfabético; hay que usar `samples.json`), el recorrido va
  de 249,0 en Inicio a 281 tras Álbumes, 305 en Artistas, 331 en Buscar,
  **422,6 en Ajustes → Biblioteca (+91,3)**, 473,7 en Audio (+51,1) y 490,9 en
  Cola (+38,5); al volver a Inicio baja a 427,9. Reproducir no añade nada: el
  tour con `--no-audio` llega a los mismos 431,8. El mayor salto individual es la
  pestaña de biblioteca de Ajustes, no la reproducción.
- Ninguna ruta pierde memoria de forma sostenida; hay meseta.
- Descargar las vistas retenidas recupera 18 MiB, no 80.
- La basura JS son 3–9 MiB y la caché de imágenes 3–6 MiB.
- El decomiso de heap mueve residente, no privada: la brecha es paginación.
- El catálogo cuesta 63 MiB con un snapshot de 401 KB, y la mitad aparece al
  crear objetos QML.
- La Cola no es el pico: sola cuesta +15 MiB. El pico del tour es acumulado y
  **no depende del catálogo**: el paso Ajustes → Biblioteca + Cola llega a 489,8
  con 416 pistas (241 sobre Inicio) y a 417,4 con la biblioteca vacía (246 sobre
  su propio Inicio). Es coste fijo de la pila de vistas y efectos, y es el
  siguiente caso a cortar por etapas.

Pendiente y fuera del alcance de esta sesión: la atribución por pila exige WPR
(`wpr` existe pero la sesión no es administrador) y VMMap es una aplicación de
escritorio. Con una consola elevada, la captura es `wpr -start Heap -start
VAlloc -filemode` alrededor de la ruta y filtro por PID en WPA. Sin esas trazas,
todo lo anterior es atribución por experimento, que es suficiente para elegir el
próximo cambio pero no para cerrar la fila «pila o recurso» del entregable de §4.

Orden propuesto: (1) cortar por etapas el salto Ajustes → Biblioteca (+88), que
es el mayor del tour y el que se repite en todas las corridas: medir con las
tarjetas y sin `GlassSurface`/`SoftShadow` en QA, y con la pestaña ya construida
en una segunda visita; (2) el salto de Audio (+54) y el de Cola (+41) sobre esa
base; (3) solo después, roles por demanda para el catálogo, comparando
`qml_return` y `shell_attached` como arriba.

## 2. Dónde intervenir según lo que mida el agente

| Si el delta coincide con… | Buscar aquí | Experimento reversible |
|---|---|---|
| Primera apertura o cambio de pestaña de Ajustes | [`settingsSlot`](../desktop/qml/Main.qml#L697), [`LazyPanel`](../desktop/qml/views/SettingsView.qml#L983), [`Card`](../desktop/qml/views/SettingsView.qml#L2674), [`GlassSurface`](../desktop/qml/components/GlassSurface.qml#L34) y [`SoftShadow`](../desktop/qml/components/SoftShadow.qml#L29). Las tarjetas pueden tener captura, máscara, blur y sombra propios. | En QA, aislar captura, máscara y sombra de una en una, con la misma geometría y marcando cada cambio como diagnóstico. Medir la construcción de la pestaña y el primer cuadro por separado. |
| Memoria que queda con la vista oculta | Los `Loader` visitados de [Ajustes y Géneros](../desktop/qml/Main.qml#L685), [Cola](../desktop/qml/Main.qml#L817), [Ecualizador](../desktop/qml/Main.qml#L928), [Reproduciendo y Studio](../desktop/qml/Main.qml#L1015). | Comparar el control con liberar solo las superficies transitorias después del último cuadro de salida. Si el delta persiste, probar descargar únicamente el subárbol pesado en QA. Medir RAM, primera reapertura y reapertura caliente. Verificar foco, scroll, borradores y edición. |
| Pico concreto al abrir Cola | [Paso actual del tour](../desktop/qml/Main.qml#L330), [`QueuePanel.qml`](../desktop/qml/QueuePanel.qml), [`refreshQueue`](../desktop/src/core_bridge.cpp#L270). | Cruzar el origen (Inicio o Ajustes) con dos tamaños de cola (una pista y 416). Medir la apertura del panel con cola ya poblada. Comparar con el cambio de pestaña solo. Si escala con filas, perfilar datos y delegados. Si escala con DPR o tamaño de ventana, perfilar superficies. |
| Memoria del arranque o crecimiento al aumentar la biblioteca | [Snapshot de SQLite](../crates/ciacco-core/src/db/mod.rs#L1763) → [FFI JSON](../crates/desktop-ffi/src/lib.rs#L575) → [`refreshLibrary`](../desktop/src/core_bridge.cpp#L290) → [colecciones de Store](../desktop/qml/Store.qml#L137). Para arte, [`CoverArt`](../desktop/qml/components/CoverArt.qml#L107) y [cachés de Store](../desktop/qml/Store.qml#L265). | Probar 0, 416 y después unas 5.000 pistas, con colas y portadas controladas. Contar filas, bytes del snapshot, duración del parseo, tamaños de decodificación y entradas de caché. Si escala con filas, prototipar roles por demanda con una fuente de datos. Si escala con imágenes, medir qué tamaños y variantes por DPR quedan vivos antes de cambiar presupuestos. |

La fila de «memoria que queda con la vista oculta» ya está medida y descartada
como objetivo: descargar esos cuatro `Loader` recupera 18 MiB, no los 80 que
insinuaban las rutas aisladas (§1.2). Queda como candidato de *pico*, no de
retención, y solo si el pico del tour se reduce al no construirlos.

Usar el primer experimento material para elegir el cambio. Las variantes que desactivan una capa sirven para atribuir el coste. La variante candidata se mide con esa capa representada con los mismos píxeles y comportamiento. En los pilotos previos, descargar Reproduciendo ahorró unos 2,6 MiB en otra base y el atlas de versos probó un blur distinto sin ahorro material. Anticipar la incubación de Ajustes llegó a empeorar el tiempo al primer contenido. [Experimentos anteriores](arranque-umbral-windows.md#fase-estructural-dónde-sirve-cambiar-el-modelo-o-el-renderizador) · [Atlas](arranque-umbral-windows.md#atlas-descartable-no-pasa-la-barrera-visual-o-de-memoria) · [Incubación de Ajustes](arranque-umbral-windows.md#primer-contenido-de-ajustes-atribución-sin-recortar-el-diseño)

## 3. CPU, GPU, cuadros y audio

En los tramos cortos del escritorio privado se observó 0,65–0,85 % del total del equipo en reproducción habitual y 1,7 % en la vista Reproduciendo. Estas cifras orientan qué escenarios conviene repetir en pantalla física. [CSV del recorrido de referencia](../target/bench-memory-2f2ab91afaf84840a23457bd7dc5f339)

- **Línea base en el monitor.** Usar una instancia visible con perfil sintético en el escritorio activo y verificar que quedó expuesta a 144 Hz. Grabar 30 s estables de Inicio en pausa, Inicio reproduciendo, Reproduciendo con Bokeh y Lava, y la ventana minimizada. Medir aparte scroll de Canciones/Álbumes, apertura y reapertura de Ajustes/Cola y cambio de pista. Mantener las mismas acciones y condiciones de energía. Reportar CPU del proceso en porcentaje total y por hilo, actividad GPU, VRAM dedicada/compartida y, si hay un contador disponible, potencia en el mismo modo de energía.
- **Presentación y pila.** Usar PresentMon por PID, sin overlay, para obtener cuadros mostrados/descartados y los intervalos entre cambios visibles. Calcular p95/p99 por fase usando la métrica de pantalla de la versión capturada y contabilizar descartes. El objetivo del repo de 143–144 fps y p95 ≤7,9 ms se aplica al tramo animado estable. En estados quietos, medir repintados por segundo y actividad en reposo. Usar WPR/WPA para elegir entre hilo GUI, render, driver o audio según sus pilas. El contador de cuadros de Qt del banco privado sigue sirviendo para diagnóstico. [Opciones y columnas de PresentMon](https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md) · [Presupuestos de Ciacco](estandares-skills-por-capa.md#4-hiperdinamismo-con-presupuesto)

  ```powershell
  # $ciaccoQaPid es el PID de la instancia visible del perfil sintético.
  PresentMon.exe --process_id $ciaccoQaPid --timed 30 --terminate_after_timed `
    --output_file target\ciacco-presentmon-qa.csv
  ```

- **Dónde mirar la CPU.** En GUI, revisar [`pollFast`](../desktop/src/core_bridge.cpp#L310) y la conversión de mapas y JSON si aparecen en la traza. Durante la pausa ya existe una reconciliación de `player/progress` más lenta. Medir el coste restante antes de cambiar el reloj que usa Letras. En render, comprobar de qué superficie vienen los cuadros con [`EffectCanvas`](../desktop/qml/effects/EffectCanvas.qml), [`SynesthesiaField`](../desktop/qml/effects/SynesthesiaField.qml) y las capturas de vidrio. Un A/B de relojes o efectos con la misma traza sirve para localizar trabajo redundante. Para el cambio final conservar el movimiento y medir la fluidez con la misma secuencia.
- **Audio bajo carga.** Mantener el PCM y su anillo. Reusar [`runtime-baseline.ps1`](../scripts/windows/runtime-baseline.ps1) para avance, pausa, reanudación y EOF. Añadir una corrida con dos FLAC y reproducción durante scroll, reaperturas consecutivas y seek. Registrar transiciones gapless, tiempo de callback y underruns fuera de arranque, pausa, seek y EOF. Si falta el contador, usar un diagnóstico QA que acumule frames solicitados y no servidos en el [callback](../crates/ciacco-core/src/audio/mod.rs#L1500), con contadores preasignados y lectura fuera del hilo de audio. Complementar con captura WASAPI de loopback de un tono conocido o escucha controlada de una fixture a nivel fijo. El reloj de transporte por sí solo no mide cortes audibles.
- **Jobs de Letras e IA.** Para wav2vec2 y Whisper, medir memoria y VRAM del árbol de procesos durante arranque, inferencia, final y cancelación. Repetir tres trabajos sobre la misma entrada y medir memoria a 3 y 60 s del final. Revisar [creación de sesión ONNX](../crates/ciacco-core/src/integrations/local_align/wav2vec2.rs#L70) y [detección de idioma y transcripción](../crates/ciacco-core/src/integrations/local_align.rs#L1889). Comparar reutilización dentro del mismo trabajo y liberación al finalizar. Registrar también tiempo y calidad de la letra resultante.

## 4. Entrega y verificación de cada cambio

1. Entregar primero una tabla de atribución con `escenario | antes | pico | +10 s | +60 s | ciclo 1/5/10 | residente y VRAM | pila o recurso`. Adjuntar la traza y el A/B que respaldan cada fila. Si queda memoria sin atribuir, indicar cuánta queda y qué contador o pila permite seguirla.
2. Comparar el control y el candidato con tres corridas Release alternadas, mismo fixture y mismas opciones. Informar mediana, rango, máximo muestreado y tiempo hasta recuperar memoria, además del coste de reabrir la vista y del p95 de scroll y transición por separado. Conservar muestras y capturas en `target/`, con el perfil de QA.
3. Comparar capturas nativas con la misma pista, portada, geometría, tema, DPR y punto de la transición. Para efectos animados usar una señal y reloj de prueba repetibles. Validar texto, blur, recortes, hitboxes, foco y reapertura. Ejecutar M2 y las pruebas visuales y de audio del [runbook](verificacion-v5.md). Cuando se afecte Rust, ejecutar M1 para validar el contrato y sus consumidores.
