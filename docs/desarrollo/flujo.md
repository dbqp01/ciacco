# Iteración local de Ciacco v5

## Navegar el código con ciacco_v5

El MCP local de desarrollo indexa los símbolos y relaciones de Rust/Kotlin; no opera música ni contiene el estado de ejecución. Desde la raíz, usa Python 3.11+ y uv. Si falta el entorno del MCP:

```powershell
uv tool install graphifyy==0.9.128 --with mcp==2.3.0
python scripts/graph-v5.py update
python scripts/test-graph-mcp.py
```

El índice y las copias filtradas quedan en `graphify-out/`, ignorado. Para literales usa `rg -n`; coteja toda traza con código y pruebas.

## Probar un cambio

| Objetivo | Comando desde la raíz |
|---|---|
| Formato | `cargo fmt --all -- --check` |
| Núcleo | `cargo test -p ciacco-core --locked` |
| UI Windows | `cargo test -p ciacco-desktop-ui --locked` |
| Bridge Android | `cargo test -p android-ffi --locked` |
| CLI | `cargo test -p ciacco --locked` |
| Lints | `cargo clippy --workspace --locked` |
| Release Windows | `cargo build --release -p ciacco-desktop-ui --locked` |

Para smoke de escritorio, usa el [README del shell](../../crates/desktop-ui/README.md), con perfil aislado y ventana visible. Para Android, el [README](../../devices/README.md) fija JDK, NDK, bindings y Gradle. Estos pases dirigidos no sustituyen el [gate completo](../verificacion-v5.md).

## Dónde resolver cada problema

| Si cambia… | Dónde trabajar | Qué proteger |
|---|---|---|
| Una regla de reproducción o biblioteca | [Núcleo y contratos](arquitectura.md#mapa-de-módulos-cratesciacco-coresrc). Reutiliza `Player`, `LibraryRepository` y `AudioAnalyzer`. | Una sola cola, la identidad de cada ocurrencia y la coherencia de SQLite. La interfaz recibe el estado del núcleo. |
| Una preferencia o ruta | `SettingsStore` y `AppPaths`. Usa el puente de la plataforma para la integración nativa. | Tipos, unidades, valores iniciales, validación de permisos y restauración al reiniciar. Qt, Tauri, `HWND` y las actividades Android quedan fuera del núcleo. |
| Un trabajo en segundo plano | `JobManager`, `EventSink` y la respuesta del puente. | Identifica la solicitud, descarta respuestas tardías y libera recursos al cancelar. Una pista nueva no debe recibir el resultado de la anterior. |
| Un proveedor | [Contrato de plugins](../integraciones/plugins.md), manifiesto y permiso de la operación. | Comprueba origen, tamaños y acceso antes de leer o escribir. Los servicios externos se distribuyen aparte. Mantén fuera del proyecto MIT claves, scrapers, descifrado de DRM y binarios o código GPL. |
| Una vista | [Componentes y tema](../producto/diseno.md#interfaz-nativa) del shell Rust o Compose. | Selección, teclado, contraste, movimiento reducido y estados de error. 4.6.2 guía el diseño. Mantén separados el código Tauri, su SQLite, `localStorage` y la sincronización anterior. |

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

## Perfiles, datos y privacidad

- En pruebas, CI y revisión visual usa datos sintéticos en un perfil nuevo de `%TEMP%` o una ruta ignorada. Aísla la API, la sincronización y los proveedores según el [procedimiento](../verificacion-v5.md).
- Para medir rendimiento local puedes **copiar** una biblioteca de campo a `target/` ignorado o `%TEMP%`. Conserva el original intacto. Aísla la red y usa volumen cero cuando corresponda; utiliza las opciones soportadas por el shell actual. Elimina la copia al terminar.
- Trata `agent.json` como [credencial de sesión](../integraciones/api-local.md). No lo imprimas, edites ni reutilices. Excluye tokens, cookies, rutas privadas y respuestas sensibles de los informes. Conserva las capturas y registros de perfiles reales solo durante la inspección local.

## Revisión visual

### Preparación

Revisa los avisos del shell y guarda las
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
Android físico. Las métricas Direct2D/DXGI describen el renderer actual, no el de Qt. Atribuir
tiempo a una operación de GPU requiere una medición específica.

## Antes de entregar

- [ ] Si el cambio es significativo, lo registré según [qué documentar](../README.md#qué-documentar) y revisé los enlaces al detalle.
- [ ] Revisé los archivos modificados y nuevos. Quedaron fuera perfiles, credenciales, bases de datos, capturas personales y artefactos de compilación.
- [ ] Validé los contratos afectados y los casos de error. Puedo localizar la prueba o explicar qué impidió ejecutarla.
- [ ] Comprobé las vistas, la accesibilidad y el coste de rendimiento que afecta el cambio. El modo ligero y el movimiento reducido mantienen el significado de los controles.
- [ ] Registré resultado, entorno, commit y límites con la [plantilla](../verificacion-v5.md#plantilla-de-reporte). Marqué `[x]` en el [checklist](../verificacion/aceptacion.md) solo para recorridos completos con evidencia.
- [ ] Distinguí el ensayo local de la [publicación](../verificacion-v5.md#qué-exige-el-ci). Las ramas, commits, envíos, instalaciones de herramientas, instaladores y publicaciones se hacen únicamente por pedido explícito.

[Índice](../README.md) · [Arquitectura](arquitectura.md) · [Pruebas de producto](../verificacion/aceptacion.md) · [Mediciones](../../bench/README.md) · [Plugins](../integraciones/plugins.md)
