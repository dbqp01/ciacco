# Ciacco v5 - Hoja de ruta

El producto conserva un núcleo Rust común, un shell Windows nativo, Android Compose y la CLI. El escritorio Qt y el sitio Astro se han retirado del árbol activo; su código publicado y sus mediciones siguen en Git. El [instalador v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) pertenece al corte Qt anterior; no acredita esta interfaz.

## Prioridades del siguiente corte

| Frente | Criterio de aceptación |
|---|---|
| **P0 · Audio/DSP/Player** | Con fixtures PCM y salida física, reproducir y cambiar de foco, cola, posición y endpoint; comprobar gapless, crossfade, EOF y recuperación remota. Medir cada fase del Play de álbum en Android; no confundir retorno de FFI con comienzo audible. |
| **P0 · Integridad y fuentes** | Interrumpir escaneos/transferencias, preservar SQLite, listas, cola y originales. Probar fuente lenta, cancelación y offline. Identidad exacta, portadas nativas y reintentos bounded; no unir homónimos por nombre. |
| **P1 · Escritorio Rust** | Consolidar los recorridos de [paridad funcional](docs/desarrollo/plan-ui-rust.md) y de [aceptación](docs/verificacion/aceptacion.md) con ventana visible y perfil sintético, 100/200 % DPI. Tab inerte en ventana principal, Espacio de transporte fuera de editores. Verificar Narrator y controles físicos por separado. |
| **P1 · Android/TV** | Verificar el APK actualizado sin borrar el perfil, standalone loopback del bridge, búsqueda federada, fichas híbridas, Letras remotas, MediaSession, permisos y errores de red. Medir Play de álbum frío/caliente con hardware y fixtures reproducibles. Android TV exige su propia aceptación de navegación y launcher. |
| **P1 · Rendimiento** | Repetir al menos tres rondas Release con la misma biblioteca, resolución, DPI, Hz y carga mediante [bench](bench/README.md); registrar RAM privada, WS, VRAM, CPU, arranque y FPS/p95. Comparar binarios exactos, no cifras de prototipos como producción. |
| **P1 · Distribución y recuperación** | Ensayar Windows limpio, firma, actualización entre dos versiones y retorno con copia del perfil. Verificar APK firmado y alineación 16 KiB. No etiquetar/publicar hasta aprobar distribución. |

**Criterio de avance:** toda regresión reproducible necesita evidencia antes/después y una prueba de regresión. Si falta hardware o una prueba no ejercita el recorrido, conservar la casilla abierta y distinguirlo de un fallo. Véanse [gates](docs/verificacion-v5.md), [resultados históricos](docs/verificacion/resultados.md) y [distribución](docs/verificacion/distribucion.md).

## Después

- Terminar paridad de plugins, cuentas, accesibilidad, control de ventana y edición de biblioteca según el inventario de aceptación.
- Validar letras y sincronización de audio conocido, exportación LRC, cancelación y recuperación de originales.
- La [sala LAN](docs/desarrollo/sala-lan.md) sigue en laboratorio: no confundirla con sync LAN normal ni anunciar acceso por Internet.
