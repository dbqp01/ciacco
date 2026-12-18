# Ciacco v5 · Candidata de Windows

Esta compilación local no crea una etiqueta ni habilita publicación. El objetivo de 5.0.0 es el escritorio Windows; el APK de producción y el hardware Android tienen gates aparte.

## Funciones y límites

| Área | Comportamiento de esta candidata | Límite que no debe anunciarse como resuelto |
|---|---|---|
| Audio | Motor compartido y decodificador Opus incluido. El archivo Ogg de ensayo se genera de una onda sintética y se prueba sin depender de un reproductor externo. | No asumir WMA ni todos los perfiles de Bluetooth o cambios de dispositivo por pasar un smoke. |
| Biblioteca | La cola y el acceso local no se reinician al apagar Internet. Se pueden ver los proveedores instalados sin consultarlos. | Los proveedores externos pueden requerir un servicio, licencia o cuenta distinta. La presencia de una ficha no acredita el acceso. |
| Letras | LRCLIB permite revisar versiones que coinciden con la grabación. Una elegida entra a Studio como borrador y se puede exportar una copia `.lrc`, sin reemplazar otra letra. | TTML se lee, no se exporta. No asumir que un modelo transcribe con precisión en todos los idiomas. |
| Modelos | Preparar modelos es una acción en Letras e IA. Buscar, usar Studio o recuperar una letra no inicia por su cuenta una descarga del motor. | La GPU, memoria y calidad de cada modelo requieren una medición independiente. Qwen y Sylla no se incluyen. |
| Red | Internet está activo por defecto; el primer inicio lo explica sin pedir activar un permiso. Ajustes → Integraciones → Acceso a Internet permite desconectarlo y recuerda la decisión. Se conservan las funciones locales. | La sincronización de esta entrega usa red local; no abre un puerto WAN automáticamente para el servidor HTTP. |
| Entrega | La compilación nativa se empaqueta localmente. El actualizador compara versiones y remite a la publicación para instalar manualmente. | El instalador local no está firmado; registro, actualización real, coexistencia con v4 y desinstalación requieren un Windows desechable. |

## Repetir la verificación

Con el entorno Qt/MinGW de [Verificación](verificacion-v5.md), en la raíz del repositorio:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build -p desktop-ffi --release --locked --offline
cmake -S desktop -B desktop/build-release-features -G Ninja `
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_PREFIX_PATH="$env:QT_ROOT_DIR" `
  -DCIACCO_UI_TESTS=ON -DBUILD_TESTING=ON
cmake --build desktop/build-release-features --parallel 2
ctest --test-dir desktop/build-release-features --output-on-failure --no-tests=error
python -I scripts/windows/package.py desktop/build-release-features/ciacco_desktop.exe --verify-only
```

En una máquina con GPU y salida de audio reales, repite el arranque con un perfil temporal y medios sintéticos. Para separar los resultados, registra si la prueba no usa salida de audio, si Qt usa rasterizado por software y si falta comprobar la escucha o el cambio físico de dispositivo.
