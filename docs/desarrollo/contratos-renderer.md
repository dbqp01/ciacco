# Contratos para una prueba de renderer Rust

Este documento conserva la **propuesta histórica de prueba** que guió el shell Rust, no una API actual. El escritorio Qt se retiró; para contratos vigentes usa el código Rust y Android. El objetivo es conectar una UI Rust al core v5 actual y contrastar su recorrido con Qt; Android queda como consumidor futuro, con aceptación propia. El core conserva estado y reglas; la UI presenta datos y envía acciones. Véase [Arquitectura](arquitectura.md).

## Superficie existente

- [`CiaccoCore`](../../crates/ciacco-core/src/lib.rs) arranca con rutas, configuración y un `EventSink`; `dispatch(PlayerCommand)` devuelve `CoreResult<PlayerSnapshot>`. Los [contratos tipados](../../crates/ciacco-core/src/contracts.rs) definen comandos de transporte, snapshot, eventos, errores y `QueueItem`. Posición y duración están en milisegundos. Una ocurrencia de cola tiene `entry_id`, distinto del ID de pista.
- Qt usa QML → [`CoreBridge`](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/src/core_bridge.cpp) → [`desktop-ffi`](https://github.com/dbqp01/ciacco/blob/473bc137/crates/desktop-ffi/src/lib.rs) → core. `library_snapshot_json` obtiene el snapshot de biblioteca; `TracksView` usa `ListView` y reutiliza delegados. Eso virtualiza vistas, no demuestra paginación de datos: [`get_tracks`](../../crates/ciacco-core/src/db/mod.rs) devuelve un `Vec`. Android también expone snapshot; su búsqueda aplica `offset` y `limit` **después** de obtener los resultados, no es paginación SQL.
- `PlayerCommand` cubre transporte, pero selección y edición de cola usan otras operaciones del player/puentes. Qt diferencia pistas locales y de plugin; la preparación remota puede ser asíncrona e invalidarse. Android comprueba índice y `entry_id` antes de reproducir una ocurrencia. No asumir que todas las garantías de un puente ya existen en otro.
- `EventSink: Send + Sync` recibe `CoreEvent`, incluidos reproducción, biblioteca, ajustes, progreso y advertencias. Qt drena eventos en `poll_events_json`; agrupa estadísticas por pista y lee el estado más reciente. Es una cola drenada, no un registro durable ni garantía de entrega individual. El progreso también tiene lecturas específicas.
- `shutdown` del core guarda sesión, cancela trabajos y servicios y es idempotente; el puente de escritorio además invalida lecturas, detiene vigilancia y cancela preparación remota. `Drop` llama a shutdown. El bloqueo del perfil y los recursos pertenecen al propietario del core.

## Contrato propuesto para el ensayo

1. **Biblioteca.** Cargar fuera del hilo de UI; representar carga, vacío y error por separado. Virtualizar filas visibles con identidad estable de pista; al filtrar, ordenar o recibir `LibraryUpdated`, invalidar datos obsoletos sin atribuir una respuesta vieja a la consulta nueva. Para la prueba inicial puede usarse el snapshot existente y medirse su coste. Si se necesita paginación real, diseñar y probar un contrato de consulta estable con filtro, orden, límite, cursor o desplazamiento y política ante cambios concurrentes; no presentarlo como disponible hoy.
2. **Reproducción.** Un gesto envía una intención al core y la UI dibuja el snapshot confirmado, sin mantener otra cola autoritativa. Selecciones de cola deben identificar la ocurrencia y rechazar índice/identidad desactualizados, incluidos duplicados. Mantener las reglas de preparación remota y no anunciar éxito antes de su confirmación. Representar errores y `PlaybackWarning`, incluida la pista omitida, sin confundirlos con pausa o biblioteca vacía.
3. **Eventos y concurrencia.** El propietario del core instala un sink seguro entre hilos; este entrega eventos a una cola de la aplicación, sin tocar componentes gráficos desde hilos productores ni bloquear el callback de audio. El hilo de UI consume y actualiza su estado; combinar eventos de alta frecuencia solo cuando se conserve el resultado observable. Un snapshot inicial y una reconciliación tras invalidación o pérdida evitan depender de una secuencia perfecta. Cancelar o descartar respuestas de generaciones anteriores.
4. **Cierre.** Dejar de aceptar acciones, invalidar solicitudes y desconectar consumidores antes de liberar la UI; cancelar o esperar trabajos propios según su contrato y cerrar el core una vez. Ningún callback tardío debe acceder a vistas destruidas. Probar reapertura y persistencia con perfil temporal; no suponer que invocar `shutdown` espera todo trabajo externo al core.
5. **Fronteras.** UI: navegación, foco, accesibilidad, estado visual y entrada. Renderer: layout, dibujo, recursos gráficos y escalado; sin reglas de cola ni acceso directo a SQLite o archivos de audio. Plataforma: ventana, ciclo de vida, controles multimedia, permisos, rutas y servicios específicos. Core: biblioteca, player, persistencia y lógica de proveedores. Android requiere adaptador y ciclo de vida propios; este ensayo no acredita teléfono, audio físico ni paridad móvil.

## Primera escena compartida

La UI entrega al motor gráfico el tamaño lógico, la escala, las filas visibles,
la portada solicitada y el estado de reproducción confirmado. El motor recibe
el tiempo de animación por separado de la posición de audio en milisegundos.
Al pausar o buscar posición, la letra sigue al reproductor. El reloj de dibujo
nunca hace avanzar la canción.

- Una portada se identifica por contenido y tamaño solicitado. Si la fila cambia
  antes de terminar la carga, descartar la asociación anterior. Limitar la caché
  por bytes y registrar por separado imágenes decodificadas y texturas.
- Sin cambios visibles ni animaciones pendientes, dejar de pedir cuadros.
  Al minimizar, suspender los efectos sin pausar el audio. Al volver, recuperar
  posición y pista actuales antes de dibujar la letra.
- Si se pierde la superficie gráfica, conservar la sesión y reconstruir los
  recursos de dibujo. Registrar cualquier efecto omitido como diferencia visual.

El [protocolo de comparación](../../bench/rust-renderer/README.md) define cómo
contrastar esta escena con Qt.

## Trabajo entre agentes

Un responsable integra cada recorrido. Al empezar registra rama, revisión,
cambios ajenos, una hipótesis medible, archivos propios y un caso de rechazo.
Para delegar por Magpie usar solo `opencode-go/deepseek-v4.1-flash` de pago.
Comprobar primero una lectura con símbolo y líneas contrastables. Si falla la
entrega integrada, registrar el error y separar el resultado de una sesión CLI
con el mismo proveedor y modelo explícitos. Nunca usar Free ni cambiar ajustes globales.

- El responsable del contrato traza gesto, comando, confirmación, error y cierre.
  Un segundo agente puede contrastar Qt en lectura mientras se trabaja en la maqueta.
  Solo dividir escrituras cuando los archivos y las responsabilidades sean disjuntos.
- Entregar archivos, diferencias funcionales, comandos y evidencia según la
  [plantilla](../verificacion-v5.md#plantilla-de-reporte). El integrador revisa el
  diff, ejecuta el [recorrido local](../../bench/rust-renderer/README.md#recorrido-local)
  y decide si continuar o descartar la hipótesis. Serializar compilación y medición.
  Mantener el ensayo aislado hasta demostrar que hace falta compartir código.

## Letra superpuesta

Primer ensayo independiente en Windows. Usar tiempos sintéticos y una aplicación
que elija el usuario. Tomar como referencia [FloatingPlayer](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/windows/FloatingPlayer.qml)
para identidad, búsqueda y foco. Su ventana tiene controles interactivos, de modo
que hay que verificar por separado el paso de clics. Conservar jerarquía tipográfica,
contraste sobre fondos claros y oscuros, acento de portada y movimiento reducido.
Comparar capturas a igual escala con la [guía visual](../producto/diseno.md).

| Entrada | Respuesta observable que se probará |
|---|---|
| A con versos a 1000 y 3000 ms | A 999 ms no hay texto. A 1000 aparece el primero y a 3000 el segundo. |
| Pausa a 3200 y salto a 1500 ms | Vuelve el primero y queda fijo. No programar cuadros periódicos en pausa. Repintar si cambia la superficie. |
| Nueva ocurrencia B sin letra, llega tarde la de A | Ocultar la línea y descartar A, incluso con pistas repetidas. Para plugins con ID cero comprobar también la fuente y ruta. |
| Ocultar, cerrar o perder la ventana destino | Cancelar temporizadores y suscripciones, mantener el foco y el transporte. Al volver consultar el estado vigente. |

Usar la última línea con `timeMs <= position_ms` en una lista ordenada.
En reproducción despertar para el siguiente cambio y reconciliar al recibir
un salto o pausa. El reloj `f32` en segundos de [Transport](../../bench/rust-renderer/src/transport.rs)
solo simula la escena. Al integrar, conservar `u64` en ms del core y obtener
`entry_id` de la cola confirmada, pues `PlayerSnapshot` solo indica índice y
longitud de cola. Invalidar cargas pendientes al cambiar de ocurrencia.

Validar primero sobre ventana normal y luego juego sin bordes. Comprobar
clic, teclado, cambio de foco y ocultación desde el reproductor. Sin inyección
ni garantía de pantalla completa exclusiva. Aplicar el [protocolo de coste incremental](../../bench/rust-renderer/README.md#letra-superpuesta-en-windows).

## Exploraciones posteriores e independientes

- **Ambiente y luz.** Estudiar [visual_meters](https://github.com/dbqp01/ciacco/blob/473bc137/crates/desktop-ffi/src/lib.rs),
  [Store](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/Store.qml) y [Sinestesia](https://github.com/dbqp01/ciacco/blob/473bc137/desktop/qml/effects/SynesthesiaField.qml).
  Reutilizar paleta y niveles por pista. Compartir la última muestra vigente,
  descartar atrasadas y suspender lecturas sin consumidores. Probar un sumidero
  simulado lento y desconectado sin esperas en audio. Después, un dispositivo
  identificado y autorizado, brillo acotado, transiciones suaves, compensación
  de latencia y restauración al desactivar o fallar.
- **Audio espacial.** Evaluar por separado auriculares binaurales y altavoces
  multicanal. Comparar a volumen igualado con estéreo intacto y bypass. Validar
  orden de canales, reconexión, latencia y cortes con el equipo real antes de
  declarar compatibilidad. Android mantiene Compose y su prueba en teléfono.

## Casos de aceptación propuestos

Con perfiles y audio sintéticos: biblioteca grande y desplazamiento con filas reutilizadas; búsqueda cambiada mientras llega una respuesta anterior; biblioteca vacía frente a fallo de lectura; reproducir, pausar, buscar posición y avanzar con snapshot coherente; duplicados en cola y selección obsoleta rechazada; fallo de fuente o decoder con advertencia visible; cierre durante consulta y preparación remota, reapertura y sesión guardada. Comprobar teclado, foco, lector de pantalla, escala y movimiento reducido en una ventana visible. Comparar el mismo recorrido y carga en Qt y el prototipo, registrando plataforma, revisión y métricas; una compilación o una captura aislada no acredita el flujo ni una mejora de rendimiento.
