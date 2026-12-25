# Rendimiento de escritorio: Ola 6

## Qué ocurrió con la señal histórica

El primer ensayo de esta sesión usó el Release de `4116cbfe` (SHA-256
`AA52B4EBBED2D039755F4A19A1878DA342D5DDF5DBCB8C5A00FB30104A575805`).
El ejecutable histórico de Ola 2 no estaba entre las copias locales de
`target/`, `build/` y los builds de escritorio: **la comparación con las
olas anteriores no es un A/B**. No se reconstruyó un binario pretendidamente
idéntico ni se usó otra versión en su lugar.

Misma biblioteca sintética (416 FLAC, 104 JPEG); el perfil de cada proceso
empieza vacío. Ventana visible en Windows, D3D11, 1536 × 816 lógicos, escala
125 %, 144,002 Hz, 12 procesadores lógicos, plan Equilibrado. El recorrido
avanzó de la fila 0 a la 135 en las tres rondas. No se purgaron cachés de
Windows ni del controlador. La primera ronda coincidió con lectura desde
disco para localizar/verificar binarios anteriores; se conserva como tal y
no se usa para estimar un efecto causal.

| Medida (medianas históricas → muestras del Release base) | [Ola 2](rendimiento-ola2.md) | [Ola 5](rendimiento-ola5.md) | R1 | R2 | R3 |
|---|---:|---:|---:|---:|---:|
| Primer cuadro desde main (ms) | 1397 | 1484 | 1696 | 1463 | 1366 |
| Primera portada escrita desde lanzamiento (ms) | 1902,47 | 1982,69 | 4483,10 | 1974,74 | 1876,89 |
| Última portada escrita desde lanzamiento (ms) | 2322,32 | 2414,93 | 4965,83 | 2407,61 | 2279,92 |
| Intervalo entre primera y última escritura (ms) | 419,86 | 432,25 | 482,73 | 432,86 | 403,03 |
| Inicio en reposo: memoria privada (MiB) | 193,79 | 196,90 | 194,01 | 195,86 | 191,84 |
| Scroll: memoria privada (MiB) | 256,03 | 258,82 | 255,07 | 257,37 | 258,21 |
| Scroll: CPU del proceso / equipo (%) | 4,20 | 5,10 | 4,33 | 4,39 | 4,37 |
| Scroll: CPU en unidades de un núcleo (%) | 50,42 | 61,18 | 51,91 | 52,64 | 52,46 |
| Cuadros completados por Qt / s | 143,58 | 144,02 | 142,11 | 142,28 | 143,64 |
| Intervalo p95 entre cuadros Qt (ms) | 9 | 9 | 9 | 9 | 9 |

Las tres muestras de CPU del Release base caen dentro del rango histórico
de Ola 2 (4,11–4,44 %): no reapareció el incremento de 0,90 puntos de Ola 5
en este ensayo. El tiempo hasta la última portada incluye todo lo anterior a
la **primera** escritura. Restando las marcas dentro de cada ronda, la mediana
de la ventana de escrituras histórica pasó de 419,86 a 432,25 ms (+12,39 ms),
no +92,61 ms. Esto no equivale a cronometrar el códec: se solapan lectura,
decodificación y escritura. Tampoco son píxeles presentados.

## Un coste atribuible: medir los cuadros cambia la CPU observada

Se alternó **el mismo ejecutable** en tres pares (traza/sin traza, orden
invertido, orden inicial). La única variable de aplicación fue la categoría
`qt.scenegraph.time.renderloop`, que en el banco histórico escribe cuatro
líneas por cuadro en un archivo redirigido. Las seis ventanas mantuvieron
calidad, efectos, biblioteca, temporizador de sonda y 90 eventos idénticos
de rueda: fila 0 → 135 siempre. Los tres logs trazados ocuparon 488–500 kB en
la ejecución completa; los otros tres no registraron líneas. No se alteró el
producto para conseguir esa diferencia.

| Par en orden de ejecución | CPU equipo con traza | Sin traza | Δ sin − con (pp) | CPU del proceso ahorrada en el recorrido (ms) |
|---|---:|---:|---:|---:|
| 1: con → sin | 4,328 % | 3,619 % | −0,709 | 390,625 |
| 2: sin → con | 5,035 % | 4,374 % | −0,661 | 390,625 |
| 3: con → sin | 4,479 % | 3,527 % | −0,952 | 515,625 |

Mediana de los deltas pareados: **−0,709 pp del equipo**, −8,51 pp de un
núcleo. El coste por hilo no se reparte de forma estable: con/sin traza, el
hilo identificado por Qt como `QSGRenderThread` consumió 1188/422,
1000/1141 y 1234/1188 ms, respectivamente. En el hilo GUI fueron 578/672,
1078/672 y 734/547 ms. Son tiempos de CPU acumulados en hilos comunes a las
dos muestras, **no** tiempos de GPU ni pilas ETW. CPU de todo el sistema durante
estos seis recorridos: 23,93–35,29 %. Sensor de GPU antes/después:
46,81–47,62 °C; no se obtuvo temperatura de la CPU. No puede asegurarse idéntico
estado térmico de CPU ni idéntica carga ajena.

Para decisiones futuras mide la CPU de uso normal sin la traza y verifica p95
en una pasada separada con traza. En estas pasadas con traza el p95 fue
8/8/9 ms; **no hay p95 medido en las pasadas sin traza**. Dado que ambas olas
históricas sí trazaban, este experimento no demuestra que el observador causara
su diferencia. Tampoco justifica tocar el renderizador, el audio o los efectos.

## Comparación de producto: base y candidato

A es el Release congelado indicado arriba; B es el árbol de Ola 6, SHA-256
`FCF76005D8F068078D1DAFFC41234BA389E1984500C934E2A01254F6D733ED54`.
Orden AB / BA / AB, muestras por orden de **par**, no por versión agrupada.
Los deltas se calculan de los datos sin redondear (B − A). En ambos lados:
traza activa y contadores por hilo, fila 0 → 135 en todas las rondas.
CPU son puntos porcentuales; memoria privada comprometida, no residente.

| Métrica | A: tres rondas | B: tres rondas | Mediana A → B | Δ por par |
|---|---:|---:|---:|---:|
| Primer cuadro (ms) | 1554 / 1407 / 1480 | 1494 / 1418 / 1396 | 1480 → 1418 | -60 / 11 / -84 |
| Índice y portadas listos (ms) | 4329,8 / 3093,5 / 3154,1 | 4253,0 / 3052,4 / 3054,1 | 3154,1 → 3054,1 | -76,8 / -41,1 / -100,0 |
| Primera portada escrita (ms) | 3164,6 / 1923,1 / 2019,8 | 3100,4 / 1938,8 / 1926,1 | 2019,8 → 1938,8 | -64,2 / 15,7 / -93,7 |
| Última portada escrita (ms) | 3570,0 / 2329,1 / 2440,7 | 3507,3 / 2346,5 / 2337,2 | 2440,7 → 2346,5 | -62,7 / 17,4 / -103,4 |
| Ventana de escrituras (ms) | 405,4 / 406,0 / 420,9 | 406,9 / 407,7 / 411,2 | 406,0 → 407,7 | 1,4 / 1,7 / -9,8 |
| Álbumes: primera visita (ms) | 200,6 / 211,9 / 265,9 | 245,4 / 247,3 / 213,3 | 211,9 → 245,4 | 44,8 / 35,5 / -52,6 |
| Álbumes: repetición (ms) | 50,1 / 66,3 / 48,8 | 44,6 / 56,4 / 41,1 | 50,1 → 44,6 | -5,6 / -9,9 / -7,7 |
| Canciones: primera visita (ms) | 150,6 / 156,0 / 198,4 | 188,9 / 210,5 / 203,6 | 156,0 → 203,6 | 38,3 / 54,5 / 5,2 |
| Canciones: repetición (ms) | 40,0 / 39,0 / 41,2 | 45,3 / 38,2 / 45,0 | 40,0 → 45,0 | 5,3 / -0,7 / 3,8 |
| Privada en reposo (MiB) | 197,38 / 195,95 / 195,73 | 193,52 / 193,14 / 195,97 | 195,95 → 193,52 | -3,86 / -2,80 / 0,23 |
| Privada durante scroll (MiB) | 259,12 / 258,82 / 258,72 | 250,91 / 250,59 / 253,45 | 258,82 → 250,91 | -8,21 / -8,22 / -5,28 |
| CPU sobre toda la máquina (%) | 5,22 / 4,34 / 4,46 | 5,08 / 4,12 / 4,18 | 4,46 → 4,18 | -0,14 / -0,21 / -0,28 |
| CPU en un núcleo (%) | 62,61 / 52,03 / 53,54 | 60,95 / 49,50 / 50,12 | 53,54 → 50,12 | -1,66 / -2,53 / -3,42 |
| Cuadros completados/s | 143,98 / 143,81 / 144,05 | 143,97 / 144,07 / 143,62 | 143,98 → 143,97 | -0,02 / 0,26 / -0,43 |
| Intervalo p95 (ms) | 8 / 9 / 8 | 9 / 8 / 9 | 8 → 9 | 1 / -1 / 1 |

Carga total del equipo durante el scroll: 19,93–27,52 %. Temperatura GPU antes/después: 43,06–45,88 °C.

## Reproducir los pares de Release

Con PowerShell 7 y Qt/MinGW del Release en `PATH`, prepara el arte sintético
como indica el [banco](https://github.com/dbqp01/ciacco/blob/473bc137/bench/README.md#scroll-y-latencia-del-escritorio-visible-sin-audio).
Usa dos ejecutables independientes: `$A` apunta a la referencia preservada y
`$B` al candidato. `$fixture` es el directorio que contiene `art/` y sus 104
JPEG sintéticos. No apuntes a una instalación ni a tu biblioteca personal.
Anota ambos SHA-256; el hash de HEAD en un árbol de trabajo con cambios **no**
identifica el candidato. Sin builds ni otros bancos en paralelo:

```powershell
$orden = $A,$B,$B,$A,$A,$B
foreach ($estudio in 'biblioteca','artista','rafaga') {
    foreach ($exe in $orden) {
        if ($estudio -eq 'biblioteca') {
            pwsh -NoProfile -File bench/windows-library.ps1 -Executable $exe -FixtureRoot $fixture -ProfileScroll -Rounds 1
        } elseif ($estudio -eq 'artista') {
            pwsh -NoProfile -File bench/windows-artist.ps1 -Executable $exe -Rounds 1
        } else {
            pwsh -NoProfile -File bench/windows-artist.ps1 -Executable $exe -RapidOnly -Rounds 1
        }
        if ($LASTEXITCODE) { throw "Ronda inválida: $estudio" }
        Start-Sleep -Seconds 2
    }
}
```

Para el A/B de **instrumentación**, usa el mismo ejecutable en los dos lados y
`-WithoutRenderTrace` solo en B, siempre con `-ProfileScroll`. Los resultados
crudos se guardan en las carpetas desechables que imprime cada banco; no
versionar perfiles, rutas absolutas ni logs crudos.
