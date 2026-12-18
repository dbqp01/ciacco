# Ciacco Windows: identidad, ritmo y coste

Dirección: **una sala de escucha**. La portada da el color; el texto y los
controles no bailan con ella. La aplicación se siente como Ciacco por la
reacción de la luz al audio, el ritmo al entrar en una canción y un mismo
lenguaje de capas, no por acumular efectos en todos los rincones.

- **Papel:** fondo opaco y tipografía de alto contraste para navegar, corregir
  tiempos y tomar decisiones. El tema ligero conserva jerarquía y foco.
- **Vidrio:** bordes de luz y velos locales; reservar el desenfoque real para
  una superposición que necesite separar el fondo. No volver a capturar toda
  la ventana para cada elemento. Añadir pigmento en el fondo, no en el texto.
- **Luz:** Sinestesia responde a sonido y se aquieta en pausa, silencio o
  movimiento reducido. La estética no depende de que la GPU sea potente.
- **Pulso:** el audio gobierna el reloj. No anticipar un verso para disimular
  retraso ni igualar un tiempo inferido con una marca validada. Las letras
  originales no se cambian sin confirmar en Studio.

## Primer incremento

- El resaltado respeta palabras sostenidas y no pasa por encima del siguiente
  ataque. Las pruebas deterministas usan texto original en español e inglés.
- Un seek confirmado vuelve a anclar la letra al tiempo que devuelve el
  reproductor, aun cuando el salto hacia atrás es menor a 400 ms.
- En reposo se reduce la consulta de instantáneas a 1 Hz, manteniendo respuesta
  inmediata por eventos. En reproducción sigue a 10 Hz para transporte y letras.
- Un velo estático centra la lectura sobre la portada sin añadir captura ni
  desenfoque. Lite desactiva ese velo y conserva la lectura.

### Evidencia del incremento

- El lanzador `desktop/build-release/Windows-QA-Identidad/Abrir-Ciacco-QA.cmd`
  abre el nuevo portable con su propio perfil. SHA-256 del ejecutable:
  `4d29579fe0b98c7bd5f363cc4953d3ec4ee5b8cd5317bf97d024f554263c1ee5`.
  El instalador anterior no se reemplazó.
- Qt Quick: 22 pruebas entre reloj de letras, integridad, coste de vidrio y
  reproducción con fuente de prueba, sin fallos ni pruebas omitidas.
- Alineación CTC local en la candidata anterior, con voces sintéticas habladas
  y un umbral de energía de 10 ms anotado por token. Español: 8/8, mediana
  47 ms, P90 93 ms, 4,08 s. Inglés: 8/8, mediana 20 ms, P90 40 ms, 3,12 s.
  No es una medición de canto, una validación de sílabas ni una métrica
  generalizable con ocho palabras. El algoritmo no se sustituyó.
- Repetir la prueba hablada en Windows con
  `python -I scripts/lyrics/bench/windows_spoken_onsets.py <exe> <directorio-con-models>`.
  No descarga modelos. La opción `--hybrid` admite Whisper si ya está instalado;
  las cifras anteriores usan solo CTC.

### Segunda pasada: sala de escucha

- Portable actualizado: `desktop/build-release/Windows-QA-Sala/Abrir-Ciacco-QA.cmd`.
  SHA-256: `1b2f33b14224826bb4ae774dfb4ace635407c72e3558e112f7cad2e608c0c153`.
- El ecualizador se construye al abrirlo por primera vez, conserva su estado y
  mantiene el foco de teclado. El título del asistente elige la forma completa o
  breve según el espacio que ocupa la fuente, sin truncar por un umbral de ancho fijo.
- Pruebas específicas de esta pasada: asistente 32/32, ecualizador 49/49,
  atajos 9/9. El caso de lectura verifica texto sin truncar y que Lite oculte
  el velo sin ocultar la letra.

## Verificación repetible

Ejecutar `scripts/windows/runtime-baseline.ps1 -Executable <exe>` en PowerShell
7 con Qt de la misma compilación en PATH y su directorio de plugins. Genera
audio silencioso y perfil desechable; no usa medios ni ajustes personales.
Comparar varias repeticiones fuera de una compilación. La CPU se expresa como
porcentaje de un solo núcleo; RAM incluye huella residente y bytes privados.
Es un escenario fuera de pantalla; por sí solo no mide la GPU, la escucha
subjetiva, el consumo con interfaz real ni la precisión de un alineador.

Para medir un alineador, la siguiente aceptación exige voces autorizadas de
ambos idiomas, marcas humanas sobre el audio, y segmentar por palabra/sílaba
cuando se conoce el inicio. Registrar mediana y P90 del error absoluto, tasa
de marcas asignadas y tiempo total. Mantener voces habladas y cantadas como
sets distintos; una pista silenciosa no sirve para puntuar la alineación.

### Coste observado: una comparación válida, no gasto cero

Los ensayos iniciales en offscreen de 20–47% en «pausa» no medían el mismo
estado: el perfil JSON incompleto no conservaba `onboardingVersion` y dejaba
activo el ensayo de bienvenida. El contador de cuadros mostró hasta 665
cuadros en 5 s y, al inspeccionar el árbol nativo, localizó los relojes de
`onboardingDemoField`. No se usa esa serie para afirmar ahorro en la biblioteca.

Corregido el perfil de medida, D3D11 en escritorio privado, un WAV silencioso
con WASAPI y 7 s de pausa/reproducción:

| Build | Pausa CPU / privado | Reproducción CPU / privado | Cuadros pausa / play |
|---|---:|---:|---:|
| Anterior, SHA 410d127… | 0,44% / 263,96 MiB | 32,57% / 262,75 MiB | sin sonda |
| Pulso con sonda QA | 0,44% / 259,22 MiB | 10,81% / 258,48 MiB | 0 / 301 |
| Pulso con sonda QA + Lite | 1,54% / 216,86 MiB | 2,21% / 213,13 MiB | 0 / 64 |

La CPU es porcentaje de **un núcleo lógico**, no de todo el equipo. Es una
pasada corta de PCM silencioso, no una promesa sobre biblioteca grande, un
concierto o el modo normal de audio. El reproductor continuó avanzando al ritmo
previsto con el motor nativo. La sonda solo se activa por argumento y perfil
separado: `scripts/windows/runtime-baseline.ps1 -Platform native -Frames`.

## Siguientes criterios

- El hardware de Windows y los diseños compacto y normal se verifican por
  separado. En cada recorrido: foco visible, nombres accesibles, estados
  vacío/error, acción primaria y contraste sobre portadas claras y oscuras.
- Una sesión compartida empezaría en LAN local y solo por elección explícita.
  Separar anfitrión y participantes; emparejamiento temporal, permisos de
  cola, confirmación de invitados y revocación al cerrar. No exponer WAN ni
  compartir audio, biblioteca, cuentas o letras por defecto. Es diseño, no
  una función ya implementada.
- No anunciar YouTube Music sin una integración autorizada que ofrezca el
  audio legalmente y funcione de extremo a extremo. No se reutilizan
  credenciales ni se añade un conector en este incremento.
- Mantener licencia MIT del proyecto. No se incorporan dependencias ni se
  redistribuyen voces o modelos. La prueba hablada usa las voces SAPI instaladas
  y el modelo local existente; las salidas se generan en un perfil desechable.
  Android permanece después de cerrar Windows.

## Referentes y decisión artística

- [Apple Music Sing](https://support.apple.com/en-afri/105076) une letra y nivel
  de voz. En Ciacco el rasgo prioritario es que la letra local pueda corregirse,
  verse con confianza y exportarse sin tocar el archivo de origen.
- [Spotify Jam](https://support.spotify.com/es/article/jam/) hace social la cola.
  Para Ciacco el recorrido propio sería anfitrión explícito y aportes locales
  aprobados, sin mezclar el acceso de invitados con el perfil de biblioteca.
- [Deezer Flow Tuner](https://newsroom-deezer.com/2026/02/deezer-launches-flow-tuner-personalized-recommendations/)
  permite expresar preferencias musicales. En Ciacco la selección debería
  explicar si proviene de parecidos de audio, favoritos o un filtro del usuario.
- [TIDAL Connect](https://support.tidal.com/hc/en-us/articles/360004565898-Tidal-Connect)
  enfatiza continuidad entre dispositivos de salida. En Ciacco primero se
  exige transporte estable, y que el cambio de salida conserve la cola.

Estas son referencias de producto, no una afirmación de paridad o superioridad.

## Prueba con canto real

Fuente: [JamendoLyrics MultiLang (Durand, Stoller y Ewert)](https://huggingface.co/datasets/jamendolyrics/jamendolyrics)
en revisión `de188c963fd4539bc769b3feb83582e5a9595e36`. Los dos MP3 originales y
sus anotaciones se usaron en un directorio temporal; no se distribuyen ni se
guardan en Git. El [manifiesto de licencias](https://huggingface.co/datasets/jamendolyrics/jamendolyrics/blob/main/JamendoLyrics.csv)
atribuye las pistas y separa sus licencias del código.

| Canto | Pista / licencia declarada | Palabras | Mediana / P90 | ≤100 ms | Latencia |
|---|---|---:|---:|---:|---:|
| Español | NANDOMALO, *Esencia*, CC BY-SA | 334/334 | 28 / 71 ms | 319/334 (95,5%) | 13,61 s |
| Inglés | Cortez, *Feel (Stripped)*, CC BY | 355/355 | 44 / 165 ms | 274/355 (77,2%) | 9,67 s |

Medido en Windows con el portable Pulso y el alineador CTC instalado. La entrada
fue texto y tiempo **de línea**; se reservaron las marcas de palabra para
puntuar. Abrir el acceso a Whisper ya instalado no cambió ningún resultado:
la ruta actual no usa la pasada de separación/Whisper para esa referencia
con marcas de línea. Esto no mide texto plano, transcripción, sílabas ni
muestras distintas de estas dos canciones. Los originales conservaron su hash.

### Pulso

- Portable: `desktop/build-release/Windows-QA-Pulso/Abrir-Ciacco-QA.cmd`;
  SHA-256 `51976a8387deb285b11e0b6a6dcc24e23461225c4aa361171ea6f725695d9f19`.
- La onda del transporte duerme en silencio y reaparece con señal. El vinilo
  usa 30 Hz y se detiene si la ventana pierde visibilidad/foco.
- Corregido el aviso de ciclo de bindings al ajustar el rótulo del asistente.
  57 pruebas focalizadas pasaron: formas de onda/vinilo, asistente, vidrio,
  transporte y Sinestesia. La pasada anterior de Sala pasó CTest 3/3
  (672 checks de interfaz, 7 de arranque y un shader omitido en software).

### Resonancia: candidato verificado

`desktop/build-release/Windows-QA-Resonancia/Abrir-Ciacco-QA.cmd` abre con un
perfil aparte. SHA-256 del ejecutable:
`f15520f1ffc22763c26deae940a86d131d53343f6a6b509fb84bd084d6c81e76`.

- Un perfil JSON parcial conserva las preferencias explícitas y completa
  las restantes. Pasaron 12 tests Rust de ajustes, incluido Internet/Discord
  apagados, Lite, volumen cero y versión de bienvenida.
- El vidrio se actualiza cuando el fondo de verdad se mueve. No se vuelve
  a capturar en silencio digital aunque siga corriendo el transporte.
  Pasaron 56 comprobaciones Qt focalizadas y los recorridos de la aplicación
  exacta en 1536×864 y 960×620 (26 capturas por tamaño).
- Comparación nativa separada con D3D11 y WASAPI, 7 s de PCM silencioso
  por estado:

| Build | Pausa CPU / privado | Reproducción CPU / privado | Frames pausa / play |
|---|---:|---:|---:|
| Anterior, SHA 410d127… | 1,32% / 263,03 MiB | 30,95% / 260,36 MiB | sin sonda |
| Resonancia | 0,88% / 260,44 MiB | 10,56% / 258,91 MiB | 0 / 249 |
| Resonancia Lite | 1,10% / 215,29 MiB | 4,41% / 213,73 MiB | 0 / 63 |

En el resultado normal solo quedaron el reloj del vinilo y la lectura de
medidores mientras reproducía, no los temporizadores del vidrio. Estas cifras
no extrapolan a una biblioteca grande, pistas audibles ni cada GPU.

- El ejecutable exacto repitió ambas alineaciones cantadas con todas las marcas
  de palabra: ES mediana/P90 28/71 ms en 12,64 s; EN 44/165 ms en 9,70 s.
- La lógica inicial de la [sala compartida](sala-compartida-lan.md) se ejecuta
  solo como módulo de CI (`cfg(test)`); 4 tests aislados. Sin transporte, QR,
  funciones remotas ni publicación. El instalador anterior permanece intacto.

### Límites de alineación con grabaciones cantadas

Se amplió la prueba del modelo instalado a seis pistas de JamendoLyrics.
Se entregó texto con inicios de línea, no las marcas de palabra que se usaron
para evaluar. No se redistribuyen las pistas ni el modelo. Resultados del
ejecutable Resonancia, en milisegundos:

| Idioma y pista | Palabras | Mediana absoluta | P90 | Sesgo mediano | Dentro de 100 ms |
|---|---:|---:|---:|---:|---:|
| ES, Esencia | 334 | 28 | 71 | −20 | 319 |
| ES, Fantasma | 88 | 63 | 647 | +4 | 57 |
| ES, Te Recuerdo | 458 | 36 | 106 | −25 | 409 |
| EN, Feel (Stripped) | 355 | 44 | 165 | +20 | 274 |
| EN, Bad Side | 440 | 51,5 | 673 | +25,5 | 300 |
| EN, Is It Right? | 212 | 132 | 1549 | +23 | 94 |

Las seis se contrastan en el mismo equipo con anotaciones humanas del
[dataset JamendoLyrics](https://huggingface.co/datasets/jamendolyrics/jamendolyrics)
(revisión de188c963fd4539bc769b3feb83582e5a9595e36); se respeta la licencia
por pista. Las grabaciones de habla sintética son otra prueba distinta.
Un desplazamiento global no soluciona los errores de la cola: su orden de
magnitud es mayor que el sesgo global y depende de la grabación.

El menú de la letra suma un ajuste de escucha por pista en pasos de 50 ms
(con límite de ±2 s). No modifica la letra, no guarda el ajuste, y lo
restablece al cambiar de pista. Los saltos a palabras vuelven a la escala
del transporte. Es una corrección de visualización, no otra alineación.

### Compás: QA del ajuste de escucha

El portable `desktop/build-release/Windows-QA-Compas/Abrir-Ciacco-QA.cmd`
usa un perfil independiente. SHA-256 del ejecutable:
`fc2f4ad6829c44671f782189537303a906a75b7f8e8ec534b57946c9064bf17b`.
Pasaron 33 pruebas del menú de letras y 12 del render sincronizado. El ejecutable
completó recorridos normal/compacto, 25 capturas por tamaño (sin repetir
bienvenida en el perfil de QA previamente inicializado).
En escritorio Windows privado también arrancó con D3D11 y WASAPI sin Qt
de desarrollo: 0 cuadros en pausa y avance real de 4951 ms de PCM silencioso.
Esa prueba no evalúa calidad audible. No se cambió el instalador anterior.

### Cadencia: guiar el comienzo de línea

Una simulación independiente ejecutó el modelo instalado en ONNX CPU y comparó
las rutas CTC con la misma señal. Reducir el peso de una entrada que se aleja
del inicio anotado (80 ms libres, pendiente 14 y tope 25) produjo P90 de
185→156, 926→253 y 1222→834 ms en los tres ejemplos EN; en ES pasó de 72→71,
2577→1128 y 174→109 ms. El decodificador y la tokenización del prototipo
difieren de los del ejecutable: **no son mediciones del producto**.
Estas seis pistas son exploratorias, no una prueba ciega sobre un corpus amplio.

El ensayo Rust aplica la guía solo a la entrada del primer carácter que el
modelo representa de cada línea cronometrada. No modifica las referencias
sin tiempos, no recalcula el modelo y no penaliza sostener la nota. Dos tests
fijan ese comportamiento y comprueban que una señal acústica fuerte puede
vencer una marca de línea incorrecta. Pasaron los 35 tests de alineación Rust.

La repetición en el ejecutable Release SHA-256
`7b9cb0367028d87bff55e91940a968539d917f4b5b485e963785ec020fb4ff18`
midió las 1887 marcas sin perder cobertura:

| Pista | Mediana anterior → Cadencia (ms) | P90 anterior → Cadencia (ms) | Dentro de 100 ms, antes → después | Tiempo Cadencia |
|---|---:|---:|---:|---:|
| ES, Esencia | 28 → 28 | 71 → 71 | 319 → 320 | 12,42 s |
| ES, Fantasma | 63 → 63 | 647 → 647 | 57 → 57 | 7,34 s |
| ES, Te Recuerdo | 36 → 36 | 106 → 87 | 409 → 417 | 8,95 s |
| EN, Feel (Stripped) | 44 → 45 | 165 → 158 | 274 → 275 | 10,14 s |
| EN, Bad Side | 51,5 → 46 | 673 → 211 | 300 → 336 | 9,75 s |
| EN, Is It Right? | 132 → 66 | 1549 → 989 | 94 → 122 | 7,19 s |

El grupo inglés pasó de 668 a 733 de 1007 marcas dentro de 100 ms; el español
de 785 a 794 de 880. No se agregó un modelo, no se midieron sílabas y
persisten errores perceptibles en algunas pistas. Se necesita un conjunto
ciego más diverso y referencias efectivamente imperfectas antes de
generalizar estos resultados.

Prueba adicional con referencias perturbadas ±200 ms (se conservó el orden y
no se cambiaron las marcas de verdad): en el par Te Recuerdo / Is It Right?,
ES mantuvo P90=114 ms y EN bajó de 1188 a 902 ms frente al ejecutable Compás.
Es una prueba controlada de dos pistas, no evidencia sobre letras incompletas
ni sobre errores de un proveedor concreto.

Portable: `desktop/build-release/Windows-QA-Cadencia/Abrir-Ciacco-QA.cmd`.
El SHA de arriba coincide con la copia. Completó normal y compacto (25
capturas por modo) y arrancó en un escritorio Windows privado con D3D11,
WASAPI y sin Qt de desarrollo. En el último smoke PCM silencioso: 0 cuadros
en pausa y avance de 4951 ms del reloj de salida; no equivale a evaluación
de calidad audible.

Repetición después de recompilar Release: CTest 3/3 (arranque 7/7,
interfaz 678 pruebas correctas sin fallos y smoke correcto). El render del
shader desenfocado no corre bajo el adaptador software de esa suite.
El mismo binario de tests, con D3D11 en escritorio privado, pasó LyricDepth
9/9, incluido el shader que se omite por software.

#### Cuatro pistas reservadas (sin reajustar las constantes)

Se escogieron antes de ver el resultado del ejecutable, entre las piezas no
usadas durante el desarrollo de Cadencia. La revisión del dataset es la misma,
pero estas cuatro grabaciones se usaron solo como comparación reservada.
Las cuatro declaran BY-ND; se procesaron localmente sin distribuir las pistas,
grabaciones derivadas, letras ni los resultados por palabra. Se publican aquí
solo métricas resumidas y atribución.

| Pista | Palabras | Mediana Compás → Cadencia (ms) | P90 Compás → Cadencia (ms) | Dentro de 100 ms |
|---|---:|---:|---:|---:|
| ES, La rumba del coronavirus (Rich Don Jeri) | 224 | 25,5 → 25,5 | 79 → 79 | 216 → 216 |
| ES, Quiero y Puedo (Nacidos de la Tierra) | 640 | 28 → 28 | 63 → 61 | 623 → 626 |
| EN, Back In Time (Songwriterz) | 238 | 68 → 43 | 841 → 578 | 138 → 160 |
| EN, The Statement (Wordsmith) | 581 | 38 → 35 | 360 → 287 | 427 → 436 |

Cobertura completa de las 1683 marcas reservadas. En inglés, 565→596 de 819
marcas dentro de 100 ms. Se conserva el software y las dependencias sin cambios
de licencia. Estos resultados no generalizan a todo el audio cantado.

En otra prueba controlada se sustituyeron 29/640 palabras en Quiero y Puedo
y 28/581 en The Statement. Se mantuvieron orden, tiempos de línea y texto
restante. El runner emparejó por posición para no reordenar estribillos
repetidos y excluyó solo las 57 sustituciones, sin exigir que el alineador
las corrigiera. Se mantuvieron las 611 y 553 marcas evaluables. Entre
Compás y Cadencia, ES conservó P90=65 ms; EN pasó de 278 a 268 ms.
Las palabras sustituidas no se recuperaron automáticamente: esto mide
resistencia al texto imperfecto, no exactitud de reconocimiento autónomo.

### Estrofa: lectura de respaldo, no otra sincronización

En «Origen de la letra», el control «Leer por línea» conserva la línea activa
y sus saltos, pero desactiva el resaltado de palabras, incluidas las
estimadas. Se revierte con el mismo control o automáticamente al cambiar
de pista. Es solo presentación: no modifica letras, tiempos de palabras,
preferencias ni sidecars, y no inicia trabajos ni descargas. Está disponible
para letras locales con presentación por palabra, no en fuentes protegidas.

Se eliminó la etiqueta «confianza» de la cobertura del alineador. Si se
dispone de un valor válido, el menú expone «% de palabras ancladas» y aclara
que no mide la precisión. Etiquetas accesibles con navegación de teclado
y 46 casos Qt focalizados correctos (34 de menú y 12 de letras sincronizadas).

Portable: `desktop/build-release/Windows-QA-Estrofa/Abrir-Ciacco-QA.cmd`.
SHA-256: `7baff72be34640d6c5b922ca31b88409ab37ecf624960dd9647faccb1d416bf9`.
Pasó recorrido completo en normal y compacto (25 capturas por tamaño);
arrancó con D3D11 y WASAPI en escritorio Windows privado sin Qt de desarrollo.
En la prueba sintética de PCM silencioso se observaron 0 cuadros en pausa
y 4931 ms de avance del reloj de salida. No se repitió toda la suite de
Cadencia en esta revisión de presentación. Cadencia, el perfil principal
y el instalador anterior permanecen intactos. Jam no se incluye.

### Audio: preservar la cola al remuestrear

Prueba reproducible sin abrir dispositivo: un segundo de PCM mono a 44,1 kHz
con un impulso de amplitud 0,8 a dos cuadros del final, en bloques de 997
cuadros. Conversión a 48 kHz: antes 47.970/48.000 cuadros y pico 0,000008;
con la corrección 48.000/48.000 y pico 0,723505 (filtrado, no ganancia extra).
El motor permanecía esperando contexto a la derecha del filtro y descartaba
esos cuadros al cerrar el decodificador o cambiar de pista.

En un EOF limpio se completa el contexto que falta con ceros de filtro,
pero no se añaden cuadros fuera de la duración de la fuente. Se conserva el
orden de ReplayGain y crossfade. Se encola la cola de la pista anterior
antes de publicar la frontera gapless; el decodificador entrante de crossfade
también drena si termina limpiamente durante la mezcla. No se prolonga audio
tras errores de decodificación, no se altera el limitador ni el remuestreo
continuo, y la finalización repetida no añade cuadros.

Esto demuestra una pérdida PCM corregida en la ruta de reproducción;
no es una prueba de escucha, garantía de continuidad acústica perfecta ni
evaluación en todas las salidas. No se recompilaron los portables anteriores.

Pasaron 37 tests sin escuchar por altavoces: 13 de remuestreo, dos de
integración WAV (gapless/crossfade), un cambio gapless headless, 19 de
DSP/EQ/limitador y dos de ReplayGain. La prueba gapless ve en el ring
exactamente 2400 cuadros del WAV a 44,1 kHz antes de promover la pista
siguiente. La corrección está en código fuente, no en Cadencia, Estrofa
ni en el Debug actual del laboratorio Jam.

### Audio: ejecutable Release del árbol de desarrollo

Se reutilizaron dependencias y objetos de `desktop/build-release-features`,
dos trabajos como máximo y guardia de disco de 3,5 GiB. Disponible observado
con muestreo cada 2,5 s: 6.454.710.272 bytes al inicio, mínimo 6.361.878.528,
6.377.234.432 al terminar. No se limpió ni duplicó ningún paquete.

`desktop/build-release-features/ciacco_desktop.exe`, SHA-256
`beb926abbd31d6a65335c758c60f16429695776c736a6b62a23d6a5ae14a7a03`.
Es Release local con dependencias Qt de desarrollo, no un portable, ni un
instalador, ni una publicación. La opción de laboratorio Jam no se activó
en Cargo. Cadencia y Estrofa conservaron sus hashes.

En ese SHA exacto, `scripts/windows/runtime-baseline.ps1 -Platform native
-Frames -Seconds 4 -SourceRate 44100 -VerifyEof` verificó el reloj (avanzó
4931 ms tras reanudar), una pausa, el EOF natural de 10 s de PCM silencioso
a 44,1 kHz y la presentación D3D11 con perfil aislado. Es un smoke del
salto por la ruta WASAPI; la longitud y el impulso terminal se midieron
directamente en PCM del motor en los tests anteriores, no por grabación
de la salida. No se tocó el perfil real ni se usaron altavoces audibles.

### Veladura: desenfoque visible en la sala de letras

Las capturas antiguas con el adaptador software no eran evidencia del shader
de profundidad. Con Direct3D 11, Estrofa conservaba desenfoque tipográfico al
reproducir con efectos; el velo neutro, en cambio, tapaba la difusión de la
portada. Se elevó la presencia de la portada desenfocada que ya vive en una
textura cacheada de 144×144, se redujo el velo y se acentuó suavemente la
caída en los versos cercanos. El verso activo no pasa por la textura de
desenfoque. Se respetan Lite, movimiento reducido, alto contraste y el
fallback software. No hay un segundo temporizador o captura del fondo.

Se descartó una segunda captura de vidrio a tamaño del panel: en la primera
ventana corta de reproducción subió memoria privada a 364 MiB y CPU de un
núcleo a 34,38%. La variante sin esta captura mantuvo ~338 MiB en esa ventana.
Las ventanas cortas no reemplazan las mediciones repetidas.

`desktop/build-release/Windows-QA-Veladura/Abrir-Ciacco-QA.cmd` usa perfil de QA
y reutiliza las DLL de su carpeta vecina Windows-QA-Estrofa; no mueve ni
modifica Estrofa. SHA-256 del EXE:
`0f15e197bbbbd5c41e428cd70d097bed8954a4d640aad4bb68a6085c4f231d72`.
Se ejecutó esa copia en Direct3D 11, sin Qt de desarrollo, con 25 capturas
por cada tamaño. Pasaron 55 pruebas Qt de letras (9 de profundidad, incluido
el shader real de desenfoque; 34 de menú y 12 de sincronización). No es
un instalador o publicación.

Prueba de costo repetida en el mismo panel de letras, pista sintética,
tamaño normal y D3D11. Por cada par se usó el mismo intervalo corto y se
alternó Estrofa → Veladura; otro par tuvo retención de escena más larga.
CPU como porcentaje de un núcleo:

| Par | Pausa Estrofa → Veladura | Reproducción Estrofa → Veladura |
|---|---:|---:|
| 1 | 2,52 → 2,51 | 19,19 → 28,52 |
| 2 | 2,49 → 4,94 | 27,26 → 31,03 |
| 3 | 2,48 → 11,16 | 29,93 → 16,21 |

En reproducción, cambió incluso el signo de la diferencia; las medianas
fueron 27,26 y 28,52. No se puede afirmar reducción ni un sobrecosto estable
con estas ventanas. En pausa, las capturas y cambios de etapa contaminan
los recuentos; solo queda el reloj QA global en la lista de relojes activos.
La primera pausa de Veladura dio cero cuadros, no todos los pases.
Lite sigue disponible sin exigir este trabajo de GPU.
