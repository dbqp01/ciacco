# Iteración local de Ciacco v5

## Navegar el código con ciacco_v5

El [servidor de desarrollo](../../scripts/graph-v5.py) consulta un índice local de
producción. Usa `ciacco mcp` para [operar el reproductor](../integraciones/api-local.md).
Son dos herramientas independientes. Explorar código no necesita abrir Ciacco,
leer `agent.json` ni iniciar sesión en una fuente.

| Pregunta | Herramienta | Ejemplo con la CLI desde la raíz |
|---|---|---|
| ¿Dónde se define? | `find(name)` | `python scripts/graph-v5.py find playQueueIndex` |
| ¿Qué vistas lo usan? | `refs(name)` | `python scripts/graph-v5.py refs Store.playQueueIndex` |
| ¿Qué llega al reproductor? | `trace(source, target)` | `python scripts/graph-v5.py trace QueuePanel Player.play_queue_index` |
| ¿Falta el índice o cambió el código? | `refresh()` | `python scripts/graph-v5.py update` |

Para seguir la misma acción desde Android, usa `CoreRepository.playQueueIndex`
como origen. `trace` devuelve una ruta estática posible. Revisa las condiciones,
los permisos y el camino de vuelta en los archivos indicados. Para literales,
pruebas, bindings generados o relaciones que falten, busca con `rg -n`.

### Preparación del índice

1. Desde la raíz usa Python 3.11+ y uv. Si falta el entorno del MCP, ejecuta `uv tool install graphifyy==0.9.128 --with mcp==2.3.0`. El índice QML requiere `qmldom` y las DLL de Qt y MinGW en `PATH`, o un árbol CMake compatible en `target/qt-*/` (M2/M3) o `desktop/build*/`.
2. Ejecuta `python scripts/graph-v5.py update`. Graphify analiza las fuentes nativas, Qt extrae los símbolos QML y el [índice SQLite](../../scripts/v5_navigation.py) enlaza las capas. Las copias filtradas y la base quedan en `graphify-out/`, fuera de Git.
3. Registra `ciacco_v5` en tu cliente MCP como servidor stdio: comando `python`, argumentos `-B`, `scripts/graph-v5.py`, `mcp` y directorio de trabajo en la raíz del checkout. La configuración local de Codex en `.codex/` no se distribuye con el repositorio. Comprueba el transporte y dos rutas reales con `python scripts/test-graph-mcp.py`.

Las consultas comprueban cambios como máximo una vez cada cinco segundos.
Si aparece un aviso, ejecuta `refresh` y repite la consulta. También puedes
actualizar inmediatamente después de editar. Si falla la actualización, ejecuta
la CLI para ver el diagnóstico. No edites las copias del índice.

## Probar un cambio

Desde la raíz del repositorio, con Python 3.11+, Cargo y el entorno Qt/MinGW
de [M2 o M3](../verificacion-v5.md). Estos comandos no modifican el perfil del
usuario ni instalan o publican la aplicación.

| Cambio durante el desarrollo | Comando |
|---|---|
| Controles QML aislados, sin compilar Rust ni C++ | `python -I scripts/dev.py controls` |
| Tipos y tests del núcleo, sin enlazar ni ejecutar | `python -I scripts/dev.py check` |
| Pruebas unitarias con «opus» en el nombre | `python -I scripts/dev.py rust opus` |
| Transiciones gapless y crossfade en el core, sin salida física | `python -I scripts/dev.py audio` |
| Otra capa de Rust | `python -I scripts/dev.py check -p desktop-ffi` |
| Aplicación Debug incremental, sin compilar QML a C++ | `python -I scripts/dev.py app` |
| Archivos de prueba disponibles | `python -I scripts/dev.py list` |
| Recorrido real de Studio, con datos sintéticos | `python -I scripts/dev.py ui studiosidecar` |

El límite por defecto es de **dos trabajos de compilación** y dos hilos del
ejecutor de tests Rust. Para reducir la carga mientras haces otra cosa, usa
`python -I scripts/dev.py -j 1 rust opus`. No es un límite de CPU para todos
los procesos: algunos enlazadores y pruebas gestionan sus propios hilos.

- **Rust:** `check` y `rust` aceptan `-p ciacco-core` (por defecto),
  `-p desktop-ffi`, `-p android-ffi` o `-p ciacco`. El filtro de `rust` es
  opcional. Un filtro sin pruebas aprobadas se considera un error. Para las
  pruebas de integración y la validación del workspace completo, usa M1.
- **Aplicación:** `app` crea o reutiliza `target/qt-dev` con Ninja, Debug
  y `CIACCO_DEV_QML=ON`. Solo construye `ciacco_desktop`. Se conserva el
  QML embebido, pero no se genera y compila C++ por cada QML. La primera
  compilación todavía necesita Rust, C++, recursos y enlazado. Este modo
  es para desarrollar, no para medir el rendimiento de la versión final.
- **Interfaz:** `ui` prioriza `target/qt-dev`. Si no está configurado, usa el
  árbol de Qt con tests habilitados que se configuró más recientemente.
  Para fijarlo: `python -I scripts/dev.py ui studiosidecar
  --build-dir target/qt-dev`. Comprueba la vigencia del FFI con Cargo, compila
  solo `ciacco_ui_tests` y abre un archivo de pruebas con el mismo entorno
  offscreen y proveedores simulados de CTest. Si cambió Rust y el árbol es
  Release, Cargo tendrá que reconstruir el motor en Release.
  Si el ejecutable ya corresponde a las fuentes nativas y QML embebidas, puedes
  repetir un caso sin compilar: `python -I scripts/dev.py ui shortcuts --build-dir target/qt-release --no-build --test PlayerShortcuts::test_native_desktop_policy_after_pointer_focus`.
  El comando exige un PASS del método indicado; rechaza una omisión o un nombre
  incorrecto. No uses `--no-build` para certificar cambios de QML embebido, C++ o Rust.

No mezcles compilaciones Debug y Release: comparten `target/cxxbridge`.
El script detecta un bloqueo activo de Ninja en los árboles conocidos, pero
no coordina trabajos de compilación iniciados por otras herramientas.
Conserva las cachés incrementales: no hace falta `cargo clean` entre cambios.

**Antes de entregar**, ejecuta los [controles completos](../verificacion-v5.md)
que correspondan. Estas pruebas cortas no sustituyen M1, M2, el recorrido
visual ni las pruebas del paquete. Para verificar el propio comando:
`python -I -B scripts/tests/test_dev.py`.

## Dónde resolver cada problema

| Si cambia… | Dónde trabajar | Qué proteger |
|---|---|---|
| Una regla de reproducción o biblioteca | [Núcleo y contratos](arquitectura.md#mapa-de-módulos-cratesciacco-coresrc). Reutiliza `Player`, `LibraryRepository` y `AudioAnalyzer`. | Una sola cola, la identidad de cada ocurrencia y la coherencia de SQLite. La interfaz recibe el estado del núcleo. |
| Una preferencia o ruta | `SettingsStore` y `AppPaths`. Usa el puente de la plataforma para la integración nativa. | Tipos, unidades, valores iniciales, validación de permisos y restauración al reiniciar. Qt, Tauri, `HWND` y las actividades Android quedan fuera del núcleo. |
| Un trabajo en segundo plano | `JobManager`, `EventSink` y la respuesta del puente. | Identifica la solicitud, descarta respuestas tardías y libera recursos al cancelar. Una pista nueva no debe recibir el resultado de la anterior. |
| Un proveedor | [Contrato de plugins](../integraciones/plugins.md), manifiesto y permiso de la operación. | Comprueba origen, tamaños y acceso antes de leer o escribir. Los servicios externos se distribuyen aparte. Mantén fuera del proyecto MIT claves, scrapers, descifrado de DRM y binarios o código GPL. |
| Una vista | [Componentes y tema](../producto/diseno.md#interfaz-nativa) de Qt o Compose. | Selección, teclado, contraste, movimiento reducido y estados de error. 4.6.2 guía el diseño. Mantén separados el código Tauri, su SQLite, `localStorage` y la sincronización anterior. |

En el callback de audio evita asignaciones, bloqueos, E/S y esperas de red.
Reutiliza búferes y traslada el trabajo pesado fuera del hilo de interfaz.
Devuelve errores que indiquen qué operación falló y cómo recuperarse. Evita
`unwrap()` y `expect()` en rutas recuperables, excepciones silenciadas y
respuestas que incluyan secretos o datos personales.

## Cómo probar un cambio de comportamiento

Elige los [modos de verificación](../verificacion-v5.md#elegir-el-modo-según-el-cambio)
de todas las capas implicadas. Para lógica nueva o corregida añade una prueba
pequeña que falle con el comportamiento anterior. Usa datos controlados y,
cuando haga falta, un reloj o una secuencia aleatoria reproducibles.

| Riesgo | Prueba que distingue el resultado |
|---|---|
| Una vista aparece antes de que termine el indexado | Espera al grupo y a la pista identificada. Activa el control visible y comprueba el resultado al salir y volver. Un texto transitorio de carga puede desaparecer antes del clic. |
| Una cola crece por radio o incluye duplicados | Verifica las ocurrencias originales y su orden. Espera luego las recomendaciones previstas y comprueba el orden final. Una longitud fija por sí sola oculta qué canción se perdió. |
| Permiso denegado o revocado | Prueba las dos respuestas. Al denegar, verifica que no se inicia la operación protegida. Al revocar, descarta la respuesta pendiente y comprueba los datos locales. |
| Un guardado se interrumpe | Provoca el error con una ruta temporal. Comprueba el original, el borrador y el resultado de un segundo intento. |

Separa los resultados de una prueba aislada de los de la suite completa. Si
cambia la expectativa, identifica el contrato que la justifica y conserva las
comprobaciones de rechazo y recuperación. Ejecuta Debug y Release por turnos.
Ambos pueden escribir cabeceras bajo `target/cxxbridge`.

## Perfiles, datos y privacidad

- En pruebas, CI y revisión visual usa datos sintéticos en un perfil nuevo de `%TEMP%` o una ruta ignorada. Aísla la API, la sincronización y los proveedores según el [procedimiento](../verificacion-v5.md).
- Para medir rendimiento local puedes **copiar** una biblioteca de campo a `desktop/build*/` o `%TEMP%`. Conserva el original intacto. Desactiva la API y la sincronización con `--no-agent-api` y `--no-sync` y usa volumen cero cuando corresponda. Elimina la copia al terminar.
- Trata `agent.json` como [credencial de sesión](../integraciones/api-local.md). No lo imprimas, edites ni reutilices. Excluye tokens, cookies, rutas privadas y respuestas sensibles de los informes. Conserva las capturas y registros de perfiles reales solo durante la inspección local.

## Revisión visual

### Preparación

Activa `QT_ASSUME_STDERR_HAS_CONSOLE=1`, revisa los avisos QML y guarda las
capturas con nombres estables en una ruta temporal. Investiga cualquier fallo
de carga antes de aprobar la vista. Compara con las [referencias de 4.6.2](../producto/diseno.md#qué-conservar-de-462)
y explica las diferencias intencionales. Para publicar una captura comprueba
que solo contiene datos de prueba.

### Recorrido mínimo

Usa la [matriz por pantalla](../producto/diseno.md#revisión-por-pantalla) y el
[protocolo M4](../verificacion-v5.md#m4--smoke-visual-y-recorrido-con-capturas).
Haz el recorrido también en sentido inverso. Comprueba que al volver se
mantienen la selección, el foco, la posición de desplazamiento y la pista.
Distingue una regresión observada de un caso pendiente de probar.

### Rendimiento y evidencia

Mide en **Release**, con la ventana visible, el mismo tema y los efectos
activos. Sigue el [protocolo de medición](../../bench/README.md) y registra
mediana y rango de tres pasadas. Separa carga, transiciones y estado estable
por vista. Distingue memoria privada y residente en Windows y usa PMF en un
Android físico. `QSG_RENDER_TIMING` describe el ciclo de renderizado. Atribuir
tiempo a una operación de GPU requiere una medición específica.

## Antes de entregar

- [ ] Si el cambio es significativo, lo registré según [qué documentar](../README.md#qué-documentar) y revisé los enlaces al detalle.
- [ ] Revisé los archivos modificados y nuevos. Quedaron fuera perfiles, credenciales, bases de datos, capturas personales y artefactos de compilación.
- [ ] Validé los contratos afectados y los casos de error. Puedo localizar la prueba o explicar qué impidió ejecutarla.
- [ ] Comprobé las vistas, la accesibilidad y el coste de rendimiento que afecta el cambio. El modo ligero y el movimiento reducido mantienen el significado de los controles.
- [ ] Registré resultado, entorno, commit y límites con la [plantilla](../verificacion-v5.md#plantilla-de-reporte). Marqué `[x]` en el [checklist](../verificacion/aceptacion.md) solo para recorridos completos con evidencia.
- [ ] Distinguí el ensayo local de la [publicación](../verificacion-v5.md#qué-exige-el-ci). Las ramas, commits, envíos, instalaciones de herramientas, instaladores y publicaciones se hacen únicamente por pedido explícito.

[Índice](../README.md) · [Arquitectura](arquitectura.md) · [Pruebas de producto](../verificacion/aceptacion.md) · [Mediciones](../../bench/README.md) · [Plugins](../integraciones/plugins.md)
