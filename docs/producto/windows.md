# Primeros pasos con Ciacco v5 en Windows

> Referencia histórica del escritorio Qt publicado en v5.0.1. El árbol actual usa el [shell Rust](../../crates/desktop-ui/README.md); estas acciones son objetivos de paridad, no una lista de funciones verificadas del shell actual. Consulta [aceptación](../verificacion/aceptacion.md).

Para instalar o usar el ZIP portable, consulta la [descarga publicada](../verificacion/distribucion.md#descarga-publicada). Para desarrollo, empieza por [compilar el escritorio Rust](../../crates/desktop-ui/README.md).
La instalación 4.6.2 usa otro cliente. v5 no importa automáticamente su biblioteca.

## Bienvenida

La muestra inicial es silenciosa. Usa datos de ejemplo y deja intactas la biblioteca y la cola. Pulsa el disco para pausar o seguir. Con movimiento reducido, modo Lite o contraste alto, cada toque avanza una palabra.

Elige **Comenzar** para seguir la guía o **Entrar sin configurar** para ir al reproductor. Puedes volver desde **Ajustes → Conexiones y Sistema → Acerca de → Ver el recorrido de bienvenida**.

## Escuchar una carpeta

1. Abre **Archivos locales → Añadir carpeta**. En una ventana estrecha, busca **Archivos** en la barra lateral. También puedes usar **Ajustes → Biblioteca y Letras → Añadir carpeta**.
2. Elige una carpeta de música. Ciacco indexa sus archivos en su ubicación original. En **Archivos locales**, entra en una subcarpeta y activa **Incluir subcarpetas** para ampliar la selección.
3. Abre **Canciones** o pulsa **Ctrl+K** y escribe el título. Selecciona una pista para reproducirla. En **Cola**, comprueba qué sonará después. **Esc** cierra la capa activa.
4. Para actualizar el índice, pulsa **Escanear cambios**. Si desconectaste un disco, reconéctalo y comprueba que la carpeta esté disponible antes de repetir el escaneo.

En [**Canciones**](../screenshots/v5-canciones-compacto.png), usa **Buscar en estas canciones** para acotar la lista.
Cuando haya varios orígenes, **Origen: Todo** permite elegir uno. Si entraste
desde una carpeta, **Ver todas** quita ese filtro. **Reproducir** y
**Aleatorio** actúan sobre las canciones que se muestran. Para buscar fuera
de esa lista, usa **Ctrl+K** o **Explorar catálogo** si hay fuentes compatibles.

**Géneros** se basa en las etiquetas. Las pistas sin ese dato se agrupan en
**Sin género**. Si un archivo contiene literalmente ese nombre, se distingue
con el sufijo «(etiqueta)». [Ver el ejemplo en ventana compacta](../screenshots/v5-generos-compacto.png).

## Reconocer Inicio

En **Inicio** puedes volver a lo que escuchaste recientemente y explorar
sugerencias de tu biblioteca. Si aún no hay música, empieza por **Añadir carpeta**
o abre **Ver plugins**. El aviso «Conecta más música» se puede aplazar siete días
con **Ahora no**. Las [capturas anteriores](diseno.md#capturas-de-referencia)
muestran otra distribución.

## Buscar música

**Atajos en `main` (posteriores al instalador v5.0.1).** **Tab** y **Mayús+Tab** no recorren ni seleccionan controles de la ventana. **Espacio** pausa o reanuda cuando no estás escribiendo ni hay un panel que capture el teclado. **Ctrl+Izquierda** y **Ctrl+Derecha** cambian de pista.

Abre **Buscar** en la barra lateral o pulsa **Ctrl+K**. Prueba con un título,
una lista local o el nombre de un artista. Revisa el resultado principal y el
origen de cada coincidencia. Al volver de una ficha puedes retomar la búsqueda.

Cuando una fuente ofrece canciones de un artista, **Mostrar más canciones**
permite consultar la página siguiente. Si solo ofrece resultados parciales,
la lista puede faltar o estar incompleta. La búsqueda de una fuente no importa
su catálogo a tu biblioteca. En **Artistas** puedes ver la biblioteca local y el catálogo que aporta una fuente compatible. Si aparece **Cargar perfil**, revisa el candidato: un nombre parecido no garantiza que sea el mismo artista.

### Leer la biografía de un artista

En **Artistas**, debajo de las acciones, verás una **Biografía** con su atribución
o una **Descripción de la fuente** con el nombre del plugin. Si el texto ocupa
más de tres líneas, **Leer más** lo expande en el mismo lugar y **Leer menos**
recupera el resumen. **Ver ficha** abre los datos y créditos del artista.
Si no hay texto verificado, la biblioteca sigue disponible sin ese bloque.

## Qué puede hacer Ciacco por su cuenta

En [**Ajustes**](../screenshots/v5-ajustes-compacto.png), escribe «permiso», «ecualizador», «flotante» o «actualizacion»
en **Buscar en ajustes**. Usa la flecha hacia abajo para elegir un resultado y
Enter para abrir su sección. La búsqueda admite palabras sin tildes. Abrir la
sección deja intactas las preferencias. **Esc** limpia la búsqueda.

| Preferencia | Dónde está | Efecto |
|---|---|---|
| Detectar cambios automáticamente | Ajustes → Biblioteca y Letras | Desactivada inicialmente. Vigila carpetas compatibles en Windows y recuerda la elección. Si una ubicación falla, sigue disponible el escaneo manual. |
| Analizar pistas automáticamente | Ajustes → Biblioteca y Letras | Desactivada inicialmente. Permite análisis de audio tras la indexación. Puedes pedirlo manualmente con **Analizar pistas**. |
| Acceso a Internet | Ajustes → Conexiones y Sistema → Integraciones | Activado inicialmente. Apágalo para usar archivos, letras guardadas y motores ya preparados sin consultas externas. La red local se controla aparte. |
| Guardar junto al audio | Ajustes → Biblioteca y Letras | Permite escribir letras LRC junto al archivo en carpetas con permiso de escritura. Revisa el destino antes de aplicar una corrección. |

Si el modo ambiente está activo, cambia su nivel en **Ajustes → Audio → Nivel
ambiente**. El nivel normal se conserva por separado. Si no hay sonido, revisa
también la salida seleccionada y el estado de pausa.

## Letras y Studio

El asistente destaca una acción según la letra y el motor disponibles. Si
una tarea falla, revisa la causa antes de volver a intentarla. La opción
recomendada también se identifica en la descripción accesible.

- **Leer.** Abre **Letra** en la [vista de reproducción](../screenshots/v5-letras.png). Una letra local con tiempos puede seguir la pista sin instalar modelos. Pulsa un verso con marca de tiempo para saltar a ese punto.
- **Comparar.** Si falta la versión correcta, revisa las coincidencias de LRCLIB. Comprueba artista, duración y grabación antes de abrir una versión sincronizada en el editor.
- **Ajustar a mano.** Con una letra sincronizada, elige **Ajustar tiempos en Studio** o entra desde **Letras → Abrir Lyrics Studio**. Selecciona la línea, usa **Escuchar línea** y mueve las marcas. [Precisión](../screenshots/v5-studio-compacto.png) permite ajustes pequeños. Comprueba el resultado antes de **Aplicar cambios**.
- **Corregir con el motor.** Si hay tiempos por palabra y un motor disponible, **Corregir tiempos** vuelve a calcular las marcas conservando la letra.
- **Conservar una copia.** Usa **Exportar copia** y elige un nombre nuevo para el LRC. La exportación rechaza un destino existente. La lectura de TTML no implica exportación en ese formato.
- **Usar un motor.** Alinear coloca tiempos en un texto. Transcribir genera un borrador desde el audio. Revisa el tamaño y compatibilidad en **Letras** antes de descargar. El [selector de motores](#qué-significa-cada-ejemplo-de-letra) es independiente del editor manual.

### Qué significa cada ejemplo de letra

Una letra con marcas en un archivo compatible, como `.lrc` o `.ttml`, puede seguir la reproducción sin un modelo. Si la búsqueda en línea está activa, Ciacco también puede consultar LRCLIB. Los tiempos estimados no equivalen a marcas reales de cada palabra.

| Opción en Letras | Para qué sirve |
|---|---|
| **Lite** | Alinea una letra existente. Si falta texto, puede generar un borrador cuando se ha preparado el modelo compacto de voz y sus dependencias. |
| **Turbo** | Transcribe y alinea con Whisper configurable. La GPU es opcional. |
| **Studio** | Usa Large v3 y requiere NVIDIA con CUDA y al menos 5 GiB de memoria de vídeo. |
| **Smart** | Elige una ruta según la letra disponible, el equipo y los motores preparados. |

El [selector de Letras](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/LyricsAiView.qml) muestra el plan,
los modelos compatibles y el tamaño estimado. Las cifras del recorrido de
ejemplo pueden variar según la selección y los componentes ya descargados.
El **editor Studio** sirve para corregir marcas manualmente incluso sin instalar
el **modelo Studio**. El modo Lite de apariencia controla los efectos visuales.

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

## Fuentes y cuentas

En **Plugins → Servicios**, revisa **Instalados** y **Disponibles**. Pulsa
el nombre para ver la ficha, los permisos y los requisitos de cuenta. Usa
**Volver a Plugins** para regresar al inventario.

- **Instalar.** Pulsa **Ver más plugins** o **Actualizar catálogo** y elige **Revisar**. Comprueba quién proporciona el servicio y qué acceso necesita. Una fuente puede ofrecer búsquedas sin reproducir pistas.
- **Actualizar.** En la ficha de un plugin instalado comprueba su estado. Si aparece **Buscar actualización**, pulsa para consultar el catálogo. Cuando haya una versión compatible, usa **Actualizar a v…** o **Revisar actualización**. Lee las condiciones antes de aceptar. Cancelar la revisión deja la versión instalada.
- **Otros orígenes.** **Avanzado** permite gestionar catálogos e instalar un ZIP. Consulta los [requisitos de integridad](../integraciones/plugins.md#catálogo-de-repositorios) antes de añadir un origen.

Para consultar una cuenta abre **Listas → Mis listas** o **Favoritas → Me
gusta de…**. Si ves una sola fuente, comprueba su estado y pulsa **Cargar**
para pedir la primera página. Si hay varias, selecciona la que quieres
consultar. **Cargar más** pide otra página. **Reintentar** conserva las
anteriores. Si falta acceso, usa **Ir a Plugins** o **Revisar acceso a Internet**.

Las listas privadas se muestran como resúmenes. En «Me gusta» puedes
reproducir una pista si la fuente lo permite. Consultar la cuenta deja
intactos los favoritos, las listas y la cola local.

## Qué ocurre con la cola

En el menú de una canción local, **Reproducir y reemplazar cola** cambia
la selección completa. **Añadir al final** conserva lo que suena y deja la
pista al final. Si la cola está vacía, puedes elegir **Reproducir solo esta pista**.

Al pulsar una fila local en Canciones, Buscar o Artistas, Ciacco puede continuar con pistas de tu biblioteca cuando termina la selección. Prioriza créditos coincidentes y canciones con corazón, y descarta las que marcaste con **No me gusta**. No consulta al plugin para crear esa continuación local. Si no quedan candidatas, la cola termina.

## Reproducir y guardar desde una fuente

Al elegir una pista remota en **Buscar**, Ciacco la prepara y la inserta
después de la actual. Conserva las demás filas de la cola. Al reproducir una
lista completa, espera a que esté lista la pista elegida para cambiar la cola.
Si falla la preparación, puedes seguir escuchando lo que ya sonaba.

Si la fuente ofrece **Descargar**, espera a que «Descargando…» cambie a
«Guardada». Pulsa el control de la copia guardada para mostrarla en la
carpeta. Si falla, vuelve a intentarlo desde la misma fila.

Si la cola remota crece mientras escuchas, revisa las filas que se añadieron
al final. La [radio de la fuente](../integraciones/plugins.md#continuidad-de-la-cola-remota)
puede anticipar recomendaciones cuando quedan pocas pistas del mismo origen.
Las pistas añadidas por ti tienen prioridad sobre las recomendaciones pendientes.
Si empezaste con una sola pista remota, la radio puede continuar incluso con
**Repetir todo**. Las recomendaciones no se guardan como favoritas.

### Listas y reacciones de invitado

Pulsa **Guardar en lista** y elige una lista local o escribe un nombre en **Nueva lista** y pulsa **Crear y guardar**. Ciacco guarda una referencia a la pista sin descargar el audio ni vincular una cuenta. Para volver a escucharla necesitas que la fuente siga disponible. Las fuentes de solo sesión no permiten guardar referencias ni reacciones.

En **En reproducción**, el corazón es **Me gusta** y el círculo con un menos es **No me gusta**. En las canciones de un álbum local también puedes marcar **No me gusta** desde su menú. En la ficha de un artista, **No me gusta** excluye sus créditos de las futuras adiciones automáticas de esa fuente. Pulsa de nuevo para deshacerlo.

Si marcas la pista que está sonando, Ciacco salta al siguiente tema sin cambiar el orden programado. Si no queda otro tema, se detiene. Rechazar una pista en pausa o desde otra fila no interrumpe la música. El veto incluye las copias identificadas de esa grabación, no todo el artista ni todo el género.

Inicio no usa las canciones locales rechazadas como base para sugerir álbumes. Tampoco sugiere álbumes de un artista local marcado. Ciacco guarda estas preferencias en este dispositivo. No borra descargas, listas ni favoritos locales; tampoco cambia lo que ya programaste ni impide reproducir un resultado a propósito. No escribe nada en la cuenta de YouTube. Para las recomendaciones remotas, los proveedores que solo envían nombres de artistas se comparan por crédito completo dentro de la misma fuente; no se aplica esa preferencia a artistas de otros orígenes.

## Antes de actualizar o informar de un problema

- Cierra Ciacco por completo, incluida la bandeja, antes de copiar el perfil. Conserva aparte la música, los LRC y las listas, que pueden vivir fuera de la [carpeta de datos](../desarrollo/arquitectura.md#persistencia).
- Si necesitas volver a otra compilación, conserva una copia anterior del perfil. Una base más nueva puede ser incompatible.
- Indica el commit o versión, tamaño de ventana, escala, acción, resultado esperado y resultado observado. Usa un ejemplo sintético. Omite rutas personales, credenciales, archivos de sesión y enlaces privados.
