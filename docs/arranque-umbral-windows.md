# Umbral: arrancar sin construir lo que todavía no se abrió

Prueba Windows de alcance limitado, no publicación ni declaración de versión
estable. Conserva la interfaz y sus opciones de movimiento, vidrio y blur.

- Inicio deja de crear los cuerpos de **Reproduciendo**, **Studio** y **Cola**,
  y la ventana nativa del mini, hasta la primera apertura de cada uno. Se
  conservan tras su primera visita para no reconstruirlos al alternar. La
  primera apertura vuelve a ejecutar el mismo movimiento de entrada con la
  configuración del usuario. La cola mantiene un propietario estable de foco
  y el mini no se vuelve una ventana hija.
- El estado del motor de letras (que enumera hardware y consulta el árbol de
  modelos) se consulta cuando se abre una superficie que lo necesita. Las
  descargas activas mantienen su actualización de estado. No se cambia el
  permiso de red ni se omiten modelos instalados.
- El ordenamiento para reproducir toda la biblioteca se hace al pedir esa
  acción; ya no es un cálculo general de Inicio. La paleta escucha la
  configuración y la carátula/pista, no cada pulso de posición del audio.

## Validación de arranque

Release Qt 6.12.1 / Windows / D3D11 con escritorio privado, perfiles sin
red y fixture de 504 WAV sintéticos (72 álbumes con arte), sin biblioteca ni
cuentas reales. Referencia compilada del mismo árbol antes de este cambio,
con el mismo núcleo y las mismas DLL. Cinco aperturas por binario y perfil,
alternando orden. Se relanza proceso sin reiniciar el equipo ni vaciar la
caché de archivos. La marca de primer cuadro usa `frameSwapped`; el tiempo de
pared incluye además el primer resultado correcto de la API local de la
biblioteca. No es el tiempo hasta atender un clic, ni equivale a que ya se
hayan decodificado todas las miniaturas.

| Perfil | Primer cuadro mediana / máximo | Cuadro + conteo listo mediana / máximo | RAM privada mediana | Residente mediana |
|---|---:|---:|---:|---:|
| Vacío | 1151 / 1310 → 1022 / 1099 ms | 1190 / 1516 → 1063 / 1198 ms | 252,7 → 220,9 MiB | 247,1 → 213,4 MiB |
| 504 pistas | 1178 / 1794 → 1081 / 1736 ms | 1228 / 1849 → 1123 / 1793 ms | 320,1 → 286,4 MiB | 284,7 → 250,7 MiB |

La RAM se muestreó ~1,2 s después de confirmar el conteo, antes de abrir las
capas perezosas. No extrapolar ese ahorro a una sesión que ya las abrió.
Con `CIACCO_QA_STARTUP_TIMING=1` y un perfil explícito distinto del normal
se escribe `.qa-startup-timing.log` en ese perfil: solo marcas y milisegundos.
Sin ese ajuste no se escribe dicho archivo.


## Reproducción y reposo

Dos pasadas alternadas por binario, seis segundos por fase, WASAPI con PCM
silencioso de 48 kHz y efectos por defecto (Lite desactivado). No se mide la
carga del equipo sino el tiempo de CPU del proceso dividido por tiempo real.
Los porcentajes se expresan sobre **un núcleo lógico**. Parte de la muestra
coincidió con trabajo ajeno en el equipo, por lo que no se atribuye una mejora
robusta de CPU en reproducción.

- Pausa: **cero cuadros nuevos** en los cuatro tramos. CPU de referencia
  1,03–2,05%, Umbral 0,26–0,51%; RAM privada de Umbral 228–230 MiB, antes ~260.
- Reproducción: referencia 7,92–8,40% de un núcleo; Umbral 8,21–9,25%
  (aprox. 0,68–0,77% de la capacidad total de 12 hilos, solo como conversión
  de la misma métrica). Los cuadros fueron comparables, 220–225 frente a
  216–223 en cada tramo. RAM privada 259–260 frente a 230–233 MiB.
- No mide la salida audible, carga de GPU ni reproduce un escenario de
  juego/pantalla múltiple. No cubre otras máquinas ni el arranque desde disco
  frío; no se promete consumo cero.


## Segunda fase: memoria al recorrer la biblioteca

Control: Umbral con la corrección de incubación en Ajustes. Cambio: **Vidrio**,
que pide a Qt imágenes a la escala visible en píxeles físicos (incluye DPR y
margen para el movimiento existente). Los tamaños se redondean **hacia
arriba** para compartir decodificaciones cercanas y no recargar una imagen
por cada píxel de redimensionamiento. Sigue activo el recorte por aspecto,
el enmascarado y la carga asíncrona. El archivo original no cambia. En
Ajustes no se muestran ni habilitan controles parcialmente incubados.

Dos recorridos D3D11 del mismo fixture de 504 pistas y 72 portadas, con
Ajustes de red limitados al perfil sintético. Rangos de las medianas de uso
privado durante cada etapa; el proceso Qt Test incluye pequeños costes que
no están en el exe de usuario.

| Vista | Umbral | Vidrio |
|---|---:|---:|
| Álbumes | 302–320 MiB | 293–309 MiB |
| Canciones | 297–315 MiB | 288–296 MiB |
| Artistas | 325–331 MiB | 299–303 MiB |
| Géneros | 314–323 MiB | 298–300 MiB |
| Volver a Inicio | 359–366 MiB | 342–344 MiB |

En Artistas las dos nuevas primeras apariciones fueron 50 y 236 ms frente a
112 y 114 ms: no se ha demostrado que la navegación sea más rápida. En la
prueba de estrés (16 JPEG sintéticos de 1200×1800 o 1800×1200, tarjetas
de 112 puntos lógicos a 125%, mismo D3D11), el proceso del mosaico pasó
de **503 a 102 MiB privados**. No es el consumo de la app completa. Los
dos renders conservaron recorte y geometría; no son iguales píxel a píxel
porque el filtrado de detalles muy finos cambia al decodificar a escala.

En tres inicios de una ventana Qt mínima sin el motor/producto: 12 MiB
privados al construir el motor QML, 81 MiB tras presentar un área de
1280×800 en D3D11, 31 MiB con presentación por software. No es un coste
que se pueda restar exactamente de la aplicación. En el ejecutable real
de Vidrio se midieron aproximadamente 9 MiB privados al terminar el
núcleo, 17 al iniciar QML y 186–188 al presentar el primer cuadro vacío;
en Inicio estabilizado llega a 219–222. Con 504 pistas fueron
14 MiB tras el núcleo, 23 al iniciar QML, 250–252 en el primer cuadro y
277–279 estabilizados. La mayor asignación observada ocurre entre la
construcción de la interfaz y el primer render, no al abrir el motor.
No se confunden estos bytes de proceso con memoria dedicada de GPU.


Se probaron dos alternativas sin incorporarlas: alimentar el efecto de
vidrio directamente desde su captura produjo los mismos píxeles pero no
redujo la memoria en el banco (119,2 frente a 120,2 MiB); forzar la
liberación de recursos al minimizar la ventana Qt mínima no liberó RAM en
las condiciones del escritorio privado. No se degrada el vidrio ni se
eliminan vistas retenidas para presentar una cifra mejor.

## Contorno: un solo primer tamaño y dos estados de Inicio

Windows conserva el tamaño y posición guardados antes de presentar su
primer cuadro. El QML de producción comienza oculto; tras crearlo, el shell
restaura los límites y lo muestra. De este modo no se presenta el tamaño
provisional de 1280×800 para redimensionarlo después y recrear texturas.
Las tareas diferidas de medios/importación siguen en el mismo punto.
Inicio no construye carátula principal ni estantes locales en una
biblioteca vacía y deja de construir el panel vacío cuando ya hay pistas o
una fuente seleccionada. Conserva los controles, destinos y tratamiento
gráfico de ambos estados.

A/B alternado del **mismo perfil y hardware (D3D11)**, cinco aperturas por
binario/caso, sin reiniciar Windows ni vaciar su caché, usando Vidrio como
control. RAM privada/residente son del proceso de Ciacco, no VRAM. Primera
fila es biblioteca ya preparada sin pistas, no la primera visita de
onboarding; la otra biblioteca persistida tiene 504 WAV y 72 portadas.

| Perfil | RAM privada mediana (rango) | RAM residente mediana | Primer cuadro, mediana / máximo |
|---|---:|---:|---:|
| Vacío | 220,8 (217,8–222,0) → 167,1 (165,3–167,5) MiB | 213,3 → 155,0 MiB | 891 / 1096 → 665 / 875 ms |
| 504 pistas | 275,7 (273,5–279,2) → 250,4 (249,7–250,7) MiB | 243,9 → 239,7 MiB | 958 / 978 → 963 / 1045 ms |

El tiempo de la sonda combinado con la primera respuesta de API en vacío
pasó de 929 a 716 ms de mediana, pero una muestra llegó a 2372 ms aun
presentando el cuadro a 875 ms. No equivale a tiempo del clic en la
interfaz. El piloto de solo geometría mostró reducciones de ~27 MiB en
ambos perfiles. Con las dos mejoras integradas, no se suman resultados de
los bancos parciales. El lanzador real se probó en un perfil aislado con
límites guardados 960×620 y dos WAV del demo: DWM confirmó 1200×775 píxeles
a 120 DPI.

El objetivo orientativo de 60–100 MiB **no** se alcanzó. En el ejecutable
Contorno, la interfaz vacía oculta ya compromete ~56–59 MiB antes de mostrar y
~152–156 MiB al primer cuadro. El Qt+D3D11 mínimo de referencia ronda
81 MiB sin aplicación (no un límite matemático). Cambiar al bucle gráfico
básico ahorró solo unos MiB. Diferir la resolución de tres tipos QML apenas
redujo la memoria en el piloto; el heap regular de JS medido después de GC
al volver a Inicio fue ~4,7 MiB. No se usan esas mediciones para concluir
que toda la diferencia es de JavaScript, ni se fuerza el recolector o Lite.
El siguiente trabajo tendría que aislar y rediseñar recursos de la escena
y el modelo de colecciones de forma compartida y por demanda, con una
prueba de retorno real antes de promocionar un cambio de arquitectura.


Dos clones aislados de la misma biblioteca de 504 pistas separaron metadatos
de portadas. Con arte se midieron 247,8–248,5 MiB privados; sin arte
233,9–234,9 MiB. El ahorro de ~14 MiB de apagar portadas fue solo diagnóstico:
no se hizo en el producto y tampoco cerraría la brecha.

Verificación de Contorno: inicio y smoke Release pasan; 43 comprobaciones
nativas D3D11 pasan. La primera pasada amplia de Qt fue 693 OK, una prueba
omitida y una falla por esperar solo la existencia del botón de Ajustes
mientras se incubaba. El caso pasó al esperar la visibilidad del botón,
sin cambiar las comprobaciones de permisos. Se perdió la conexión al equipo
durante la repetición amplia: no se cuenta como resultado verde.

## Fase estructural: dónde sirve cambiar el modelo o el renderizador

Se usó Contorno congelado. En dos aperturas por backend, comprobando la
API activa de Qt y manteniendo la interfaz normal, D3D11 quedó en
166–168 MiB privados en vacío y 247–251 MiB con 504 pistas. D3D12 dio
230–232 y 364–368 MiB; OpenGL, 236–244 y 322–324 MiB respectivamente.
No se eligió otro backend ni se cambió la configuración del equipo.

En un banco descartable, mismo ListView, tres columnas y la misma colección
completa en ambas variantes, se comparó la proyección QVariant densa con
un QAbstractListModel que mantiene un único QJsonArray y materializa roles
de las filas pedidas. Dos pares alternados por tamaño; se comprobó que la
última fila quedaba visible de verdad (no solo que cambiara el índice):

| Filas | QVariant privado | Modelo compacto privado | Salto a la última fila |
|---:|---:|---:|---:|
| 504 | 89,9–90,3 MiB | 85,9–87,1 MiB | 6–9 → 7–9 ms |
| 5.040 | 143,1–143,7 MiB | 98,8–99,0 MiB | 3–4 → 2–3 ms |
| 25.000 | 364,1–365,3 MiB | 156,6–156,9 MiB | 2–3 → 3–8 ms |

Son cifras del banco, no del producto completo. Es una base medible para
migrar colecciones grandes a roles compartidos; no arregla el gasto en
vacío y no debe añadirse como un segundo modelo más al snapshot actual.
La ruta de producción necesitaría conservar búsquedas, orden y filtros,
mutaciones de catálogo, letras, cambios del índice y el estado de cola
utilizando la misma fuente de datos. No se alteró esa ruta en este piloto.

Descargar Reproduciendo después de cerrar la animación ahorró solo
~2,6 MiB privados en una prueba con 504 pistas; subió el residente y la
reapertura completó la misma transición en 473–476 ms con/sin retención.
No aporta lo suficiente para complicar la conservación de estado.


## CPU del desplazamiento y pilotos de la escena

Banco nativo con el shell y filas reales de Canciones, 504 pistas locales
sintéticas, D3D11, perfiles aislados y la misma rueda a 100% del tamaño
comparado. Se recorrieron 5.760 px y se volvió al origen. El porcentaje
es tiempo de CPU del proceso dividido por tiempo de pared y medido sobre
**un hilo lógico**, no porcentaje total del equipo.

- Dos pares: bajada **54–64% → 20–21%** y regreso **38–40% → 12–14%**.
  Un tercer par con la limpieza del menú de fila dio 47→19% y 33→15%.
- En la pasada de latencia, los 40 gestos de cada dirección obtuvieron
  una presentación con movimiento. P90 rueda→primer cuadro con cambio:
  **24→21 ms** al bajar, **23→21 ms** al volver; máximos 29→23 y 54→54 ms.
  La CPU de esa pasada fue 48→17% y 36→13%. Se presentaron menos cuadros
  durante el desplazamiento (256→215 y 235→203); también disminuyeron
  las notificaciones de posición, sin cambio de distancia. No se
  iguala un conteo de presentaciones a una medida de fluidez perceptual.
- El cambio está únicamente en Canciones. El pool retira el menú y el
  selector de lista de la identidad anterior y no deja el foco en la fila
  retirada. Se verificó con el archivo exacto de producción que al reciclar
  una fila el menú viejo se cierra y el clic usa el nuevo ID, además de
  virtualización y restauración del punto de navegación (5 comprobaciones
  con el setup y cierre, sin fallos).
- No se cambió el reloj de Sinestesia: 42 y 46 ms despertaron menos veces,
  pero redujeron aproximadamente 15–20% las actualizaciones de la
  escena y la mejora de CPU no fue consistente. Las pruebas de pausa
  produjeron cero cuadros nuevos; no se cambiaron shaders ni efectos.
- La modificación de Canciones queda separada en fuente y pruebas.
  No se ha preparado un segundo ejecutable integrado sobre este checkout:
  había otros cambios de búsqueda y catálogo en Store ausentes del
  ejecutable congelado utilizado como control.


## Desliz: Contorno con las filas recicladas de Canciones

QA local, no instalador. Se validó un re-enlace de control con los objetos y
bibliotecas congelados de Contorno: todas las secciones PE excepto la
tabla de exportaciones (nombre de salida) resultaron idénticas al
ejecutable de referencia. Se regeneraron únicamente el recurso QML
(copia congelada de todos los componentes salvo TracksView) y el AOT
de TracksView. No se compiló ni tocó la búsqueda concurrente.
El lanzador de Windows-QA-Desliz usa un perfil separado y comparte el
runtime Qt de Estrofa, igual que Contorno. La copia exacta pasó el arranque
D3D11, importación de dos WAV locales, restauración compacta y fin de
pista por WASAPI con PCM silencioso de 44,1 kHz. Los resultados de scroll
arriba corresponden al banco nativo; no son porcentajes globales del
ejecutable ni una mejora general de reproducción o memoria.
SHA-256: C4DA39D3C8C4BAA059D10C9ED1AC271F7D618EC70DDF89D6A12CA81DEFDE5572.

### Scroll con señal activa: control, pool y corrección fraccionaria

Banco D3D11 en escritorio de prueba, 504 pistas, 1536×864 lógico; compilado
de pruebas congelado y componentes de producción copiados. Audio sin salida,
con niveles sintéticos. En una pasada por variante, 32 gestos de rueda por
serie. Los huecos entre cuadros pueden incluir pausas del guion, y −30 es
ángulo fraccionario sintético, no un touchpad ni un segundo monitor real.

Control / Desliz: rueda −120, 2304 px en ambos, 100/80 cuadros con movimiento
y p95 de primer cuadro 27/32 ms. Ángulo −30, 234/257 px y 25/32 ventanas con
respuesta cada uno. Piloto sin pool y con la misma curva para ángulo
fraccionario sin píxeles/fase: 576 px (4 × 144), 30/32 ventanas y p95 de
intervalo 51 ms. La CPU subió frente a Desliz en scroll normal; no se
presenta como ahorro de CPU o como arreglar todo el lag. La ruta por píxeles,
fases, modificadores y eje horizontal no se cambió en el piloto.
Se intentó empaquetarlo desde Contorno, pero el enlace de control no reprodujo
las secciones PE: la biblioteca Release Rust del workspace fue reemplazada
por la compilación concurrente y la copia antigua no está en deps. No se
omitió esa comprobación ni se publicó una variante mezclada con otra base.
Los resultados están en target/qa-optimization/cpu-scroll-ux-*.log.

### Geometría de Letras y umbral del refactor

Misma escena de QA, 504 pistas/LRC, niveles no nulos, D3D11, sin salida de
audio. Un par 960×620 / 1536×864: Letras activa, 309 / 341 MiB privados,
296 / 295 cuadros en unos 4,8 s y 1,33 / 1,41% de CPU de los 12 hilos
lógicos. En pausa, 276 / 294 MiB, cero / un cuadro. Cambiaron a la vez
geometría y layout; esto no es atribución exacta de MB a texturas ni prueba
con dos pantallas físicas. No se redujo resolución ni se modificó código.

Decisión: no sustituir D3D11 por D3D12/OpenGL (ya medidos peor). El modelo por
roles sirve a escala pero no alcanza por sí solo 100 MiB en vacío. Siguiente
spike útil si se coordina la base: comparar la escena de Letras actual con
un compositor QSG que agrupe texturas de versos y aplique la máscara al
componer, sin cambiar radios, tipografía o cadencia. Misma señal, LRC,
tamaños y DPR, medir RAM privada/residente, memoria de superficies,
p95/p99 de cuadros y de entrada, capturas alineadas y lectores accesibles.
Promover solo si es material (al menos 25 MiB y/o 20% de tiempo de render
en la escena completa) sin degradación. No presupone cerrar la brecha en
vacío: Qt/D3D11 mínimo rondó 81 MiB y Contorno 166–168, de modo que el
shell completo tendría que ahorrar unos 67 MiB para llegar a 100.

### Atlas descartable: no pasa la barrera visual o de memoria

Microbanco D3D11, 960×620 (captura 1200×775), siete versos inactivos con
MultiEffect independiente frente a una textura compartida de 700×512 y un
shader de radio por altura, más verso activo separado y nítido. No usa
audio ni datos reales ni pretende sustituir la prueba integrada de 504
pistas. 3 comprobaciones por variante. Pausa estática con cero cuadros;
p95 de movimiento 33→32 ms y máximo 53→33, pero 175→274 cuadros: no son
comparables como una aceleración por cuadro. RAM privada del banco
vacío 102,5→107,1 MiB, con versos en movimiento 116,4→113,5 MiB; una
pasada, no atribución causal ni ahorro material. Proxy de texturas base
7×700×64 vs 700×512 = +14,3% de píxeles para atlas sin contar los
temporales internos de Qt y padding; no es medición de VRAM. El recorte
del verso activo no mostró diferencias RGB mayores que 8/255, pero
el recorte de versos inactivos sí en el 30,03% de los píxeles:
el perfil de blur no es equivalente. Se descarta la variante. Capturas
y logs en target/qa-optimization; ningún cambio de producto.

### Reloj de Letras acotado al transporte confirmado

El puente emite progreso aproximadamente cada 100 ms. Si deja de avanzar
mientras playing sigue true, Letras extrapola como máximo 200 ms sobre la
última posición recibida y el temporizador se apaga al llegar a ese límite.
Al llegar progreso válido se retoma el seguimiento; los seeks explícitos
siguen ajustándose al instante. No cambian marcas, blur, curva de movimiento
ni audio. Las pruebas de verse glide simulan muestras cada 100 ms, no
una reproducción ficticia que sigue indefinidamente sin transporte.

Fixture: posición de audio fija en 100 ms. Antes el indicador avanzó
1158→1362 ms y activó el tercer verso; después 300→300 ms y conservó el
primero. 13/13 SyncedLyrics y 9/9 LyricDepth en D3D11 (blur/apertura,
seguimiento y hitboxes incluidos). No es medición de CPU total o RAM.
QA Windows-QA-Reloj, perfil separado, usa runtime de Windows-QA-Actual.
Lanzador demo nativo exacto: 2 pistas sintéticas y restauración compacta.
SHA-256 3FDCBADB52DAAF83ADE74EA7536E1A51A59AAFF794E8F7C46FDD59E19DAC3936.
No se validó otra suite completa ni un teaser: para un futuro material
promocional se necesita música con permiso y captura sincronizada real.

### QA Esquinas: controles de ventana, Ajustes, Fuentes y guía

Caption de vidrio (sin barra nueva): tres controles de 46×44 px lógicos,
hasta el borde de la ventana, iconos 14 px, foco/hover local. Atrás existe
solo en rutas con retorno y no dispara Salir. Limpiar queda en el contenido
de búsqueda. Sidebar deja espacio a Atrás cuando está presente. Maximizar
mantiene el área de trabajo, no fullscreen; se pide a DWM quitar borde y
radio solo en maximizado y restaurar el valor normal al salir de ese estado.
Prueba con ventana QA nativa a 120 DPI: maximizar/restaurar/minimizar, cerrar
en el último píxel superior derecho; rectángulo 1920×1020 coincide con el
área de trabajo física. DWM confirmó radio 2→1→2; la consulta de color
devuelve E_INVALIDARG en ese entorno, no equivale a una captura pixel a pixel.

Ajustes incuba el primer panel del shell, conserva animación, y valida foco
diferido contra ventana, destino y panel Ready. En un banco D3D11 emparejado
de seis aperturas (una fría): tiempo de retorno del comando frío 13→1 ms,
primer contenido frío 242→242 ms. Fuentes crea sus tarjetas/filas solo en
la pestaña visible, no pierde borradores del formulario ni dispara consultas
adicionales. Mediana abrir Fuentes 24→14,5 ms del mismo banco pequeño, no
afirmación de CPU/RAM. Guía permite elegir capítulos desde un menú sin
pasar por todo el recorrido; probada entrada a Plugins desde ese menú.

QA Windows-QA-Esquinas: depende del runtime Windows-QA-Actual, preservar
ambas carpetas. SHA-256 0B76403F02017BFF4DB30B3F6A2D6D71D8827D82F49860B296977656F69915EB.
Gate focal 32 pases (4 rutas/chrome/guía, 13 Ajustes, 12 onboarding/Fuentes,
3 búsqueda); lanzador compacto nativo exacto y 2 WAV locales sintéticos.
No hay suite completa ni clasificación estable pública en esta ronda.

### Primer contenido de Ajustes: atribución sin recortar el diseño

Banco con Main y Ajustes en copias QML y el mismo runner D3D11,
arranques independientes alternados. Inicio del comando → primer cuadro
con Apariencia real visible (no mensaje de carga). Control mediana 274 ms
(n=3, 240–338); construir el panel inicial en la incubación del shell:
345 ms (231–351). Navegación se presenta antes (19–33 ms); el coste está al
construir/pintar contenido, no al cambiar la ruta. Descartado.

Diagnóstico independiente: en una sola pasada sin la lente, 245 ms;
sin construir el bloque de colores, reservando su geometría en el banco,
148 ms. Esa omisión no se aplicó al producto ni demuestra equivalencia
visual. Control con la clase SettingsColors copiada: 245/253/287 ms;
reemplazar dos Loader mutuamente excluyentes por uno, con misma composición:
242/262/361 ms (mediana 253→262). Se descarta; no hay compilación ni cambios
de producto. Evidencia en target/qa-optimization/settings-incubation.
Siguiente corte concreto: medir portadas y surcos estáticos repetidos del
bloque de colores por separado, antes de decidir si una textura compartida
puede conservar los píxeles a DPR 1/1.25/1.5 y las mismas transformaciones.
