# La bienvenida de Ciacco en Windows

Ciacco se abre con una pregunta: **«¿A qué suena el violeta?»**. Al pulsar el disco, sus surcos y una frase original siguen el mismo ritmo. No hace falta elegir una carpeta para probarlo. La muestra es visual y silenciosa: no pone música, no usa el micrófono ni cambia la cola.

## Tres entradas y una salida

- **Añadir mi música** abre directamente Biblioteca. Revisa los interruptores de consulta en línea y de escritura de `.lrc` antes de elegir la carpeta. El escaneo indexa las canciones sin moverlas ni hacer otra copia. El recorrido no inicia el análisis de audio. Si no hay pistas al terminar, se abre Ajustes para poder añadirlas.
- **Guíame** permite probar cada cambio. Las decisiones manuales se guardan al tomarlas. En el resumen se puede volver a una sección y después regresar directamente al resumen.
- **Configurar con mi agente** permite pedir a un asistente externo una propuesta visual y revisarla aquí. No requiere vincular cuentas ni arrancar el servicio de agente de Ciacco. El mismo acceso está disponible en el resumen.
- **Entrar sin configurar** o **Salir de la guía** cierra el recorrido sin borrar lo elegido. Para volver a abrirlo: **Ajustes → Conexiones y Sistema → Acerca de → Ver el recorrido de bienvenida**. Se empieza en la portada con los ajustes actuales.

## Qué puedes probar

| Etapa | Experiencia |
| --- | --- |
| Sinestesia | Elige el estilo, la intensidad, el tema y un color fijo o el de la carátula. La muestra usa pulsos sintéticos. Con movimiento reducido o modo Lite, cada toque avanza una palabra. |
| Biblioteca | Decide si quieres consultas de artista y letra en línea y si permites guardar letras junto al audio. Elige, quita o vuelve a escanear carpetas. Quitar una carpeta de la biblioteca no borra sus canciones. |
| Audio | La onda muestra qué pasa al unir pistas o al ajustar el fundido. La compensación de volumen es independiente. |
| Letras | Usa el visor real con una frase de ejemplo, toca un verso o arrastra el indicador. Estimar tiempos a partir de líneas no equivale a recibir tiempos por palabra. |
| Sincronización | Conoce las alternativas locales disponibles según el equipo. Elegir un motor no lo descarga. El editor de tiempos y el modelo Studio son cosas distintas. |
| Fuentes | Revisa Internet Radio y las actualizaciones. Avanzar no instala complementos ni activa la sincronización entre dispositivos. |
| Resumen | Repasa las seis secciones y entra en el reproductor. Puedes terminar mientras se escanea la biblioteca. |

Con teclado, usa **Tab** y **Mayús+Tab** para moverte dentro de la guía y **Intro** o **Espacio** para activar un control. **Esc** retrocede; desde la portada cierra la guía. Los controles de tiempo y de fundido usan las flechas para ajustar sus valores. El contraste alto elimina el baño de color y mantiene el texto en primer plano.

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

## Pruebas

La suite `desktop/tests/quick/tst_onboarding.qml` se ejecuta con `ciacco_ui_tests -input desktop/tests/quick/tst_onboarding.qml` y el entorno Qt de la compilación. Usa el perfil temporal del ejecutor, su pista de prueba y el selector real de carpetas. Cubre navegación y foco, muestra sin reproducción, accesibilidad, salida y repetición, carpeta sin análisis, fuentes opcionales y rechazo, revisión y aceptación del plan. No usa el perfil habitual ni necesita un agente o una cuenta externa.
