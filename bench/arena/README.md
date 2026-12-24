# Comparativa de composición en Windows

Ensayo de la escena «Flores» de la [maqueta](../rust-renderer/README.md).
Cada motor compone la portada redondeada, luz ambiental, textos, controles y
progreso a partir de las mismas imágenes RGBA y rectángulos. La letra cambia
de posición y opacidad con el tiempo sintético. El banco comparte el trabajo
de rasterizar las cadenas conocidas. No compara motores tipográficos ni valida
la forma de cachear una colección completa.

| Binario | Implementación |
|---|---|
| `d2d` | Direct2D con destino HWND acelerado |
| `d2d-dxgi` | Direct3D 11 + swap chain DXGI `FLIP_DISCARD` + `ID2D1DeviceContext`; libera las copias CPU tras subir texturas |
| `wgpu-ui` | wgpu sobre DirectX 12 con shader WGSL |
| `femto` | FemtoVG y OpenGL sobre WGL |
| `tiny` | tiny-skia en CPU y presentación con softbuffer |
| `qt-painter` | QPainter sobre QImage en CPU y softbuffer. El escritorio del producto usa Qt Quick y se verifica aparte. |
| `qtquick` | `QQuickWindow` + `QQuickItem` con nodos `QSGSimpleTextureNode` sobre D3D11. Aísla el scene graph de Qt Quick; no carga el árbol QML del producto. |
| `macro-ui` | Macroquad con ventana propia y temporizador para despertar el bucle bloqueante. Las demás variantes usan winit. |
| [`rust-shell`](rust-shell/README.md) | Prototipo vertical con `ciacco-core`, audio real, biblioteca virtualizada, portadas, letras, DirectWrite y Direct2D sobre DXGI. No es una variante de la escena aislada. |

## Reproducir

Desde la raíz en PowerShell 7. Usar el kit local Qt 6.12.1 y MinGW 15.1.
La comparación tiene un workspace y un lockfile propios. No requiere instalar
herramientas en el reproductor. Las pruebas de tipografía leen Segoe UI,
Segoe UI Bold y Segoe MDL2 Assets de Windows.

```powershell
Set-Location bench/arena
$env:PATH = "C:\Qt\Tools\mingw1510_64\bin;C:\Qt\6.12.1\mingw_64\bin;$env:PATH"
cargo fmt --all -- --check
cargo clippy --release --workspace --locked --all-targets -- -D warnings
cargo test --release --workspace --locked
cargo build --release --workspace --locked
$engines = 'qt-painter','d2d','d2d-dxgi','qtquick','tiny','femto','wgpu-ui','macro-ui'
./measure.ps1 -Engines $engines -Preview
./measure.ps1 -Engines $engines
```

`-Preview` guarda imágenes del cliente en pausa y en movimiento para las dos
orientaciones. Cada ventana de prueba queda temporalmente encima de las demás.
No interactuar con ella. Revisar las imágenes antes de clasificar. El archivo
`summary.csv` incluye hash del ejecutable e incumplimientos por ronda.
`medians.csv` aplica los cortes numéricos a las medianas. Una columna
`exceeded` vacía deja pendiente el juicio visual. Cada CSV de cuadros marca
el inicio del ciclo y el tiempo de la llamada de dibujo. Esta última puede
devolver el control antes de presentar y no se usa para clasificar.

## Corte fijado antes de medir

Presupuesto exploratorio elegido para esta máquina y esta escena sin núcleo.
Se exige cumplir **todos** los criterios. Si nadie pasa, no hay ganador.

- Inspección visual a 1120 × 700 y 420 × 820. Conservar portada, fondo con
  luz y acento, iconos, controles, tiempos y el verso activo legible sin recortes.
  Comprobar también que la letra y el progreso cambian durante el recorrido.
- Mediana de tres procesos nuevos, en pausa y en movimiento, hasta 64 MiB
  privados y 80 MiB residentes. Priorizar memoria privada en movimiento.
- Pausa por debajo del 1 % de un núcleo lógico y sin cuadros periódicos tras
  estabilizar. En movimiento, hasta 35 % de un núcleo, al menos 54 cuadros/s
  de los 60 solicitados y p95 entre cuadros de hasta 25 ms. Registrar las
  rondas individuales y señalar las que incumplan aunque la mediana pase.
- El orden entre clasificados lo determina la memoria privada en movimiento,
  después CPU activa. La memoria de GPU y los cuadros que llegaron al monitor
  requieren instrumentación adicional. Un clasificado solo avanza a otra prueba.

## Método

Usar Windows x64, Rust GNU, PowerShell 7 y las fuentes Segoe de Windows. Trabajar
en Release sin otras compilaciones ni audio. Mantener el escritorio visible y
libre durante la prueba. El script mueve solo las ventanas que abre, verifica
nueve puntos del cliente y rechaza exposiciones o dimensiones incorrectas.
Las capturas se toman en procesos separados. Las corridas de medición rotan
el orden inicial, duran 20 s y guardan los CSV en una carpeta nueva bajo
`out/` (ignorada por Git).

Por proceso se mide CPU durante unos cinco segundos en cada fase, empezando
aproximadamente a los 2 y 12 s desde la aparición de la ventana. La memoria
se lee al final de cada intervalo. Se comprueba el desfase entre la aparición
de la ventana y el cierre para rechazar arranques lentos. El reloj interno controla
la pausa inicial de 10 s y los 10 s de animación. El p95 usa el rango más
próximo por exceso de los intervalos entre marcas de la fase activa. La tasa
es el número de llamadas de dibujo de esa fase dividido por diez.

La VRAM observada es la suma de `DedicatedUsage` y `SharedUsage` del contador
`GPUProcessMemory` de Windows para el PID durante cada fase. Una celda vacía
significa que el contador no expuso instancia para ese proceso; no se convierte
en cero en `medians.csv`. La cuota dedicada es información del driver, no una
medida de memoria física de la aplicación.

## Resultado del corte

Medido el 23 de diciembre de 2026 en la máquina de referencia. El detalle, los
rangos, la aplicación real y sus límites están en el
[registro de resultados](../../docs/verificacion/resultados.md#interfaz-rust-frente-a-qt-quick--23-de-diciembre-de-2026).
Tres procesos nuevos por motor, rotando el orden inicial:

| Mediana | Privada en pausa / activa | Residente activa | VRAM dedicada activa | CPU activa | FPS / p95 | Veredicto |
|---|---:|---:|---:|---:|---:|---|
| `qt-painter` | 14,20 / 14,51 MiB | 29,54 MiB | contador CPU ausente | 28,61 % | 60 / 17,16 ms | Pasa |
| `d2d-dxgi` | 61,73 / 61,65 MiB | 51,64 MiB | 16,54 MiB | 7,44 % | 60 / 17,17 ms | Pasa |
| `d2d` | 64,80 / 63,41 MiB | 50,72 MiB | 16,60 MiB | 2,47 % | 60 / 17,20 ms | Supera 64 MiB privados en mediana de pausa |
| `qtquick` | 66,79 / 67,58 MiB | 66,41 MiB | 19,30 MiB | 13,61 % | 62,6 / 21,16 ms | Supera 64 MiB privados; una ronda superó 1 % en pausa |

El benchmark aislado no incluye el modelo QML del escritorio ni una biblioteca.
`qt-painter` es la referencia de bajo consumo de memoria; `d2d-dxgi` es el
candidato propio en Rust que cumple todos los cortes. Esta clasificación no
autoriza por sí sola una migración completa.

La primera [prueba integrada](rust-shell/README.md) conecta el núcleo real y
un perfil sintético de 416 pistas. Queda en ~76 MiB privados en reproducción,
mientras el escritorio Qt equivalente usa 295–321 MiB. Retener las 104
portadas a resolución completa añade 234 MiB y devuelve el consumo a ~312 MiB;
la caché redimensionada y acotada es imprescindible. El prototipo sostiene
60,0 FPS pero a 144 Hz se queda en ~109 FPS y aún no cubre todas las vistas y
efectos.

Se excluyen del alcance biblioteca, decodificación de audio, sincronización
LRC real, teclado accesible, escritura compleja, efectos de Sinestesia,
dispositivos y consumo a largo plazo. Qt sigue siendo la referencia del producto.
