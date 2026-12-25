# Biblioteca visible: línea base Release de la Ola 2

Medición del ejecutable Windows completo, no del mock ni de un ejecutable de
pruebas. Para repetirla, usa [el banco de biblioteca](https://github.com/dbqp01/ciacco/blob/473bc137/bench/README.md#scroll-y-latencia-del-escritorio-visible-sin-audio).

Equipo de referencia: Intel Core i5-12450HX (12 procesadores lógicos), NVIDIA
GeForce RTX 3050 6GB Laptop GPU, plan de energía Equilibrado. Qt 6.12.1,
MinGW 15.1, CMake Release, Rust Release. Cachés del sistema y del controlador
sin purgar y carga habitual del escritorio no controlada; no es un arranque en
frío del sistema operativo. El banco trabaja con la ventana maximizada visible,
no con `offscreen` ni un escritorio virtual.

## Qué se midió

- Tres procesos, cada uno con perfil nuevo, sin agentes, sincronización, red ni
  dispositivo de audio. Misma fuente sintética: 416 FLAC, 104 álbumes de cuatro
  pistas y 104 JPEG de 768 × 768 embebidos. Nunca se abrió el perfil personal.
- El tiempo del primer cuadro se registra en la aplicación desde `main()` al
  primer `QQuickWindow::frameSwapped`, recibido en la cola de la aplicación.
  La memoria del primer cuadro viene de `K32GetProcessMemoryInfo`.
- Carga desde disco, extracción de carátulas y navegación reales. La métrica
  «índice y portadas listos» exige ventana D3D11 expuesta, 416 pistas en la
  sonda de la app, 104 archivos de carátula y navegación accesible. Incluye
  arranque, importación y muestreo. Se cronometra además el primer y último
  JPEG extraído según su escritura en el perfil nuevo, desde el lanzamiento.
  Ninguna de estas medidas equivale a pintar un JPEG en la pantalla.
- Primera y segunda visita a Álbumes y Canciones en el mismo proceso. Desde
  invocar el botón de la barra lateral hasta detectar el primer elemento visible
  mediante UI Automation. Incluye el coste del observador; no es latencia de red.
- 90 eventos de rueda dirigidos al HWND del proceso de prueba, sin mover el
  puntero global. CPU y memoria pertenecen solo a Ciacco, durante el scroll.
  CPU 100 % equivale a un núcleo lógico; la columna de equipo divide por 12.
  La memoria privada (PrivateUsage) no equivale al conjunto residente (RSS).
- Cuadros reales completados por el render loop de Qt en el intervalo de scroll;
  intervalo en ms y p95 por rango más próximo entre marcas consecutivas, no
  interpolación de FPS cada 500 ms. La traza escribe al disco y forma parte del
  protocolo. No equivale a presentación física: ETW/PresentMon devolvió acceso
  denegado (código 6), sin cambiar los permisos del sistema.

## Resultados: 22 de diciembre de 2026

Base `7f59b547`, Windows `Microsoft Windows NT 10.0.26300.0`; ejecutable SHA-256
`6F22772BBAB5316735F7F815EE9195B544BD908CAB6CEFF8491EC301173BAE34`. Resolución lógica 1536 × 816,
escala 125 %, refresco anunciado 144.002 Hz. No hay delta A/B: no se cambió lógica de producto en este frente.

| Métrica | R1 | R2 | R3 | Mediana |
|---|---:|---:|---:|---:|
| Motor listo desde main (ms) | 248.00 | 237.00 | 251.00 | 248.00 |
| Primer cuadro desde main (ms) | 1560.00 | 1337.00 | 1397.00 | 1397.00 |
| Memoria privada en primer cuadro (MiB) | 146.79 | 146.87 | 144.71 | 146.79 |
| Residente en primer cuadro (MiB) | 137.21 | 137.70 | 137.16 | 137.21 |
| Primera portada escrita (ms) | 3655.61 | 1823.79 | 1902.47 | 1902.47 |
| Las 104 portadas escritas (ms) | 4085.55 | 2239.63 | 2322.32 | 2322.32 |
| Índice, portadas y ventana disponibles (ms) | 4862.12 | 2848.44 | 2905.78 | 2905.78 |
| Álbumes: primera visita (ms) | 220.27 | 200.79 | 290.95 | 220.27 |
| Álbumes: segunda visita (ms) | 58.34 | 31.45 | 52.96 | 52.96 |
| Canciones: primera visita (ms) | 204.30 | 195.03 | 188.75 | 195.03 |
| Canciones: segunda visita (ms) | 41.20 | 36.29 | 38.37 | 38.37 |
| Inicio en reposo: CPU por núcleo (%) | 1.47 | 0.00 | 1.47 | 1.47 |
| Inicio en reposo: memoria privada (MiB) | 195.48 | 193.79 | 192.01 | 193.79 |
| Inicio en reposo: residente (MiB) | 179.96 | 182.80 | 179.39 | 179.96 |
| Scroll: CPU por núcleo (%) | 53.29 | 50.42 | 49.31 | 50.42 |
| Scroll: CPU del equipo (%) | 4.44 | 4.20 | 4.11 | 4.20 |
| Scroll: memoria privada media (MiB) | 256.03 | 257.76 | 255.32 | 256.03 |
| Scroll: pico privado muestreado (MiB) | 258.26 | 260.04 | 257.77 | 258.26 |
| Scroll: residente medio (MiB) | 239.06 | 244.55 | 241.01 | 241.01 |
| Scroll: duración (ms) | 4720.91 | 4710.19 | 4721.20 | 4720.91 |
| Scroll: cuadros de Qt | 669.00 | 678.00 | 678.00 | 678.00 |
| Scroll: cuadros completados por segundo | 142.95 | 144.01 | 143.58 | 143.58 |
| Scroll: intervalo p50 (ms) | 7.00 | 7.00 | 7.00 | 7.00 |
| Scroll: intervalo p95 (ms) | 9.00 | 9.00 | 9.00 | 9.00 |
| Scroll: intervalo máximo (ms) | 25.00 | 12.00 | 17.00 | 17.00 |
| Primera fila visible al final del scroll (base 0) | 135.00 | 135.00 | 135.00 | 135.00 |

Las cifras son por ronda (redondeo a dos decimales). Los intervalos y FPS se calculan solo dentro del scroll; no incluyen el arranque, reposo ni los cambios de vista. Los rangos de las tres rondas se leen directamente de R1–R3. La memoria de scroll es la media temporal aproximada de muestras periódicas. Los datos crudos y el manifiesto permanecen en el directorio ignorado que imprime el banco.

**Lectura:** en este recorrido no apareció un cuello de botella de scroll que
justifique cambiar el producto a ciegas. Sí cuesta más la primera visita
y hay dispersión en la disponibilidad del índice (2,85–4,86 s); la siguiente
medición debería separar en una traza el arranque del proceso, la extracción y
la carga de las primeras imágenes visibles. No atribuir la diferencia entre
rondas a una regresión ni extrapolarla a YouTube, audio físico o bibliotecas
más grandes. El pico aislado de 25 ms no demuestra un problema de audio.
