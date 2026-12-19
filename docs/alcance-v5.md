# Ciacco v5 · Alcance de la primera estable

**Alcance de trabajo · 15 dic 2026.** La base es `v5`, en la etiqueta local `v5.0.0-alpha.1` (`e6e6ee09`). La etiqueta no se mueve. Este documento separa lo acordado, las propuestas y las pruebas pendientes. El [checklist](checklist-producto-1.0.md) registra lo demostrado y [Verificación](verificacion-v5.md) explica cómo probarlo.

## Qué tiene que poder hacer quien escucha

Abrir una carpeta y escuchar con **Letras y Sinestesia**. Si la letra no coincide, comparar versiones, corregir una palabra y recuperar el original. Al día siguiente, encontrar la biblioteca, la cola y el trabajo intactos. El objetivo de fuentes es una biblioteca unificada: cada pista conserva su origen y su calidad real. Una fuente solo entra como reproducible en la cola común si admite reproducción dentro de Ciacco por una vía permitida y probada.

**Decisión: conectado por defecto, con un interruptor real para Internet.** Al apagarlo no se inician consultas, descargas, streaming ni sincronizaciones externas, tampoco desde plugins, portadas, Discord o el actualizador. Cancelar solicitudes externas en curso y dejar las fuentes remotas identificadas como no disponibles sin vaciar la cola local. Siguen funcionando archivos, letras guardadas, Studio, Sinestesia y modelos compatibles ya instalados. La app debe recordar esta elección al reiniciar. LAN, si se ofrece, tiene su propio permiso. El primer inicio lo explica, sin pedir permiso para conectarse ni exigir un paso adicional. El interruptor opcional está en Ajustes → Integraciones → Acceso a Internet. Los perfiles de pruebas automatizadas pueden desactivarlo de forma explícita; los lanzadores de prueba para personas usan el mismo valor por defecto que el producto. Conectarse no equivale a autorizar cuentas, envío de audio o análisis de la biblioteca. Este comportamiento es un criterio de salida, no una afirmación sobre Alpha 1.

| Entrega | Límite |
|---|---|
| **5.0.0** | Windows nativo con Qt/QML y núcleo Rust. La referencia de experiencia es 4.6.2; no se migra automáticamente su base de datos. |
| **5.0.x** | Mantenimiento de Windows y corrección de regresiones. |
| **Después de Windows y su gate de rendimiento** | Android estable, con UI propia en Compose sobre el núcleo ya medido (`5.1.0` como numeración tentativa). Exige pruebas en teléfono físico de actualización, permisos, segundo plano, Bluetooth, batería y accesibilidad. Si se ofrece sincronización LAN, probar conflictos y reanudación entre dos equipos. |

## Cinco bloques de trabajo y un frente propio de interfaz

Son bloques de trabajo, no una alpha por fila ni un compromiso de fechas. YouTube Music es la primera prueba de fuentes: arranca antes de ampliar el contrato y puede avanzar en paralelo con la protección de datos.

| Bloque | Prueba de salida propuesta |
|---|---|
| **1. Datos y distribución** | Buscar una letra, cerrar a mitad de un guardado, instalar junto a v4, actualizar v5 y desinstalarla sin perder originales. Cada canal construye el cliente previsto. |
| **2. Núcleo** | Indexar, cancelar, desconectar un disco y reanudar sin borrar favoritos ni listas. Mover la segunda A de una cola A–B–A, barajar, pausar y reabrir en la misma ocurrencia. Probar cambio de salida y pista dañada con audio real. Un solo propietario del perfil; sin trabajos huérfanos ni respuestas aplicadas a otra canción. |
| **3. Fuentes, modelos y Studio** | Probar una fuente musical real de extremo a extremo según las capacidades que se anuncien. Objetivo de entrega: una segunda fuente de letras además de LRCLIB. Comparar, sincronizar, corregir y exportar. Si falla un servicio o modelo, la música local continúa y el borrador se conserva. |
| **4. Identidad** | Validar [filosofía, relato y gestos](filosofia-y-relato.md) en pantallas reales. Sinestesia responde al audio, conserva el brillo en pausa y vuelve tras minimizar. Comprobar D3D11, modo ligero y renderizado por software por separado. |
| **5. Rendimiento y cierre** | Medir la aplicación Release, refactorizar los costes demostrados y repetir las pruebas antes de ampliar Android. Instalar en un Windows limpio sin Qt ni herramientas de desarrollo y repetir el recorrido completo. |

### Interfaz completa de Windows

Revisar primero los fallos reportados. Recorrer inicio guiado y selector de carpetas, biblioteca, búsqueda, álbumes, artistas, géneros, carpetas, listas, reproducción, cola, letras, Studio, ecualizador, fuentes y ajustes. Volver desde minirreproductor y bandeja. Verificar en cada vista:

- Carga, vacío, datos largos, error, reintento y desconexión. Nada queda en espera indefinida.
- Rueda y panel táctil sin saltos, retorno a la posición previa, foco visible con teclado y sin borde residual al pulsar con ratón. Probar Tab, Esc, IME, atajos multimedia y Narrator; comprobar nombres accesibles e imágenes de artistas desde un arranque limpio.
- Ventana redimensionable, maximizar, arrastrar y restaurar. Comparar 960 × 620 y 1536 × 864 lógicos al 100, 125, 150 y 200 %, con temas claro y oscuro. Aplicar los [criterios de contraste y movimiento](estandares-skills-por-capa.md).

### Riesgos de Alpha 1 que hay que resolver

La auditoría identifica riesgos en el código. No documenta pérdida efectiva de archivos ni certifica una instalación.

- **P0 · Letras.** La ruta forzada de [búsqueda](../crates/ciacco-core/src/integrations/lyrics.rs) puede reemplazar un `.lrc` incluso con guardado desactivado. Buscar y previsualizar deben dejar intactos el archivo y la copia interna. Reemplazar exige aceptación, respaldo idéntico y recuperación probada ante un fallo.
- **P0 · Entrega.** Los flujos de [escritorio](../.github/workflows/desktop-release.yml) y [Android](../.github/workflows/android-apk.yml) solo publican con etiquetas estables de v4 y construyen Tauri. El [CI nativo](../.github/workflows/ci.yml) activa `BUILD_TESTING` y `CIACCO_UI_TESTS`, exige las tres suites Qt (arranque, interfaz y humo) y bloquea la publicación automática de v5. Antes de cerrar este punto, comprobar que pasen las tres suites en el mismo commit, simular v4, v5 preliminar y v5 final sin publicar, y validar instalación, actualización y vuelta a la versión anterior en un Windows limpio.
- **P1 · Análisis.** El [puente de escritorio](../crates/desktop-ffi/src/lib.rs) encola análisis al terminar de indexar. El criterio acordado cambia la fila «Análisis al importar»: apagado por defecto, también si falta la preferencia. Solo por acción manual o activación explícita, con cancelación.

## Contrato de fuentes: primero una biblioteca grande

**Base actual.** El [contrato de plugins](plugins.md) admite JS alojado por Ciacco y servicios externos mediante HTTP. Una librería Rust por sí sola no se instala como plugin. El núcleo conserva la cola, el motor, los trabajos y el guardado. Buscar letras o ejecutar un alineador mediante plugins son extensiones propuestas: el [manifiesto actual](../crates/ciacco-core/src/plugins/manifest.rs) no define esas capacidades. Cada permiso debe señalar la fuente, la operación y los datos que puede usar; al revocarlo o desinstalar el conector deben detenerse sus operaciones y conservarse la biblioteca y la cola local. Vincular una cuenta, escribir en ella y enviar audio son acciones distintas.

**Primera prioridad para Alpha 2: YouTube Music.** Comparar `ytmusic-rs` con otros candidatos antes de elegir. Objetivo: un conector que funcione en Windows limpio sin pedir Python, Node ni pasos manuales para instalar dependencias. Se evalúan por separado comportamiento real, permisos del servicio y distribución de dependencias. Ningún candidato se da por elegido ni validado de extremo a extremo.

| Capacidad | Qué probar antes de ofrecerla |
|---|---|
| Biblioteca y listas | Conservar origen, identificador, orden y repeticiones. Importar todas las páginas de una lista larga, interrumpir y reintentar sin duplicar. No fusionar estudio y directo solo por título. |
| «Me gusta» | Primero leer. El [importador](../crates/ciacco-core/src/plugins/importer.rs) no demuestra escritura remota. Para sincronizar en ambos sentidos hacen falta permiso independiente, resolución de conflictos y revocación. Una respuesta incompleta nunca borra favoritos. |
| Reproducción y radio | Solo si una vía permitida ofrece reproducción integrada, probar varias pistas y una cola mixta. Si la vía viable solo abre el reproductor del servicio, llamarlo «Abrir en…», no marcarlo como reproducción nativa. Para «Radio de esta canción», usar las recomendaciones del proveedor si las expone. |
| Descargas | Importar una playlist incorpora referencias y metadatos, no copia ni extrae audio. La descarga de audio no forma parte del piloto de YouTube Music. Para otras fuentes, solo ofrecerla cuando el proveedor la autorice y el plugin la declare y demuestre. Respetar la restricción de solo sesión: sin descarga, importación ni persistencia. |

Registrar cada capacidad como **comprobada**, **pendiente** o **no disponible**, con entorno y evidencia. Una prueba sin cuenta no acredita acceso a la biblioteca personal. Si una operación no es viable, documentar el límite y no presentarla como disponible. Si YouTube Music no cumple una capacidad clave, decidir qué ofrecer de él y probar por separado una fuente que sí sostenga la escucha integrada. La biblioteca y la escucha locales no dependen de esa decisión.

## Letras, modelos y Studio

- **Buscar y comparar.** Mostrar fuente, artista, versión, duración y granularidad. Probar homónimos, directos y desacuerdos entre fuentes. La segunda fuente queda por elegir.
- **Transcribir** obtiene texto del audio. **Alinear** asigna tiempos a un texto. Ya existe un modo Auto; el objetivo es que explique su elección, use recursos compatibles y ofrezca una alternativa cuando falle. El modo avanzado debe permitir elegir y comparar modelos por etapa, sin comprometer nombres o cantidades antes de probarlos. Antes de descargar un modelo, informar tamaño y destino. Después, indicar progreso real, permitir cancelar y liberar memoria. Probar CPU, memoria insuficiente y modelos dañados; medir desfase por idioma. Queda por decidir si la generación desde audio sale como estable o experimental.
- **Studio.** Editar por línea y palabra, marcar tiempos, deshacer, cambiar de canción sin perder el borrador, exportar y reabrir. Probar texto sin tiempos, LRC por línea y LRC por palabra. Publicar una corrección será una acción posterior y separada.

## Cómo cerrar sin ampliar el alcance

Medir tres veces el mismo recorrido Release con audio real en la laptop de referencia: reposo, pausa, bandeja, reproducción con efectos, importación y navegación con bibliotecas de 500 y 10 000 pistas, una hora de uso. Comparar D3D11, Software, modo ligero y ventana compacta. Registrar CPU sostenida, memoria privada del proceso (`PrivateUsage`), memoria y actividad de GPU por separado, p95 de cuadro/interacción y cortes. Medir los modelos aparte. Aplicar los [presupuestos del proyecto](estandares-skills-por-capa.md) como metas, no como resultados; fijar límites de RAM con la línea base medida. Refactorizar el mayor coste demostrado y repetir sin degradar el audio ni esconder efectos, antes de ampliar Android.

Cero bloqueos de integridad, reproducción o entrega y ninguna función comprometida sin verificar. Registrar versión, plataforma, recorrido, resultado, evidencia y límites.

**Después de 5.0.0:** contribuciones de letras con revisión, atribución y retirada antes de publicar; TUI, nuevas plataformas y conectores de Deezer, TIDAL y Qobuz. Priorizar FLAC cuando el proveedor lo ofrezca y autorice; mostrar siempre la calidad efectiva.

La sincronización de esta entrega es LAN. La exposición automática de puertos
para WAN no forma parte del cliente estable: requiere un transporte cifrado y
pruebas separadas, no reenviar el servidor local HTTP a Internet.
