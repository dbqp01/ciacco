# Resultados por revisión

Cada ensayo describe el binario indicado. Para actualizar la [aceptación](aceptacion.md), añade aquí la fecha, la revisión, el entorno, los pasos y los límites siguiendo la [plantilla](../verificacion-v5.md#plantilla-de-reporte).

## Ola 10 · 23 de diciembre de 2026

Windows 11 x64, Rust GNU, Qt 6.12.1 / MinGW 15.10. Release en `target/qt-release` sobre la base `93f77cba` más el parche local de Ola 10 (sin `website/`). Perfiles temporales, fixture sintético de 416 FLAC y 104 portadas, 1536 × 816 lógicos al 125 % y pantalla de 144 Hz. No se ejecutó escucha física ni pruebas en Android.

| Comprobación | Resultado y límites |
|---|---|
| M1 · Integridad | `git diff --check` y `cargo fmt --all -- --check` limpios. `cargo clippy --workspace --locked -- -D warnings` aprobado (solo 2 avisos de la dependencia local `cpal`). |
| M1 · `cargo test --workspace --locked -j 1` | `ciacco-core` **534 aprobadas, 0 fallidas, 2 ignoradas** (incluye 57 de audio, 62 de `db::tests` y 51 de `sync::tests` en los módulos dirigidos); `desktop-ffi` **75 aprobadas, 0 fallidas, 1 ignorada**; CLI y puentes sin fallos. Las pruebas nuevas cubren seek con promoción pendiente, preload tras EOF/DecodeError, ReplayGain sin carrera, listas con enlaces, protocolo de sync v5, emparejamiento y descargas de plugins. |
| M1 · QML aisladas | `python -I scripts/test-quick.py`: **96 aprobadas, 0 fallidas**. |
| M2 · CTest | **3 de 3 suites**. `desktop_startup` **10/10** (incluye entrega grande, drenado hasta EOF y cliente atascado sin bloquear); `desktop_ui` **977 aprobadas, 0 fallidas, 8 omitidas** (shader nativo y fixture opcional); `desktop_smoke` aprobado. |
| M9 · Banco de biblioteca | 3 rondas: p95 **9 ms**, **144,0 fps** (668–687 cuadros), memoria privada de scroll **255,7–258,4 MiB** (pico 260,3–262,4), primera portada escrita 1 463–2 239 ms, última 1 587–2 336 ms, índice y portadas listos 2 015–2 988 ms, primer cuadro 1 020–1 289 ms. `lastRow` 124 frente a 135 histórica por diferencia de geometría/DPI, no por regresión de código; sin regresión frente a Olas 5–6. |
| M9 · Banco de Artistas | 3 rondas × 3 escenarios sin fallos. Lento: primer mosaico mediana 61,02 ms (56,96–61,11), portada visible 74,87, reproducir 69,77, biografía verificada 862,03, expandir 18,31, páginas 643,89 / 648,98, volver 51,74; 9 consultas de catálogo y 2 páginas. HTTP 503: 57,69 / 72,68 / 78,24 / volver 46,52; 1 consulta y 0 imágenes. Sin conexión: 58,81 / 76,97 / 75,69 / volver 48,37; 0 consultas. Sin POST. Todas las medianas quedan dentro de los rangos de Ola 5. |
| Binarios Release | `ciacco_desktop.exe` SHA-256 `f040cec4cfe9be2eaa88434b7372a11b233c59df5690c25b3b0d81c18c285838`; `ciacco_ui_tests.exe` `82f073c47c382501c85ab0b8bfdbdae41dece10649bae13af2c6c943118eb5ea`. |

## CI de v5.0.1 y de `main` posterior

- **Etiqueta `v5.0.1` · `e25d1ed4`.** El [run de la etiqueta](https://github.com/dbqp01/ciacco/actions/runs/50976087505) completó las tres suites CTest, la inferencia CLAP con el modelo, el empaquetado de Windows y los jobs de Rust y Android. La [publicación](distribucion.md#descarga-publicada) se recuperó aparte; el run conserva su fallo de publicación.
- **`main` · `3bdf0a13`.** [Rust, Windows y Android aprobados](https://github.com/dbqp01/ciacco/actions/runs/50983169065). Windows pasó las tres suites CTest, 96 pruebas QML aisladas y la verificación del despliegue; no generó una nueva release. El ensayo CLAP de la etiqueta no se repitió en este push. Estos resultados no son escucha física, prueba de una tecla multimedia real ni aceptación en un Android físico.

## Evidencia del 19 de diciembre de 2026

**Windows 11 x64 · `workstation-v5-candidate` · `32873af6` · resultado parcial.**
El escritorio y el ejecutor de interfaz se compilaron en Release con Qt 6.12.1
y GCC 15.1.0, desde una copia del commit sin las ediciones locales. M1 se
ejecutó en `a5318d73` con Rust 1.99.1 GNU. Se comprobó que el workspace de
Rust, los scripts y las dependencias de ese pase eran idénticos en ambos
commits. Se usaron perfiles temporales, proveedores simulados y renderizado
offscreen por software salvo donde se indica lo contrario.

| Comprobación | Resultado y límites |
|---|---|
| [M1 · Núcleo, puentes y CLI](../verificacion-v5.md#m1---core-rust-y-cli-workspace-completo) | Formato y Clippy aprobados. Dos avisos en la dependencia local `cpal`. Cargo registró **514 aprobadas, 0 fallidas, 3 ignoradas**. La [prueba de NTFS](../verificacion-v5.md#detección-de-archivos-en-windows) pasó aparte. Sin ejecutar la consulta pública de artistas ni la inferencia CLAP. |
| Herramientas y controles | Pasaron las 8 pruebas de `scripts/tests/test_dev.py` y las 96 pruebas QML aisladas de `scripts/test-quick.py`. |
| [M2 · CTest](../verificacion-v5.md#m2--escritorio-release-gate-local-de-qt) | **2 de 3 suites aprobadas**. `desktop_startup` pasó sus 7 casos y `desktop_smoke` completó el arranque con radio de prueba. `desktop_ui` registró **829 aprobadas, 6 fallidas y 3 omitidas**. CTest terminó con código 8. |
| Casos omitidos | Pasaron **los tres por separado** con el mismo ejecutor. [Vigilancia](../verificacion-v5.md#detección-de-archivos-en-windows) con `CIACCO_TEST_LIBRARY_WATCH=1`, [álbum remoto y desenfoque](../verificacion-v5.md#álbum-remoto-y-desenfoque-de-la-letra) con proveedor temporal nuevo y escritorio privado de Windows respectivamente. Se pidió D3D11 sin identificar el adaptador. |
| [M4 · Capturas](../producto/diseno.md#capturas-de-referencia) | Diez FLAC silenciosos con LRC. Dos pasadas, con y sin portada sintética, en 1536 × 864 y 960 × 620. **104 capturas**, 26 por combinación. Los seis pasos de búsqueda, selección, letra, salto, retorno y tema claro con movimiento reducido pasaron en las cuatro ejecuciones. Sin salida física, medición de GPU, lector de pantalla ni DPI mixto. |
| [M5 · Despliegue](../verificacion-v5.md#m5--empaquetado-windows-no-publica) | La comprobación de módulos Qt del CI pasó sobre 98 archivos y las importaciones del ejecutable. `package.py --verify-only` verificó el arranque aislado. `windeployqt` buscó bibliotecas en `PATH`, no encontró `dxcompiler.dll` ni `dxil.dll` y omitió traducciones por falta de `translations/catalogs.json`. Sin instalador ni firma. |
| [M8 · Proveedor de ejemplo](../integraciones/proveedores.md#comprobar-el-ejemplo-sin-reproducir-audio) | La CLI de pruebas rechazó la búsqueda con `defaultEnabled: false`. En un segundo perfil con el ejemplo habilitado, devolvió `toma-1`, una página siguiente vacía y `audio/wav` al resolver. El ID desconocido falló. Sin peticiones de audio. |
| Cuenta y cola | Pasaron la [lectura de cuenta](../../desktop/tests/quick/tst_native_account_library.qml) y las [pruebas de Anterior, inserción y descarga](../../desktop/tests/quick/tst_functional_regressions.qml). Se probaron denegación, reintento y respuesta tardía con servicios de prueba. Sin cuenta externa. |
| Sitio independiente | `npm ci` y `npm run build` generaron la página estática. El [diagnóstico aislado](../../website/README.md#cómo-repetir-la-revisión-de-tipos-sin-tocar-el-proyecto) con `@astrojs/check` 0.9.12 y TypeScript 5.9.3 revisó 25 archivos sin errores, con dos sugerencias por parámetros sin usar en [Lyrics.astro](../../website/src/components/Lyrics.astro). Estas herramientas aún no forman parte del lockfile del sitio. |

### Fallos de la suite de interfaz

Las repeticiones de diagnóstico usaron copias temporales de las pruebas.
Sus resultados sirven para localizar el problema. **Ese pase falló en `32873af6`**. Se conserva para reproducir el diagnóstico, no como estado de `main`; para el resultado integrado, consulta la sección anterior.

| Recorrido | Qué se observó | Qué comprobar antes de cerrar |
|---|---|---|
| [Géneros y favoritas](../../desktop/tests/quick/tst_local_collections.qml) | La prueba activa «Ver canciones» en un estado transitorio. Al cargarse «Sin género», no aparece `songLove`. | En la copia pasó al elegir el grupo, comprobar el ID de la pista, entrar en Canciones por teclado y verificar la favorita al volver. |
| [Cola y radio](../../desktop/tests/quick/tst_plugin_native_flow.qml) | La prueba espera tres filas. Hay cinco con la [radio simulada](../../desktop/tests/fixtures/native_music_source.py). | Pasó al comprobar las tres rutas originales en orden y esperar después `radio-a` y `radio-b`. Conservar las comprobaciones de cancelación, reintento y letras. |
| [Barra lateral](../../desktop/tests/quick/tst_sidebar.qml) | La prueba de `sources` espera «Fuentes». La ventana se identifica como «Plugins». | Confirmar nombre y destino juntos. Al cambiar solo la expectativa de texto, la suite de la barra pasó. |
| [Controles de plugins](../../desktop/tests/quick/tst_plugin_controls.qml) · **2 casos** | Ambos buscan «Reproducir Nube» y no llegan a activar el control. | Con «Reproducir ahora: Nube» pasaron la cancelación, la recuperación del foco y la espera de una operación ya confirmada. |
| [Ajustes](../../desktop/tests/quick/tst_settings.qml) | En 960 × 620, `test_silent_samples_are_opt_in` falla al comprobar la posición de «Luz y movimiento». Por separado pasó. | Repetir tras recorrer las demás secciones. Comprobar que el encabezado llegue al borde superior y que la vista previa solo se active a petición. Mantener abierta la causa de la diferencia. |

Con [M2](../verificacion-v5.md#m2--escritorio-release-gate-local-de-qt) configurado,
repite cada archivo desde la raíz y conserva el informe de la suite completa.

```powershell
python -I scripts/dev.py ui local_collections --build-dir target/qt-release
python -I scripts/dev.py ui plugin_native_flow --build-dir target/qt-release
python -I scripts/dev.py ui sidebar --build-dir target/qt-release
python -I scripts/dev.py ui plugin_controls --build-dir target/qt-release
python -I scripts/dev.py ui settings --build-dir target/qt-release
```

**Otros diagnósticos.** Qt avisó de una dependencia circular en el texto
del [asistente de letras](../../desktop/qml/components/LyricsAssistant.qml),
enteros sin valor en la [bienvenida](../../desktop/qml/views/OnboardingJourney.qml)
y señales ausentes en dobles de prueba. En las cuatro ejecuciones M4 el
adaptador offscreen solo indicó que no admite `raise()`. El
[script histórico de Audius](../verificacion-v5.md#m8--plugins) falló con el
proveedor desactivado. Ese resultado es independiente de las seis pruebas
de interfaz y de los casos de `sessionOnly` que pasaron en M1.

| Binario Release de `32873af6` | SHA-256 |
|---|---|
| `ciacco_desktop.exe` | `414542cc395199e5c437176ff7f0da2a81ad37ef07ec6fb57029a6fe3123a5d7` |
| `ciacco_ui_tests.exe` | `b76c06d7f94f0f3395f8829e6fe2c736745010fda69ffd027e118ec953e79d4b` |
