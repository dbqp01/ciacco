# Rendimiento Release: Ola 5 frente a Ola 2

## Biblioteca visible en Windows

Tres procesos por ola y tres perfiles nuevos: [mismo banco](https://github.com/dbqp01/ciacco/blob/473bc137/bench/windows-library.ps1), mismos 416 FLAC y 104 JPEG sintéticos, 1536 × 816 lógicos al 125 %, 144,002 Hz, D3D11 y 12 procesadores lógicos. Mismas condiciones y definiciones operativas que [Ola 2](rendimiento-ola2.md); caché del sistema y carga ajena no controladas. Base de Ola 5: `b117be9a`, ejecutable de escritorio Release SHA-256 `C2C04DB6CDB48BF6304FE07F722E2A38E14C976D7649569BA0BD3BEE927AD2A3`. Esta tabla precede a los cambios de fuentes de Ola 5; no atribuye sus resultados a esos cambios.

| Métrica | Ola 2 mediana | R1 | R2 | R3 | Ola 5 mediana | Δ absoluto |
|---|---:|---:|---:|---:|---:|---:|
| Motor listo desde main (ms) | 248,00 | 256,00 | 207,00 | 233,00 | 233,00 | -15,00 |
| Primer cuadro desde main (ms) | 1397,00 | 1527,00 | 1484,00 | 1378,00 | 1484,00 | +87,00 |
| Memoria privada en primer cuadro (MiB) | 146,79 | 150,22 | 148,85 | 147,06 | 148,85 | +2,06 |
| Residente en primer cuadro (MiB) | 137,21 | 137,80 | 138,13 | 136,86 | 137,80 | +0,59 |
| Primera portada escrita (ms) | 1902,47 | 2082,84 | 1982,69 | 1870,22 | 1982,69 | +80,22 |
| Las 104 portadas escritas (ms) | 2322,32 | 2588,80 | 2414,93 | 2293,04 | 2414,93 | +92,61 |
| Índice, portadas y ventana disponibles (ms) | 2905,78 | 3204,94 | 3066,73 | 2921,05 | 3066,73 | +160,95 |
| Álbumes: primera visita (ms) | 220,27 | 264,67 | 239,06 | 198,33 | 239,06 | +18,79 |
| Álbumes: segunda visita (ms) | 52,96 | 71,13 | 42,57 | 34,05 | 42,57 | -10,39 |
| Canciones: primera visita (ms) | 195,03 | 209,69 | 182,73 | 175,67 | 182,73 | -12,30 |
| Canciones: segunda visita (ms) | 38,37 | 47,47 | 47,84 | 42,57 | 47,47 | +9,10 |
| Inicio en reposo: CPU por núcleo (%) | 1,47 | 2,93 | 2,19 | 0,00 | 2,19 | +0,72 |
| Inicio en reposo: memoria privada (MiB) | 193,79 | 196,90 | 197,54 | 194,93 | 196,90 | +3,11 |
| Inicio en reposo: residente (MiB) | 179,96 | 179,81 | 180,86 | 179,79 | 179,81 | -0,15 |
| Scroll: CPU por núcleo (%) | 50,42 | 59,69 | 64,82 | 61,18 | 61,18 | +10,76 |
| Scroll: CPU del equipo (%) | 4,20 | 4,97 | 5,40 | 5,10 | 5,10 | +0,90 |
| Scroll: memoria privada media (MiB) | 256,03 | 260,32 | 258,82 | 255,66 | 258,82 | +2,79 |
| Scroll: pico privado muestreado (MiB) | 258,26 | 263,58 | 261,69 | 258,59 | 261,69 | +3,43 |
| Scroll: residente medio (MiB) | 241,01 | 240,41 | 241,60 | 239,69 | 240,41 | -0,60 |
| Scroll: duración (ms) | 4720,91 | 4764,42 | 4676,61 | 4724,70 | 4724,70 | +3,79 |
| Scroll: cuadros de Qt | 678,00 | 683,00 | 673,00 | 680,00 | 680,00 | +2,00 |
| Scroll: cuadros completados por segundo | 143,58 | 143,97 | 144,02 | 144,04 | 144,02 | +0,44 |
| Scroll: intervalo p50 (ms) | 7,00 | 7,00 | 7,00 | 7,00 | 7,00 | 0,00 |
| Scroll: intervalo p95 (ms) | 9,00 | 8,00 | 9,00 | 9,00 | 9,00 | 0,00 |
| Scroll: intervalo máximo (ms) | 17,00 | 12,00 | 12,00 | 14,00 | 12,00 | -5,00 |
| Primera fila visible al final del scroll (base 0) | 135,00 | 135,00 | 135,00 | 135,00 | 135,00 | 0,00 |

El delta es la diferencia de medianas redondeadas (puntos porcentuales para CPU). Qt terminó 673–683 cuadros por recorrido; sus intervalos no son una medición de presentación física. El p95 se mantiene en 9 ms y la fila final en 135. Las medianas del primer cuadro y de extracción suben, pero los rangos se solapan con los de Ola 2. La CPU de desplazamiento sí merece seguimiento: 4,97–5,40 % frente a 4,11–4,44 %; no hay un perfil o un A/B que identifique la causa. No se hizo ninguna optimización de producto basándose en estas tres rondas.

## Flujo de artista

Se midió el mismo ejecutable (no Qt Quick Test) en Windows/D3D11, con nueve procesos: tres por condición y un perfil nuevo por proceso. La biblioteca contiene cuatro WAV con créditos y dos lanzamientos distintos; el servicio HTTP sintético de la Ola 3 proporciona un homónimo y dos páginas del artista corroborado. El audio, el agente, la sincronización y los servicios públicos se desactivan. La fuente solo escucha en loopback. El escenario lento espera 550 ms en cada búsqueda y petición de página; en el fallido las peticiones de catálogo devuelven HTTP 503; en el último la aplicación arranca sin permiso de Internet.

| Desde la acción hasta la observación (ms, mediana; mín.–máx.) | Fuente lenta | HTTP 503 | Sin conexión |
|---|---:|---:|---:|
| Artistas → primer mosaico accesible | 56,38 (55,44–76,96) | 71,98 (57,07–77,98) | 52,96 (52,10–86,09) |
| Artistas → portada local visible en el mosaico | 100,77 (68,13–120,41) | 85,09 (68,75–93,14) | 66,69 (63,04–99,30) |
| Abrir artista → acción local «Reproducir» disponible | 69,19 (66,35–97,62) | 68,38 (67,84–94,96) | 89,16 (87,58–106,70) |
| Regresar al índice con solicitud en curso | 29,78 (16,11–30,78) | — | — |
| Reabrir artista → lector de biografía verificada disponible | 874,70 (827,47–915,22) | — | — |
| «Leer más» → control «Leer menos» | 27,54 (17,22–30,37) | — | — |
| «Cargar más» → primera fila nueva de la página 0 | 696,25 (658,64–724,25) | — | — |
| «Cargar más» → primera fila nueva de la página 1 | 667,81 (632,01–726,29) | — | — |
| Ficha → Inicio con acción local disponible | 50,57 (49,67–55,24) | 56,58 (44,22–62,67) | 41,76 (40,22–48,71) |

Los controles se observan con Windows UI Automation: estos tiempos incluyen el coste de invocar y detectar y **no** demuestran por sí mismos el primer cuadro ni la lectura del último píxel. La fila de *portada visible* sí contrasta dos colores ordenados de la portada sintética contra píxeles del escritorio, dentro del mosaico y comprobando que pertenecen a la ventana de prueba al frente; no se usa una escritura en disco, una URL ni un cambio de estado como sustituto. No se guardan capturas. La disponibilidad de las páginas se confirma por el control accesible propio de cada fila nueva, no por el retorno HTTP. El tiempo de regreso pendiente empieza después de que el servidor haya observado una búsqueda durmiendo, no antes del debounce.

En cada ronda lenta el servidor observó nueve peticiones de catálogo (incluidas dos páginas); en cada ronda fallida, una petición de catálogo y ninguna imagen remota; sin conexión, **cero peticiones** al servicio de la prueba. Ninguna de las nueve rondas hizo POST al proveedor. No se presenta la ausencia de una biografía verificada ni de páginas en un perfil frío sin conexión como una latencia de cero. El servidor controlado no reproduce la latencia de proveedores de Internet.

**Reproducir:** con el Qt/MinGW del Release en `PATH`, desde PowerShell 7 en el escritorio de Windows, ejecuta `pwsh -NoProfile -File bench/windows-artist.ps1 -Executable target/qt-release/ciacco_desktop.exe -Rounds 3`. Requiere Python 3 en `PATH` (solo biblioteca estándar). El [banco de Artistas](https://github.com/dbqp01/ciacco/blob/473bc137/bench/windows-artist.ps1) mantiene únicamente su propia ventana de prueba al frente; no manipula el ratón global ni la escala de Windows. Las muestras JSON y perfiles se crean en un directorio nuevo bajo `%TEMP%`, no en el repositorio.

**Comprobación tras los cambios de fuentes.** El Release final de esta ola (SHA-256 `AA52B4EBBED2D039755F4A19A1878DA342D5DDF5DBCB8C5A00FB30104A575805`) pasó los nueve recorridos: en cada ronda lenta se pudo volver durante la consulta, reabrir, expandir la biografía y cargar ambas páginas; con HTTP 503 hubo una consulta de catálogo sin cargar imágenes remotas; sin conexión no hubo peticiones al proveedor de prueba. Ninguna ronda hizo POST. Esta repetición comprueba el flujo en el binario nuevo: no es un A/B de rendimiento ni una repetición del smoke físico de audio.

**Próxima decisión:** perfilar CPU del mismo scroll con capturas ETW de proceso si están disponibles, sin elevar permisos por defecto. Para atribuir una diferencia, alternar ambos ejecutables Release sobre esta misma máquina/sesión, con la misma frecuencia, arte y estado térmico, antes de tocar el renderizado. Usar de nuevo el banco de Artistas para contrastar cualquier cambio posterior en el presupuesto o cancelación de fuentes.
