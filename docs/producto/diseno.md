# Dirección visual de Ciacco para Windows

Las capturas y límites de Qt son referencias históricas del diseño. El renderer vigente es [Rust](../../crates/desktop-ui/README.md). Para un cambio visual usa el smoke vigente y registra evidencia de la revisión actual; no interpretes las pruebas Qt como gates del renderer Rust.

**La portada aporta el color. La canción marca el ritmo. La palabra que se está
cantando debe poder leerse en todo momento.** Al explorar, manda la colección.
Al escuchar, la portada y el verso. Al corregir, la marca que se mueve y el
efecto concreto de guardar.

## Qué conservar de 4.6.2

| Referencia visual | Conservar | Adaptar en v5 |
|---|---|---|
| [Inicio](../screenshots/ciacco-home.webp) | Navegación lateral estable, saludo y música reciente. | Una acción principal según la colección y la conexión. Mantener visibles los accesos a fuentes compatibles al añadir música local. |
| [En reproducción](../screenshots/ciacco-now-playing.webp) | Portada y letra forman una escena continua. | El verso activo sigue nítido. La luz reacciona al sonido y se aquieta en pausa. |
| [Ecualizador](../screenshots/ciacco-equalizer.webp) | Curva y controles se leen juntos. | Mostrar el valor y el nivel al que se aplica, por salida o por pista. |
| [Ajustes](../screenshots/ciacco-settings.webp) | Grupos claros y texto de ayuda junto al control. | Separar conexión, cuenta, vigilancia, análisis y descarga. Mostrar qué quedó guardado si algo falla. |

Las imágenes enlazadas son de la referencia Tauri. Para comparar la implementación
Qt actual genera el recorrido [M4](../verificacion-v5.md#m4--smoke-visual-y-recorrido-con-capturas)
con los mismos datos en ambos tamaños.

## Capturas de referencia

Estas capturas muestran Windows en `32873af6`. Inicio, Buscar y Plugins cambiaron después. Consulta la [guía de uso](windows.md) para los controles actuales. El [recorrido M4](../verificacion-v5.md#m4--smoke-visual-y-recorrido-con-capturas)
usa diez FLAC silenciosos con marcas LRC y se repite con una
[portada de prueba](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#repetir-con-una-portada-de-prueba).
El inventario de Plugins procede de [una prueba con conectores simulados](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#capturas-de-una-vista-durante-las-pruebas).
Los nombres de sus servicios son datos del ensayo. Consulta el
[registro de evidencia](../verificacion/resultados.md#evidencia-del-19-de-diciembre-de-2026)
para distinguir composición, interacción y pruebas pendientes.

| Inicio · 1536 × 864 · oscuro | Inicio · 960 × 620 · claro y con movimiento reducido |
|---|---|
| ![Inicio amplio con la pista actual, la letra, los artistas y las secciones de la biblioteca.](../screenshots/v5-inicio.png) | ![Inicio compacto con la misma pista, accesos breves, progreso y transporte inferior.](../screenshots/v5-inicio-claro-compacto.png) |
| La vista amplia admite información lateral. La canción en curso sigue siendo lo primero que se puede retomar. | En compacto se acortan los nombres de la barra y se retira la columna lateral. El título, la posición y la pausa siguen al alcance. |

![Vista de reproducción con portada naranja y violeta, fondo oscuro, transporte a la izquierda y primera marca resaltada en la letra.](../screenshots/v5-letras.png)

**Escucha · 1536 × 864.** El bloque de transporte permanece junto a la portada.
La letra tiene su propio ancho de lectura sin una tarjeta que divida el fondo.
Compara [el mismo instante sin portada](../screenshots/v5-letras-sin-portada.png).
La paleta y la ilustración cambian. El verso, la posición del transporte y la
jerarquía del título se conservan.

| Colección · 960 × 620 | Edición · 960 × 620 |
|---|---|
| ![Géneros con el grupo Sin género, un álbum y diez pistas de prueba.](../screenshots/v5-generos-compacto.png) | ![Studio compacto con selector de versos, posición, ajuste de precisión y exportación de copia.](../screenshots/v5-studio-compacto.png) |
| Conserva la relación género → álbum → canción. El elemento seleccionado se identifica aunque falte la carátula. | La línea elegida queda junto a sus tiempos. «Exportar copia» y «Aplicar cambios» deben distinguirse antes de pulsar. |

| Plugins · 960 × 620 | Ajustes · 960 × 620 |
|---|---|
| ![Servicios de prueba en dos columnas, con nombre, estado, acción y controles de página.](../screenshots/v5-plugins-compacto.png) | ![Ajustes de Apariencia con buscador, selector de tema, paleta y controles para usar el color del álbum.](../screenshots/v5-ajustes-compacto.png) |
| Cada nombre conserva su estado y una acción. El resto se consulta en detalles. La paginación limita el alto del inventario. | La búsqueda queda al alcance al cambiar de sección. Una columna mantiene cada preferencia junto a su control. |

En [Canciones a 960 × 620](../screenshots/v5-canciones-compacto.png), el nombre
de la vista, el recuento y la búsqueda ocupan la cabecera. Las filas reservan
ancho al título y al artista. El transporte se mantiene en el borde inferior.

## Color, materiales y tipografía

- **Navegar y editar.** Usa fondo estable y tinta de alto contraste para filas, formularios y tiempos. Reserva el vidrio para separar planos superpuestos, por ejemplo el transporte y la cola. Evita una sombra o desenfoque independiente por fila.
- **Escuchar.** La portada tiñe el ambiente. Mantén la última paleta válida mientras llega la siguiente. Una pista sin arte tiene un fondo de reserva. Al pasar rápidamente de A a B y volver a A, descarta el resultado tardío de B.
- **Leer.** Usa la familia de texto del tema para listas y controles, la de títulos para jerarquía, la editorial como acento y la monoespaciada cuando las cifras deban alinearse. El título completo y sus créditos deben seguir accesibles si la vista los abrevia.
- **Distinguir.** El estado seleccionado, el foco de teclado y el paso del puntero necesitan señales diferentes. Acompaña color con forma, icono o texto. Comprueba el contraste sobre el fondo compuesto, incluida la portada más clara.
- **Mover.** El clic actúa al instante. La transición sigue a la acción y se puede interrumpir. Al cerrar una capa, devuelve el foco al disparador. En movimiento reducido, conserva el significado con texto y forma. En pausa o minimizado, detén la actividad decorativa.

Consulta los [valores del tema](#interfaz-nativa) y las [metas de contraste](#color-y-contraste) antes de introducir otro componente.

## Revisión por pantalla

| Superficie | Prueba concreta | Señal de regresión |
|---|---|---|
| Bienvenida e Inicio | Entrar sin carpeta, con una colección y sin Internet. Volver tras reproducir una pista. | Un ejemplo se confunde con un cambio real, se exige una cuenta o una tarjeta tapa la acción principal. |
| Barra lateral y Buscar | Alternar ancho, comprobar que Tab y Mayús+Tab no cambian la selección, abrir Ctrl+K, escribir con IME, abrir un resultado y volver. | El foco cae en la página anterior, se pierde la consulta o escribir controla la reproducción. |
| Canciones y carpetas | Filtrar por origen, entrar desde una carpeta de nombre largo, buscar en la lista y volver a ver todas. | Se pierde la referencia a la carpeta, el catálogo empuja la lista fuera de la ventana o la barra inferior tapa la última fila. |
| Artistas, álbumes y géneros | Comparar créditos con signos y alfabetos distintos, un artista sin retrato, un álbum sin portada y una pista sin género. Abrir el detalle y volver. | Se funden identidades distintas, cambia una miniatura ya vista o «Sin género» oculta la etiqueta literal. |
| Plugins | Revisar Instalados y Disponibles en Servicios. Abrir permisos, cancelar una actualización y volver. Cambiar el ancho durante el recorrido. | Se duplica un servicio, se conserva un consentimiento cancelado o el foco se pierde al volver. |
| Cuentas | Abrir con una sola fuente, denegar acceso y hacer fallar la segunda página. | Se lee la cuenta antes de solicitarlo, se mezclan listas privadas y locales o desaparece la página anterior al reintentar. |
| Transporte, cola y flotante | Distinguir «Añadir al final» de «Reproducir y reemplazar cola». Mover la segunda A de A–B–A, activar Ambiente y volver del flotante. | El nombre accesible oculta el efecto sobre la cola, se cambia de ocurrencia o el volumen modifica otro modo. |
| Letra y Sinestesia | Comparar dos líneas largas, un silencio, salto de verso, pausa y reanudación. | El verso activo se desenfoca, se fuerza una palabra durante el silencio o el brillo tapa la lectura. |
| Studio | Distinguir el ajuste manual de la corrección automática. Pulsar Precisión al primer intento, cancelar y exportar a una ruta ocupada. | El control no indica qué cambiará, el primer clic se pierde o un error descarta el borrador. |
| Ajustes y EQ | Buscar «permiso» y «ecualizador» por teclado. Abrir una sección, maximizar, volver a compacto y comprobar los valores. | Buscar modifica una preferencia, la descripción queda lejos del control o la curva oculta sus valores. |

## Cómo aprobar un cambio visual

1. Compara antes y después con la misma pista sintética, portada, posición y escala. Registra vista, commit, backend y diferencia intencional.
2. Revisa **1536 × 864** y **960 × 620** lógicos, tema claro y oscuro, teclado y movimiento reducido. Para cambios de geometría prueba también las escalas y pantallas de [M4](https://github.com/dbqp01/ciacco/blob/473bc137/docs/verificacion-v5.md#verificación-manual-que-el-smoke-no-sustituye).
3. Comprueba en la ventana nativa el primer clic, la última fila, el cierre con Esc y la vuelta tras minimizar. Valida D3D11 y software por separado. Una imagen estática sirve para revisar composición. El movimiento, la respuesta y el sonido exigen recorridos.
4. Si cambió un efecto, repite la [medición en Release](../../bench/README.md) con él activo. Anota el coste y cualquier pérdida de legibilidad. No atribuyas al producto el ahorro de una variante con el efecto apagado.

## Interfaz nativa

En Windows, [Theme.qml](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/Theme.qml) centraliza los valores. Usa
las propiedades en los componentes para que un cambio de tema se propague.

| Uso | Referencia del tema |
|---|---|
| Texto, títulos, detalle editorial, cifras | `font`, `display`, `editorial`, `mono` |
| Radios de menor a mayor | `radiusSm`, `radiusMd`, `radiusLg`, `radiusXl`, hoy 8, 12, 16 y 20 píxeles lógicos. `coverRadius` vale 12. |
| Respuesta, transición breve, media y larga | `durPress`, `durFast`, `durMed`, `durSlow`, hoy 90, 150, 220 y 300 ms. Valen cero si `motion` está apagado. |
| Geometría de referencia | `titlebarHeight` 34, `sidebarWidth` 220, `footerHeight` 88 y `pagePadding` 30. Medir el espacio disponible en los diseños compactos. |

- Conserva el área sensible durante la animación. Prioriza opacidad y transformaciones que no recalculen la distribución en cada cuadro. Detén efectos decorativos sin ventana visible.
- Cubre reposo, puntero, pulsación, foco, selección, deshabilitado, carga, vacío, error y reintento. El contenido esencial debe poder usarse con movimiento reducido.
- Expón nombre, rol, valor y estado a Narrator. Comprueba orden del foco y retorno al cerrar. En Compose usa [Theme.kt](../../devices/app/src/main/java/io/ciacco/app/ui/theme/Theme.kt), semántica para TalkBack y objetivos táctiles de al menos 48 dp.

## Anchos que conviene probar

Mide el ancho disponible **dentro de la vista**, después de la barra lateral.
Comprueba ambos lados de cada cambio de distribución, además de los tamaños
del [recorrido de referencia](#capturas-de-referencia).

| Vista | Distribución implementada | Qué comprobar |
|---|---|---|
| [Ajustes](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/SettingsView.qml) | Por debajo de 720 disminuyen el margen y el tamaño del título. El contenido se centra hasta 1240. A partir de 1020 de **contenido** los grupos, salvo Apariencia, admiten dos columnas. | En ventana de 960, mantener una sola columna de secciones. Comprobar que el buscador lleva al control sin cambiar su valor. |
| [Servicios](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/SourcesView.qml) | El inventario se centra hasta 1240. Usa dos columnas si caben dos elementos de 349 y la separación adaptativa; la separación es 15 o 18 según el espacio disponible. La altura disponible determina las filas por página. | Al redimensionar o volver de los detalles, comprobar que el servicio seleccionado sigue visible y los controles de página responden al clic. Tab no debe recorrerlos. |
| [Canciones](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/views/TracksView.qml) | El filtro de origen aparece con varias opciones. La ruta y «Ver todas» ocupan el lugar de «Explorar catálogo» dentro de una carpeta. | El filtro activo y la primera canción se distinguen incluso con una ruta larga. La última fila queda por encima del transporte. |

Contrasta estos límites con las pruebas de [Ajustes](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_settings.qml),
[Servicios](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_sources.qml) y [Canciones](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_tracks.qml).
Los valores locales de una vista no son constantes globales del tema.

## Color y contraste

La [extracción de paleta](../../crates/ciacco-core/src/integrations/accent.rs)
proporciona el color de la portada. Qt resuelve la tinta para cada superficie.
Usa `accentText` sobre el acento y `accentInk` para texto de acento sobre
fondos neutros. Revisa `foregroundOn` y `surfaceOver` al combinar capas.
El anillo `focusRing` debe distinguirse también de la selección.

Objetivos de contraste del proyecto: **4,5:1** para texto normal y **3:1** para
texto grande, controles y contornos funcionales. Probar ambos temas, alto
contraste, portada clara, oscura y ausente. Combinar [pruebas de la barra](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_rail_contrast.qml)
y [paleta de Ajustes](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/tests/quick/tst_settings_palette.qml) con la
inspección de los fondos reales. Un par de colores aislado no representa una
superficie translúcida sobre una imagen.
