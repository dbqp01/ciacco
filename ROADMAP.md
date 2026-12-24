# Ciacco v5 — Hoja de ruta

El objetivo de la próxima ola es que una sesión local de Windows x64 siga sonando y conserve los datos al cambiar de ventana, perder una fuente o reiniciar. No requiere cuenta. Android comparte el núcleo, pero tiene su propia aceptación.

## Punto de partida

- **Publicado:** [v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) (`e25d1ed4`) ofrece instalador y ZIP portable x64, más sus SHA-256. En el [CI del tag](https://github.com/dbqp01/ciacco/actions/runs/50976087505) pasaron Rust, Windows y Android; falló el paso de publicación. Se publicaron los artefactos recuperados de ese run. Un hash identifica el archivo: no demuestra firma ni aceptación en Windows limpio.
- **Integrado después, no incluido en ese instalador:** icono nativo y atajos del escritorio. El [CI de `3bdf0a13`](https://github.com/dbqp01/ciacco/actions/runs/50983169065) pasó Rust, Windows (incluidos CTest y despliegue aislado) y Android (APK debug y alineación de 16 KB). Un push a `main` no publica ni ejercita el job de publicación corregido.
- **Por demostrar:** ausencia de microcortes en la salida física, recuperación del perfil en una actualización real entre dos v5 y comportamiento en un teléfono. La [matriz de aceptación](docs/verificacion/aceptacion.md) distingue estas pruebas de las automatizadas; el [ensayo histórico](docs/verificacion/resultados.md) no certifica otro binario.

## Ola 2 propuesta: estabilidad de Windows

Orden por impacto: arrancar **A y B en paralelo** con el mismo corte y perfiles temporales separados. Tomar la línea base de **D antes** de modificar código. **C** usa los casos de A/B para verificar que el usuario observa el mismo estado que el núcleo. Los [modos M1–M9](docs/verificacion-v5.md) explican cómo preparar cada prueba.

| Frente | Recorrido y prueba de salida |
|---|---|
| **A · P0 · Audio, DSP y player** | Partir de las [dos transiciones PCM del CI](scripts/windows/test-ci-rust.py). Con dos pistas sintéticas distintas, probar cola manual y continuación desde una pista suelta, con y sin crossfade. Repetir en Release con salida física al cargar la cola y al cambiar de app. Registrar dispositivo, opción DSP, instante del salto y si el fallo aparece en la señal o solo en el estado de la interfaz. Cierre: orden y EOF correctos en la regresión, y resultado de escucha separado; «no reproducido» no es «resuelto». |
| **B · P0 · Integridad, SQLite y red** | Extender las [pruebas de biblioteca](crates/ciacco-core/src/db/tests.rs) y [sync](crates/ciacco-core/src/sync/tests.rs) a un recorrido integrado: indexar, interrumpir un escaneo o transferencia, reabrir y reconectar. Simular una fuente lenta con Internet desactivado durante la consulta; la pista local debe seguir disponible. Comparar hashes de originales, IDs, favoritos, listas con repetidos y cola al reabrir. Cierre: ningún borrado por unidad ausente o lectura parcial, ningún duplicado por reintento. |
| **C · P1 · Escritorio Qt/QML/FFI** | Combinar M2 con Computer Use sobre una ventana nativa visible, perfil sintético y capturas a 1917 × 1023, escalas 100 % y 200 % registradas. Recorrer Buscar → canción → artista → reproducción → cola/letra → volver, con proveedor de prueba y sin red. Verificar resultado destacado, identidad del artista, orden real de la cola, Espacio tras clic y Tab inerte. Cierre: capturas y estado de transporte concordantes; comprobar tecla multimedia física y Narrator aparte, no inferirlos del clic simulado. |
| **D · P1 · Rendimiento e higiene** | Con el [protocolo Release](bench/README.md) repetir al menos tres veces el mismo recorrido, con la misma biblioteca, GPU, escala y efectos. Separar consulta en frío/caliente, tiempo hasta contenido, CPU al rellenar la cola, tiempos de cuadro y memoria privada al volver a Inicio. Publicar línea base y comparación con la misma carga; no aceptar ahorro que rompa audio, legibilidad o efectos. Dejar una prueba dirigida por regresión reproducida y evitar duplicarla entre suites. |

**Criterio de avance:** todo fallo reproducible termina con pasos mínimos, revisión y prueba que falla antes del arreglo y pasa después. Si no hay equipo, permiso o réplica fiable, registrar esa limitación en [aceptación](docs/verificacion/aceptacion.md); no cerrar el caso ni atribuirlo a CPU, DSP o interfaz por descarte.

## Experimento propuesto · Interfaz propia en Rust

¿Cuánta memoria se puede ahorrar conservando la apariencia y la fluidez de Ciacco?
El primer ensayo reutilizaría `ciacco-core` y compararía una misma escena en Windows
con el escritorio Qt de referencia. Seguir los [contratos propuestos](docs/desarrollo/contratos-renderer.md)
y el [protocolo de comparación](bench/rust-renderer/README.md).

Si el ahorro desaparece al igualar portadas, letras y efectos, documentar el resultado
y detener la ampliación. Si se mantiene entre rondas sin perjudicar la reproducción
ni la interacción, evaluar una segunda escena. La sustitución de Qt y una prueba
en Android son decisiones independientes.

El primer [shell nativo Rust](crates/desktop-ui/README.md) y sus
[resultados](docs/verificacion/resultados.md#shell-nativo-rust--23-de-diciembre-de-2026)
mantienen el ahorro de RAM y VRAM con la interfaz local integrada. Faltan FPS/p95,
paridad de plugins, accesibilidad y recuperación antes de retirar Qt.

## Olas posteriores

1. **Distribución y recuperación.** Tras cerrar las regresiones de Windows, ensayar firma, instalación limpia, actualización entre dos versiones v5 distintas y retorno con copia del perfil. El [procedimiento de distribución](docs/verificacion/distribucion.md) es independiente de que GitHub ya ofrezca un instalador.
2. **Catálogo y letras.** Probar el [contrato de fuentes](docs/integraciones/plugins.md) con cuenta y sin ella: paginación, identidad de artista, referencias frente a descargas y ausencia de metadatos. Requiere consentimiento independiente para escribir en un proveedor. En [Letras y Studio](docs/producto/windows.md#letras-y-studio) ya hay alineación/transcripción: medir compatibilidad y calidad con audio conocido, y verificar edición, deshacer, exportación LRC y reapertura sin alterar originales antes de ampliar motores o formatos.
3. **Android y LAN.** Repetir [M7 en dispositivo físico](devices/README.md): salida de audio, permisos, reconexión, consumo y almacenamiento. El APK debug del CI no equivale a una entrega firmada ni a una prueba en teléfono. La [sala compartida](docs/desarrollo/sala-lan.md) sigue en laboratorio: no confundirla con sync LAN ni anunciar acceso por Internet.
