# Continuidad: revisión de uso real de Windows

Revisión de la candidata Veladura. No instala ni sustituye la app real y no
modifica Android ni Jam. Las capturas de reproducción usadas en QA tienen
audio, portadas y letras sintéticos.

## Candidata visual y funcional

- La letra gana un fondo común con el escenario, sin el divisor vertical ni
  el rectángulo separado. Se conserva el desenfoque por verso y el foco nítido.
- Una paleta local válida conserva la última muestra completa mientras se
  resuelve otra portada. Una portada inexistente/inválida tiene un fallback
  claro; una respuesta de otra pista no puede recolorear la actual.
- El título original permanece en los datos, el tooltip y el nombre accesible.
  Solo se acorta un crédito final explícito entre paréntesis/corchetes si sus
  integrantes coinciden con créditos estructurados. Los demás quedan accesibles
  en el botón de créditos, sin modificar etiquetas, nombres ni búsqueda.
- El minirreproductor no pertenece al HWND de la ventana principal: incorpora
  WS_EX_NOACTIVATE y conserva topmost. El botón de expandir es la acción
  explícita de activación. Incluye portada difuminada y verso opcional.
- Para rueda discreta se conserva la distancia elegida en Windows con una
  transición más corta y se aplica el mismo comportamiento donde faltaba.
  Los eventos de desplazamiento de precisión no fuerzan la curva de rueda.
- Acceso a Internet normal **activado por defecto**, sin un trámite de primer
  inicio. Ajustes → Integraciones → Acceso a Internet es el mecanismo opcional
  de desconexión global; respeta perfiles existentes que lo desactivaron.
  Al estar apagado, Letras ofrece ir al ajuste en lugar de intentar descargar.
  El usuario sigue iniciando cualquier descarga del motor de forma expresa.
- El acceso anterior Probar-Ciacco-con-musica.cmd de Veladura únicamente
  sembraba sin Internet **su propio perfil QA**, no el perfil real. Los accesos
  humanos de Continuidad usan un perfil nuevo y el valor normal de Internet.
  En las pruebas automatizadas sí se usa un perfil descartable offline.

## Evidencia reproducible y límites

Windows 11 / Qt 6.12.1 / D3D11 RTX 3050. Ejecución privada con el recorrido
de 420 pistas sintéticas, 70 álbumes, dos tamaños (1536 × 864 y 960 × 620). Se
tomaron tiempos del clic Qt, construcción del destino y primer intercambio de
cuadro; no son latencia fotón a fotón. En la primera comparación de Continuidad,
Géneros y Ajustes mejoraron al volver (medianas 294,5→68 y 201→73,5 ms),
pero no en una primera entrada. Ese resultado no equivale a resolver el lag
en toda la aplicación. Las variantes y los registros están separados, sin
reemplazar Veladura.

La validación nativa del mini mostró Direct Composition D3D11, HWND
independiente, WS_EX_NOACTIVATE y la respuesta MA_NOACTIVATE al mensaje nativo
de activación. Se comprobó un verso local y la presentación de cinco artistas
y un título largo en ambos tamaños. Las pruebas focalizadas cubren continuidad
de paleta, créditos, rueda y precarga/reintento de artistas, y modelo con Internet
apagado y habilitado mediante un puente sin descarga real. No simulan un panel
táctil físico, ni un lector de pantalla, ni prueban el modelo de 380 MB.

El núcleo pasó 14 pruebas de identidad/caché/reintento de artistas. En un
probe real con dos nombres públicos y perfil desechable, Daft Punk recibió
biografía, retrato acreditado y ocho álbumes. MusicBrainz devolvió HTTP 503
para el otro nombre, por lo que la prueba completa de disponibilidad pública
no pasó. No se consultó ninguna biblioteca o cuenta personal.

## Continuidad-2: comparación nativa con carga diferida

Portable: `desktop/build-release/Windows-QA-Continuidad-2/Abrir-Ciacco-QA.cmd`
(o `Probar-Ciacco-con-musica.cmd` con dos pistas sintéticas). El SHA-256 del
ejecutable es `0819edbfe505390b26a432abc376c65818cc4878dee472f21260ce9ca9ffa031`.
La versión anterior queda intacta. No instalar ni usar los datos del usuario
para el recorrido automatizado.

La vista de Géneros entrega primero su selector real y construye después sus
listas; Ajustes solo construye su grupo seleccionado, conserva Tab si la
entrada sigue cargando y no vuelve a abrir un borrador al regresar. El álbum
temporal de Géneros se limpia al salir, pero se conserva el género de la
biblioteca. Las 54 comprobaciones focalizadas de navegación, paleta, teclado,
géneros y política de Internet pasaron.

Muestra A/B secuencial de perfiles nuevos (mismo fixture 420 pistas, D3D11);
tiempo desde el clic Qt en ms:

| Destino | 1ª entrada: hilo del clic antes → después | 1er cuadro antes → después | Contenido listo después | Cuadro mediano al volver antes → después |
|---|---:|---:|---:|---:|
| Géneros | 247 → 19 | 300 → 79 | 623 | 265,5 → 65,5 |
| Ajustes | 172 → 10 | 253 → 62 | 225 | 272 → 62,5 |
| Artistas | 113 → 71 | 181 → 126 | — | 138 → 110,5 |
| Canciones | 67 → 51 | 193 → 220 | — | 163,5 → 166,5 |

`Contenido listo` espera las dos listas de Géneros o el panel de Ajustes
seleccionado. No es el tiempo de salida a pantalla ni garantiza que cada
miniatura esté cargada. El desdoblamiento elimina el bloqueo del clic sin
afirmar que toda la carga ya es rápida. Géneros en frío sigue por optimizar.
Memoria privada pico de los procesos QtTest: 443.514.880 → 472.543.232 bytes;
unos 27,7 MiB adicionales para este recorrido, no RAM en reposo del producto.
Registros locales: `target/qa-grietas-bench/paired-before.log`,
`paired-after.log`, `paired-ram.txt`, `cold-focused2.log` y `floating.log`.

La prueba nativa adicional reprodujo una secuencia con portadas reales de
prueba: #7b69dc → #13925d → #7b69dc, sin pasar por el color de reserva. En el
mini se activó la letra con clic, se avanzó/regresó de pista y se verificó que
el mini no adquirió foco. En ambos tamaños se esperó el fin de la transición
y no hubo superposición entre portada y título.
Se comparó también una variante desechable que reducía solo la precarga de
delegados fuera del área visible de Géneros. En seis entradas alternadas por
tamaño (tres por variante), las medianas de contenido listo fueron 595 → 536 ms
en pantalla ancha y 421 → 429 ms en compacto. No se incorporó: la ganancia no
fue consistente y el margen de precarga también ayuda al seguir desplazándose.
El siguiente cuello es la creación inicial de los delegados visibles, no un
ajuste de red ni la distinta duración de la animación.
El ejecutable 0819EDBF…FFA031 pasó CTest de arranque y smoke. Tras ajustar
dos esperas de pruebas para validar los resultados asíncronos reales sin
cambiar el binario, también pasó el gate completo de interfaz: 685 pases,
0 fallos y 1 prueba omitida. Registro final: target/qa-grietas-bench/ctest-ui-rerun.log.
