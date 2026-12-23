# Ola 14 · Mediciones Release

## Método

Misma máquina Windows/D3D11, binarios congelados. Se crearon perfiles independientes con una biblioteca sintética: 416 FLAC/104 portadas y una ampliación a 4.992 filas, 104 portadas/26 artistas. No se leyó el perfil del usuario ni se emplearon credenciales. Los escenarios con fuente usaron exclusivamente el proveedor de pruebas en 127.0.0.1. En los pares se alternó AB, BA, AB; el primer cuadro usa caché QML nueva por proceso, no caché del sistema operativo purgada.

La primera comprobación por corte usó una extensión Qt de QA externa cargada explícitamente sólo al lanzar el binario sintético, en un escritorio Win32 privado que **no se activó**. La extensión invocó `QAccessibleActionInterface::pressAction` en el control real y verificó el resultado. Windows podía estar siendo utilizado mientras tanto. Los tiempos de navegación de esta prueba van desde el inicio de la acción hasta hallar el primer delegado visible en el árbol Qt; **no son primer fotón, FPS físicos ni latencia de audio**. En cada tabla, A y B son medianas por columna; Δ es la mediana de `B − A` de cada par y puede diferir de restar ambas columnas.

## Corte 1 · Primera reproducción desde el listado

Comparación `9c5cb00e` → `4a004866` (SHA-256 EXE `CFD87663EB77FC1A2538490E4C4BED0BC9BD13CE8157BA9940E7A0E834546F14` → `6D401A8D9D53046AE83E7242D096202DAC21B2FD80352D5E8D850FB34B4AAA6F`). En los ocho arranques se verificó `libraryTrack-0`, id 1, acción `Press`, reloj >250 ms y longitud completa de la cola activa. Se verificó también la **misma secuencia de IDs** en las sesiones escritas: 416 y 4.000 (límite de persistencia con 4.992 activas). No se midió el instante en que sonó el primer PCM.

|Pistas|A (ms)|B (ms)|Δ pareado (ms)|Pares|
|---|---:|---:|---:|---:|
|416|112,60|113,36|+0,76|1|
|4.992|283,48|217,66|−60,74|3|

En 4.992, los tres deltas fueron −65,82 / −60,74 / −57,54 ms. La ausencia de ahorro en el control pequeño no prueba equivalencia general.

## Corte 2 · Álbumes y Artistas

Comparación `4a004866` → `67e87561` (SHA-256 EXE C2 final `55116358AAA8E93C0831F7AEBC4414FC62EBB6E878395D80C83FD328B6B3BAE0`). Se pulsaron `rail-albums` / `rail-artists` alternadamente y se comprobó `albumTile-0` / `artistTile-0`. Tres pares locales de 4.992:

|Vista|A (ms)|B (ms)|Δ pareado (ms)|Δ privado al aparecer (MiB)|Δ WS (MiB)|
|---|---:|---:|---:|---:|---:|
|Álbumes, primera|215,66|169,10|−49,56|−6,55|−8,50|
|Artistas, primera|283,79|213,05|−17,11|−2,77|−1,40|
|Álbumes, segunda|231,42|224,33|−7,09|−9,24|−10,29|
|Artistas, segunda|258,76|321,38|+62,62|+2,63|+4,94|

La acción síncrona de abrir Álbumes mejoró −48,99 / −50,36 ms pareados (primera / segunda). Artistas **no mejoró de forma uniforme**: la segunda visita varió +215,95 / +62,62 / −101,58 ms por par. No atribuir esa variación al número de artistas sin traza.

Control con fuente sintética, 1 par/4.992, con el candidato final: al filtrar la fuente se comprobaron sus **dos discos concretos** en ambos binarios. Primera visita Álbumes 170,14→169,71 ms (acción síncrona −23,30 ms); Artistas 241,63→232,50 ms. Segunda visita Álbumes −10,95; Artistas +79,32 ms. La variante preliminar con índice de carátulas ansioso también se probó en 416 y 4.992; sus cifras se conservan en el JSON, pero **no** se presentan como resultado del candidato final.


## Corte 3 · Mutaciones de listas gestionadas

Comparación `67e87561` → `b06f694b`, ejecutable Release SHA-256 `1E7D1F97E3D560CF387FCFB976505771B666B0BCF002E1EB681D374951696361`. Banco independiente: una instancia real de Main / CoreBridge / DesktopCore con Qt **offscreen, backend software**, ventana lógica de 1.280×800. No usar este ensayo para evaluar D3D11, FPS ni audio. Los perfiles de esta serie tienen 416 o 4.992 ficheros sintéticos mono PCM16 a 8 kHz; **no son** el catálogo de FLAC/carátulas usado en C1/C2 y en la tabla visible.

Cada lote repite cuatro veces: crear una lista vacía, añadir la primera pista local, repetir el alta idéntica (no debe duplicar) y borrar la lista. Son 16 operaciones síncronas reales. Por proceso: un lote de calentamiento excluido y cinco lotes medidos, con 35 ms entre lotes. Tiempos enteros de reloj de pared. No se midió el tiempo independiente de cada operación.

|Pistas|C2, ms por 16 operaciones|C3, ms por 16 operaciones|Diferencia de las medianas|Pares|
|---|---:|---:|---:|---:|
|416|642|148|−494 ms (−76,9 %)|3, orden AB / BA / AB|
|4.992|5.463|156|−5.307 ms (−97,1 %)|1, exploratorio|

El cambio evita reconstruir el catálogo entero al responder a las mutaciones cubiertas; el snapshot inicial de la biblioteca **no** dejó de ser completo. Tampoco se midieron bytes serializados, por lo que no se les atribuye una reducción cuantitativa. El JSON conserva los cinco valores de cada brazo y par, además de los SHA-256 de ambos ejecutables de pruebas. La mediana de medianas resume cada brazo.


## A/B conjunto en pantalla: base de Ola 14 → C3

Referencia: `9c5cb00e` → `b06f694b`. Perfil sintético, ventana nativa activa y expuesta; D3D11, 125 % y panel de ~144 Hz. Reproducción del primer FLAC local de 150 s, reloj avanzando por encima de 250 ms, ventana amplia. Se apuntaron 90 pasos de rueda exclusivamente a esta ventana; índices de primera fila antes y después registrados. Carga activa: CPU del proceso dividida por tiempo real y por 12 procesadores lógicos. Los picos provienen de contadores Windows tomados cada ~40 ms, en ventanas de al menos 125/500 ms (se conserva la duración real). Privado/WS por proceso y VRAM dedicada por PID. El clic mide el retorno de Windows UI Automation, no la primera muestra audible. Primer proceso fallido por un nombre reservado del arnés descartado antes de invocar ninguna pista.

Las cifras son medianas por brazo; para no inflar la carga de CPU, la traza de render se activó **solo en pasadas independientes** de FPS. No confundir sondeo a 1 s de actividad Qt con p95 de cuadros durante scroll.

|Métrica|416 · A → B|4.992 · A → B|
|---|---:|---:|
|Primer cuadro (ms)|1247 → 1336|1732 → 1886|
|Abrir Canciones (ms)|208,37 → 201,13|280,05 → 277,57|
|Primera acción UIA de reproducción (ms)|145,72 → 134,55|334,53 → 268,67|
|Clic de regreso a Inicio, control previamente localizado (ms)|66,39 → 58,93|58,54 → 58,97|
|Máximo privado en la ruta (MiB)|249,20 → 253,36|345,53 → 355,97|
|Máximo working set en la ruta (MiB)|239,12 → 245,61|335,11 → 346,55|
|Máximo de hilos en la ruta|55 → 54|55 → 55|
|Canciones reproduciendo · privado (MiB)|218,59 → 220,95|316,67 → 318,21|
|Canciones reproduciendo · WS (MiB)|210,80 → 214,01|303,64 → 308,42|
|Canciones reproduciendo · VRAM dedicada (MiB)|54,86 → 54,95|54,87 → 54,97|
|Canciones reproduciendo · CPU total (%)|1,79 → 2,14|1,96 → 2,51|
|Inicio reproduciendo · CPU total (%)|1,64 → 1,63|1,61 → 1,40|
|Scroll reproduciendo · privado medio (MiB)|225,93 → 228,68|316,10 → 319,52|
|Scroll reproduciendo · WS medio (MiB)|217,78 → 223,07|307,30 → 309,74|
|Scroll reproduciendo · VRAM dedicada al finalizar (MiB)|55,36 → 55,52|55,43 → 55,45|
|Scroll reproduciendo · CPU total (%)|3,71 → 3,90|3,30 → 3,96|
|Scroll · CPU GUI / fase (ms)|421,9 → 546,9|515,6 → 375,0|
|Scroll · CPU QSGRenderThread / fase (ms)|1250,0 → 1218,8|671,9 → 1171,9|
|Scroll · ocupado en el sistema (%)|33,36 → 32,14|31,85 → 35,76|
|Mediana del pico de Inicio por ejecución, ventana ≥125 ms (%)|6,68 → 6,72|6,76 → 7,56|
|Mediana del pico de Inicio por ejecución, ventana ≥500 ms (%)|4,07 → 3,84|4,82 → 5,03|
|Mediana del pico al hacer scroll por ejecución, ventana ≥125 ms (%)|7,56 → 7,61|6,76 → 7,66|
|FPS Qt en scroll con traza|143,34 → 143,41|143,08 → 143,58|
|p95 de cuadro en scroll (ms), con traza|9 → 9|9 → 9|

Pares físicos válidos (416 / 4.992): sin traza 3 / 3; con traza 1 / 2.
Recorrido en fila de listado, sin traza: 0 → 124 en todas las pasadas.

## Corte 4 · Pico de Inicio

En las 12 pasadas limpias, el máximo de Inicio fue **10,92 % en C3** al volver desde 4.992 pistas: 203,125 ms de CPU del proceso / ~155 ms / 12 procesadores; 94 ms de GUI y 31 ms del hilo llamado QSGRenderThread. La sonda QA se actualizó durante esa ventana. También hubo máximos de 9,24 % en 416 sin actualización de la sonda: no es una condición necesaria. Estos son máximos cortos, **no** CPU sostenida de reproducción ni atribución de todo el tiempo a QML/GC.

En el control causal, el mismo ejecutable C3 localizó el botón de Inicio antes del intervalo limpio y mantuvo la ventana en primer plano. El arnés esperó la actualización de la sonda y alineó el clic con el inicio de un intervalo de 2 s sin sondeo, comprobado contra el fichero QA. En una pasada separada retrasó exclusivamente el temporizador real de liberación de vista de 350 a 1.250 ms, sin tocar producto ni calidad. La marca del disparo proviene de la señal del único QQmlTimer de 350 ms hijo de collectionStage; no es la duración del GC. También se repitió la ruta antigua que enumera los descendientes de accesibilidad antes/después, separada de la ruta limpia. El arnés conserva los tiempos CPU de GUI y render en la ventana de mayor actividad, no una pila de muestras de todos los hilos.

|Ejecutable/control|Cola activa|CPU máx. limpio (% total)|Ventana del máximo desde inicio (ms)|Marca del temporizador (ms)|Máx. con búsquedas UIA (%)|
|---|---:|---:|---:|---:|---:|
|Base, 350 ms|4992|7,56|0–155|419|7,51|
|C3, 350 ms|4992|5,01|153–309|370|5,88|
|C3, 1.250 ms|4992|8,24|0–159|1284|8,51|
|C3, cola única, 350 ms (parcial)|1|6,76|0–154|421|—|

**El pico no siguió al GC:** con timer nominal se registró a 153–309 ms y el timer disparó a 370 ms; con timer retrasado se registró a 0–159 ms y el disparo fue a 1.284 ms. Por ello no se justifica eliminar el GC, volver a retener vistas ni tocar reproducción/efectos. La invocación y montaje de la ruta, los hilos Qt y el recorrido UIA pueden solaparse; lo medido no demuestra que un binding concreto sea la causa única del 10,92 %.

Perfilador QML diagnóstico, solo el proceso sintético, transporte loopback, aparte del A/B limpio: 28768 rangos GUI. La duración exclusiva calculada de eventos es tiempo transcurrido dentro de eventos QML, **no** tiempo de CPU por pila. Los mayores se conservan en el JSON. No mezclar sus tiempos con la ruta sin perfilador.
Cola de una pista: se verificaron la reproducción, el regreso a Inicio y su primer intervalo; la sesión QA registró 7.992 ms y una pista. La prueba terminó **antes de repetir la ruta con enumeración UIA completa**, por lo que no entra en el A/B general ni permite atribuir causalidad a la longitud de la cola.

**Límites:** son mediciones de proceso, no latencia del primer PCM, audio percibido ni atribución del resto de hilos de driver/audio por nombre. Tres pares no caracterizan todas las máquinas ni sesiones. El foco del usuario se devolvió al acabar la ventana de prueba; no se alteraron ajustes reales ni procesos ajenos.

### Qué hizo el hilo GUI al montar Inicio

Traza independiente con 2.637 definiciones de evento, 28.768 rangos y 1.954,932 ms de pared; la suma estimada de tiempos GUI exclusivos fue 132,36 ms. La ejecución de `Main.qml:990` (`gc()`) duró 18,903 ms. `HomeShelves.qml:493` (fila del carrusel de diez álbumes) registró dos alcances de creación: 0,014 y **36,871 ms inclusivos**. El segundo incluyó 10.387 eventos anidados y sólo 3,024 ms propios. En el subárbol: `CoverArt.qml:138`, 40 alcances de creación de Image, 4,832 ms exclusivos en total; línea 146 (tamaño de decodificación), 70 bindings, 3,258 ms; línea 149 (cache), 40 bindings, 2,349 ms. No sumar el padre y sus hijos como trabajo independiente.

En la traza completa, diez instancias de `AlbumCard.qml:86` costaron 1,858 ms inclusivos; las diez del fallback de software (`AlbumCard.qml:159`) sumaron **0,886 ms inclusivos**. Estaban en D3D11, pero el componente con fuente vacía no prueba doble decodificación ni duplicación de texturas. **C4: diagnóstico, sin parche.** El GC y el montaje existen; sus intervalos y magnitudes no explican en solitario el pico. Una prueba futura podría aislar cuántas tarjetas del carrusel es necesario construir inicialmente, midiendo también primera exposición, acceso mediante rueda/teclado y regreso, antes de proponer un cambio.

## Verificaciones de los cortes

|Corte y commit|Qt Quick · pasados / fallos / omitidos|CTest Release|
|---|---:|---:|
|1 · `4a004866`|989 / 0 / 9|3/3 · 406,47 s|
|2 · `67e87561`|993 / 0 / 9|3/3 · 390,49 s|
|3 · `b06f694b`|994 / 0 / 9|3/3 · 410,63 s|

Corte 3, Rust: workspace 631 / 0 / 3 en 2.505,36 s; Clippy con advertencias como errores terminó correctamente en 352,54 s.

**Balance:** mejoró la primera acción sobre Canciones en ambos tamaños y las mutaciones dirigidas de listas; no se demostró ahorro global de RAM, de CPU al hacer scroll ni de arranque. En 4.992, las medianas observadas aumentaron 154 ms en primer cuadro, 10,44 MiB de pico privado y 0,66 puntos de CPU en scroll; durante ese scroll la ocupación del sistema varió de 31,85 % a 35,76 %. El p95 medido en las pasadas separadas de fluidez no cambió. Estas diferencias justifican una réplica controlada antes de atribuirlas a un corte.

## Estado de implementación y límites del contrato

- Corte 1: IDs ordenados desde el modelo local a CoreBridge, sin materializar objetos JS; se conserva la semántica de estación, contexto, cola manual y límite de 4.000, no modifica rutas híbridas ni el reemplazo explícito.
- Corte 2: AlbumListingModel y ArtistListingModel reutilizan el catálogo compartido; índice de álbumes y portadas diferido, separación por proveedor e ID exactos, filtros y orden. Se mantiene la resolución de identidad híbrida verificada y un fallback de carpetas. Se corrigió la paridad QV4 para recorte de BOM en créditos, sin alterar IDs.
- Corte 3: contrato incremental de secciones para playlists locales y remotas; distingue cambios del catálogo de cambios de listas. El A/B funcional reprodujo en C2 la pérdida de ID local guardado y aparición de remoto sin fuente instalada; en C3 conservó el ID y el catálogo remoto quedó vacío. Quitar carpeta mantiene recarga canónica y un reintento de lectura si falla (sin repetir el borrado, con aviso si persiste); prueba inyectada 3/0/0. Las mutaciones de historial/valoraciones y el arranque/reescaneo aún requieren una siguiente fase para su granularidad o representación estructurada.
- Corte 4: diagnóstico en el documento, sin cambio de producto ni commit de corrección. No se identificó un cuello aislado suficiente para justificar arriesgar fluidez/retención. La tabla no demuestra una reducción global de CPU ni RAM; la prioridad siguiente es atribuir la regresión aparente del primer cuadro y del scroll en una réplica emparejada, además del regreso a Artistas.

Líneas de Store.qml: 6.478 (referencia), 6.462 (C1), 6.397 (C2), 6.409 (C3), 69 líneas menos netas. Los cambios desplazan trabajo de QML a modelos C++, no eliminan todo el espejo del catálogo.

Pruebas rápidas en los tres cortes: 96/0/0 cada uno. El startup CTest de los tres: 10/0/0 y smoke correcto. En C3 también pasó cargo fmt --all -- --check. Sin cambios a ciacco-core o Android; se verificó el workspace completo porque cambió desktop-ffi. El corte de diagnóstico no altera binarios ni necesita repetir esos gates. No se modificaron Now Playing, LyricDepth, website ni el perfil del usuario; no hubo push.
