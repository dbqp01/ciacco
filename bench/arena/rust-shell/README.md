# Prototipo integrado Rust · Ciacco

Prueba vertical para comprobar si el ahorro de memoria de Direct2D sobrevive
al conectar el núcleo real, una biblioteca grande, texto dinámico, portadas,
letras y reproducción de audio. No es todavía un sustituto del escritorio Qt.

## Qué integra

- `CiaccoCore::boot_desktop` con `ciacco-core`, SQLite, `SettingsStore`,
  `Database`, `Player`, `AudioEngine` y el parche CPAL `vendor/cpal` del repo.
- Carga de 416 pistas reales de un perfil sintético en un hilo de trabajo.
- Lista virtualizada: solo pide y decodifica las portadas visibles más la
  portada grande de Now Playing, en otro hilo. Las miniaturas se redimensionan
  a 68 px y la portada grande a 463 px para 1920 × 1080.
- Render propio Rust sobre D3D11 + DXGI `FLIP_DISCARD` + Direct2D
  (`ID2D1DeviceContext`) y texto dinámico con DirectWrite.
- Caché FIFO acotada a 256 disposiciones de texto. Evita reconstruir la
  tipografía visible en cada cuadro con ~3,5 MiB de coste frente a no cachear;
  una caché sin límite de toda la biblioteca costaba ~11 MiB.
- Portada y pistas en la biblioteca, «En reproducción», progreso y barras
  alimentadas por niveles reales del motor, letra local obtenida por el
  contrato de integraciones del núcleo, pausa y parada de redibujado.
- Presupuesto lógico de texturas configurable (24 MiB por defecto). Al
  superarlo se libera una entrada ya cargada; la política fina de reemplazo
  aún no es LRU.

## Compilar y medir

Desde la raíz, con Rust GNU estable. El prototipo tiene workspace y lockfile
propios; no entra en el workspace de producto. El `[patch.crates-io]` local
apunta a `vendor/cpal` y puede comprobarse con `cargo tree -i cpal`.

```powershell
Push-Location bench/arena/rust-shell
$env:CARGO_TARGET_DIR = (Resolve-Path ..\..\..\).Path + "\target"
cargo build --release --locked
cargo clippy --lib --locked -- -D warnings
cargo test --lib --locked render::tests
cargo tree --locked -i cpal
Pop-Location
```

El binario queda en `target/release/ciacco-rust-shell.exe`. Para el benchmark
se usa un perfil sintético ya indexado con 416 pistas y 104 portadas. Se puede
generar con `bench/windows-memory.ps1`; las pruebas integradas no usan el perfil
personal.

```powershell
./bench/arena/measure-integrated.ps1 `
  -Executable target/release/ciacco-rust-shell.exe `
  -Profile target/bench-memory-<id>/profile-art `
  -Rounds 3 -Width 1920 -Height 1080 `
  -ExpectedTracks 416 -ExpectedMinCovers 100
```

`measure-integrated.ps1` copia el perfil a una carpeta nueva por ronda, lanza
la app con audio real y volumen 0, verifica que la posición avance y que la
pausa la retenga, registra CPU privada/residente, VRAM dedicada/compartida y
los contadores del render. `-Capture` guarda las cuatro vistas de comprobación
en `out/integrated-<id>/round-*/captures/`. `-Fps N` fija la rejilla de
presentación (60 por defecto).

Modo interactivo: `--profile <carpeta> --width 1120 --height 700`. Rueda o
flechas desplazan la lista, Enter reproduce la primera pista, Espacio pausa o
reanuda, L alterna biblioteca/Now Playing y Escape cierra.

## Resultado

Ver el [corte integrado](../../../docs/verificacion/resultados.md#prueba-integrada-en-rust--23-de-diciembre-de-2026).
Resumen de tres rondas a 1920 × 1080 con audio y 104 portadas en caché:

| Fase | Privada mediana | Residente | VRAM dedicada | CPU de un núcleo | FPS |
|---|---:|---:|---:|---:|---:|
| Biblioteca en reposo | 62,43 MiB | 56,93 MiB | 25,31 MiB | 0 % | ~1 |
| Scroll de 416 pistas | 70,36 MiB | 62,90 MiB | 26,89 MiB | 23,45 % | 69,9¹ |
| En reproducción | **76,23 MiB** | 70,47 MiB | 29,12 MiB | 13,55 % | 60,0 |
| Pausa | 76,75 MiB | 71,08 MiB | 29,13 MiB | 0 % | 0 cuadros |

La prueba con caché ingenua de las 104 portadas a 768 × 768 añadió 234 MiB y
subió el proceso a ~312 MiB. La caché acotada de miniaturas es una condición
necesaria para conservar el ahorro.

¹ El scroll programa 60 cuadros/s. El contador incluye los redibujados extra
provocados por la llegada de portadas mientras se desplaza; por eso marca ~70.

Con `-Fps 144` el prototipo no sostuvo el refresco: alcanzó 109,1 FPS en
reproducción (19,75 % de CPU) y 102,8 FPS en scroll (40,19 %). Qt Quick en su
ronda de referencia produjo 110,55 FPS en reproducción (19,95 % de CPU) con
una interfaz más completa. La memoria no cambió a 144 Hz, pero la fluidez y la
CPU por cuadro aún requieren trabajo antes de igualar al escritorio actual.

## Límites actuales

- Es una porción, no el escritorio completo: faltan Inicio, Álbumes, Artistas,
  Búsqueda, Cola, EQ, Ajustes, Studio, fuentes remotas y las animaciones
  Sinestesia/Lava/Rorschach del QML real.
- No están probados lector de pantalla, IME, teclado multimedia físico,
  arrastre, multi-monitor, DPI mixto, bandeja, updater, plugins remotos ni
  recuperación de dispositivo gráfico perdido.
- El texto usa DirectWrite y una caché acotada de disposición. A 60 Hz se
  sostuvieron 59,96–60,10 FPS; a 144 Hz no se alcanza el refresco. El coste por
  cuadro y la cadencia a 144 Hz aún no igualan a Qt.
- La pausa deja de redibujar (0 cuadros en las tres rondas) y midió 0–0,42 %
  de un núcleo. No se probó todavía minimizar/restaurar la ventana ni el cierre
  durante trabajos asíncronos.
