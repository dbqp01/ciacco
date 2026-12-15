# La bienvenida de Ciacco en Windows

La primera escucha empieza con **«¿A qué suena el violeta?»**. El disco gira y la frase se ilumina con *La luz aprende a cantar*, de Lía Nácar. La canción, la portada y los tiempos son de ejemplo. **La muestra es silenciosa:** no reproduce audio, no usa el micrófono, no lee una pista de tu biblioteca ni cambia la cola.

Pulsa el disco para pausar o reanudar. La muestra termina sola y se detiene si la ventana pierde el foco. Con movimiento reducido, modo Lite o contraste alto no arranca la animación: cada toque avanza una palabra.

## Entrar por donde quieras

- **Comenzar** sigue una misma canción desde la carpeta hasta el resumen. La barra horizontal aparece después de empezar y muestra cinco capítulos: Biblioteca, Audio, Apariencia, Letras y Conexiones. Los ejemplos de cada capítulo quedan a la vista como controles de su escena. Conexiones abre en una vista general; Discord queda visible junto a los demás ejemplos. Pulsa un capítulo, usa Atrás/Siguiente, o arrastra la franja de progreso sin tocar el scroll ni los controles de la escena. Con movimiento reducido, el cambio es inmediato. Ciacco no avanza de pantalla por su cuenta.
- **Añadir mi música** abre directamente Biblioteca. Es la ruta corta. Aquí puedes revisar las consultas en línea y la escritura de `.lrc` antes de elegir una carpeta.
- **Ajustar a mano** lleva a los controles reales de las seis secciones. Los cambios manuales se guardan al elegirlos.
- **Configurar con mi agente** permite revisar una propuesta visual de un asistente externo. No requiere vincular cuentas ni arrancar el servicio de agente de Ciacco. También está disponible en el resumen.
- **Entrar sin configurar** o **Saltar guía** cierra el recorrido. Para repetirlo: **Ajustes → Conexiones y Sistema → Acerca de → Ver el recorrido de bienvenida**. Vuelves a la portada con tus preferencias actuales.

## La canción de principio a fin

| Paradas | Qué se puede probar | Qué cambia de verdad |
| --- | --- | --- |
| Biblioteca | Una portada sale de su carpeta, se indexa y vuelve a quedar sin vincular. | Solo si eliges una carpeta real, Ciacco empieza a indexar su contenido. No mueve ni copia la música y la guía no lanza el análisis de audio. |
| Salida, Ecualizador, Volumen, Fundido, Audio avanzado | Prueba una salida ficticia, mueve 1 kHz, compara el volumen entre pistas y álbumes, acerca dos ondas y explora AutoEQ, paramétrico y compresión. | El dispositivo y tu ecualizador no cambian. Hay botones separados para guardar ReplayGain, la duración del fundido o la opción Sin pausas. |
| Temas, Sinestesia, Intensidad | Compara Oscuro, Claro y Sistema en una miniatura. Repite un pulso de 3,4 s en Sinestesia, Lava o Rorschach. | Cada botón de uso aplica solo esa preferencia. Estilo e intensidad se guardan por separado. La muestra usa el visualizador de Ciacco con una señal sintética, sin analizar una canción. |
| Letras, Alinear, Transcribir, Corregir | Compara marcas de línea, de palabra y estimadas. Prueba cómo se ajustaría la palabra «luz» a la voz. | Elegir motor guarda la preferencia, no lo descarga ni lo ejecuta. La corrección de ejemplo no escribe un archivo. |
| Plugins | Compara los permisos de Internet Radio, la señal activa y el caso sin red. Tu pista local sigue disponible. | No instala ni activa nada. La gestión real se abre desde Fuentes en el resumen. |
| Discord, Windows, Red local, Artistas, Versiones | Prueba los estados que verían tus amigos, cambia de pista desde los controles de Windows, ensaya el envío al móvil y compara una identidad o versión confirmada con otra incierta. | La demostración no publica actividad, controla dispositivos, abre servidores, empareja, consulta cuentas ni descarga archivos. |

**Resumen** muestra los ajustes guardados, no todas las pruebas que tocaste. Pulsa una fila para editarla y volver. Retroceder durante esta visita conserva tus elecciones de ejemplo. Al cerrar la bienvenida se descartan las pruebas, no los cambios que guardaste. Puedes entrar al reproductor mientras se escanea tu carpeta.

Con teclado, **Tab** y **Mayús+Tab** recorren los controles. **Intro** o **Espacio** los activan. Las flechas cambian de parada en la visita o ajustan el control deslizante que tenga el foco. **Esc** sale de la prueba, retrocede en los ajustes o cierra la bienvenida desde la portada.

### Qué significa cada ejemplo de letra

Una letra con marcas en un archivo compatible, como `.lrc` o `.ttml`, puede seguir la reproducción sin un modelo. Si la búsqueda en línea está activa, Ciacco también puede consultar LRCLIB. Los tiempos estimados no equivalen a marcas reales de cada palabra.

| Punto de partida | Ruta | Pesos predeterminados aproximados |
| --- | --- | --- |
| Texto sin tiempos | **Lite** alinea la letra de referencia con la voz. Su alineador está orientado al español. | 355 MB |
| Audio sin letra | **Turbo** separa la voz, transcribe con Whisper cuantizado y alinea el borrador. | 1,30 GB |
| Audio sin letra, con GPU compatible | **Studio** usa la variante grande de Whisper. Requiere CUDA y al menos 5 GiB de memoria de vídeo. | 3,52 GB |
| Selección automática | **Smart** decide según el texto, el equipo y los motores disponibles. | Depende de la ruta |

Estas cifras son pesos de los modelos, no el espacio total del motor ni la memoria de vídeo que consumirá. No hay un tiempo garantizado de procesamiento. El **editor Studio** sirve para corregir marcas y es distinto del **modelo Studio**.

## Propuesta visual de un agente

1. Pulsa **Copiar petición** y entrégala a tu agente. No se envían datos desde Ciacco. **Usar ejemplo** permite probar sin ningún servicio.
2. Pega solo el JSON y pulsa **Revisar plan**. Esta acción no cambia ningún ajuste.
3. Comprueba el antes y el después. Pulsa **Aplicar plan** en la propia comparación o **Cancelar**. Si cambias el texto o se modifica una preferencia revisada, debes revisar otra vez.

```json
{"version":1,"theme":"dark","bloomStyle":"lava","bloomIntensity":"subtle"}
```

El contrato admite un único objeto de hasta 1024 caracteres con `version` igual al número `1` y al menos una de estas opciones:

| Clave | Valores aceptados |
| --- | --- |
| `theme` | `"dark"`, `"light"`, `"system"` |
| `followAlbumCoverColor` | `true`, `false` |
| `bloomStyle` | `"bokeh"`, `"lava"`, `"rorschach"` |
| `bloomIntensity` | `"subtle"`, `"intense"`, `"off"` |
| `reducedMotion`, `liteMode` | Solo `true`. Un agente no puede quitar estas preferencias. |

Un campo no permitido, un duplicado, un escape, un valor inválido o una estructura anidada invalidan **todo** el plan. No permite rutas, cuentas, claves, extensiones, red, modelos, descargas ni permisos. No pegues secretos. La aplicación solo combina los campos aprobados con la configuración actual; no importa el texto como archivo de ajustes.

El recorrido muestra los valores actuales de los servicios en línea. Revisar o aceptar una propuesta visual no los modifica ni convierte el reproductor en un modo sin conexión.

El valor persistido `"bokeh"` corresponde al nombre visible **Sinestesia**. Cambiar la etiqueta no requiere migrar las preferencias existentes.

## Pruebas

Con el entorno Qt de la compilación, desde la raíz del repositorio:

```powershell
ciacco_ui_tests -input desktop/tests/quick/tst_onboarding.qml
ciacco_ui_tests -input desktop/tests/quick/tst_onboarding_workshop.qml
```

La primera suite cubre la ruta rápida con una carpeta de prueba, navegación manual, foco, muestras sin audio, accesibilidad, fuentes opcionales y aceptación o rechazo del plan de agente. La segunda recorre el mapa completo, avanza y retrocede con cambios, verifica el arranque visual, la pausa, el salto y la persistencia solo mediante acciones explícitas. Ambas usan el perfil temporal del ejecutor. Ninguna requiere una cuenta externa.
