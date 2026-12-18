# Respuesta: clics en ráfaga en Windows

Comparación contra Continuidad-2, con el mismo fixture sintético: 504 WAV,
72 álbumes con portadas, 24 listas, perfiles descartables e Internet apagado
solo para QA. Windows 11 / Qt 6.12.1 / RTX 3050 con D3D11. El núcleo de la
prueba reproduce en el modo sin salida física de Qt Test. Sin acceso a la
biblioteca real, carátulas personales ni red.

Se separan tiempo dentro del manejador de clic, ruta seleccionada, primer
intercambio de cuadro, y aparición de los controles y la primera fila del
destino. Para las ráfagas se probó también el segundo clic encolado por un
temporizador a 42 ms: retraso del despertar, procesado y contenido listo.
No es una medición del ratón ni panel táctil físico. La primera fila no
implica que todas las miniaturas ya estén decodificadas.

Hallazgos y cambios:

- Cada fila de pista construía por anticipado el menú entero y el selector de
  listas aunque nunca se abrieran (incluido un Repeater de listas). Se crean
  al activar su acción por clic o teclado, conservando sus comandos y cierre
  si cambia la pista de la fila. No se guarda un menú por pista de la biblioteca.
- En reproducción conservaba, durante la salida de la portada, su superficie
  de entrada de pantalla completa. Antes, el clic a Álbumes dejaba Artistas
  seleccionado cuando la animación seguía al 99,9 %. Ahora la animación no
  toma eventos durante la salida y, si el usuario cambia de destino, termina
  el traslado sin obligarlo a repetir el clic.
- En Artistas, los nombres y el marcador alternativo están disponibles
  primero; las ilustraciones decorativas de fichas se incuban sin bloquear la
  selección. Los retratos y portadas siguen decodificándose localmente y la
  galería no conserva todas las miniaturas en memoria fuera de la vista.
- El contador de créditos +N ya no pinta fondo en reposo, conserva blanco de
  lectura, sombreado tenue al pasar el puntero y borde de foco por teclado.


### Medición final (Continuidad-2 → Respuesta, en milisegundos)

| Acción | Amplia mediana / máximo | Compacta mediana / máximo |
| --- | ---: | ---: |
| Segundo clic en ráfaga → contenido | 263 / 395 → 188 / 244 | 322 / 401 → 118 / 127 |
| Canciones → contenido | 333 / 376 → 205 / 263 | 251 / 285 → 132 / 226 |
| Álbumes → contenido | 212 / 231 → 127 / 169 | 167 / 207 → 104 / 158 |
| Artistas → contenido | 230 / 266 → 180 / 208 | 148 / 232 → 130 / 181 |
| Géneros → contenido | 72 / 309 → 68 / 382 | 70 / 134 → 63 / 132 |

Pocas muestras por ruta: el máximo no equivale a una garantía de percentil.
Géneros en frío fue más lento en la única corrida amplia; sigue pendiente.
El pico de memoria privada en este recorrido de Qt Test bajó unos 56 MiB en
amplia y 52 MiB en compacta; no es una medición de memoria en reposo.

Candidato local, no instalador ni publicación:
`desktop/build-release/Windows-QA-Respuesta/Abrir-Ciacco-QA.cmd`.
`Probar-Ciacco-con-musica.cmd` inicia el mismo ejecutable con dos pistas
sintéticas. SHA-256 del ejecutable:
`CE4C939E2CE5FEFAEDD9EA4867D960FB40FCD7CC278CCE4FC26EA4DA61BF2450`.
