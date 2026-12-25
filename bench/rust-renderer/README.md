# Now Playing en Rust · maqueta para Windows

## Recorrido local

Desde la raíz, en PowerShell 7 para Windows, con Rust GNU x64, enlazador
MinGW, Cargo, rustfmt, Clippy, una sesión gráfica y las fuentes Segoe UI,
Segoe UI Bold y Segoe MDL2 Assets. Conservar las tres portadas en
`bench/mock/assets`. No requiere Qt, FFmpeg, Android ni el perfil del usuario.

```powershell
git status -sb -uall
git log -1 --oneline
./bench/rust-renderer/check.ps1
cargo run --manifest-path bench/rust-renderer/Cargo.toml --release --locked
```

El [script](check.ps1) ejecuta formato, Clippy, pruebas y build. Localiza el
ejecutable por la salida de Cargo, imprime SHA-256 y comprueba que cada PNG
se abre y tiene la orientación esperada. Revisar ambos archivos en el nuevo
`%TEMP%/ciacco-mock-<GUID>/{horizontal,vertical}`. Deben verse Flores,
la portada, 1:16 de 3:24 y «Vuelve a temblar la luz» sin controles cortados.

El [manifiesto](Cargo.toml) y el [lockfile](Cargo.lock) forman un workspace
aislado. Usa Release de Cargo en `bench/rust-renderer/target/release` por
defecto. Las pruebas de la raíz no lo incluyen. El [workspace de producto](../../Cargo.toml)
usa su propio `Cargo.lock`, LTO thin, una unidad de generación y símbolos
eliminados. Antes de enlazar audio, integrar en el workspace de producto o
preservar su parche [CPAL WASAPI](../../vendor/cpal/CIACCO-PATCH.md) y verificar
con `cargo tree -i cpal` que se resuelve `vendor/cpal` desde el consumidor.

### Comprobación visible

1. Dejar la ventana inicial quieta para medir pausa. Reanudar, esperar un cambio
   de verso, pausar y comprobar que el tiempo se mantiene al menos seis segundos.
2. Pulsar un verso anterior y verificar tiempo, resaltado y pausa. Abrir Cola,
   elegir Pastel Room y comprobar portada, letra y 0:00 de 3:09.
3. Estrechar la ventana hasta apilar portada y letra. Debe conservar la pista.
   Repetir los controles de teclado con foco y registrar el método de entrada.

Atajos previstos, pendientes de confirmar con teclado físico según el
[registro](../../docs/verificacion/resultados.md#maqueta-rust--23-de-diciembre-de-2026).
Espacio pausa o reanuda el reloj simulado. Las flechas avanzan o retroceden
cinco segundos. Arrastra la barra o pulsa un verso para saltar. Tab alterna
letra y cola, R repite la pista. Los favoritos duran hasta cerrar la ventana.
Para guardar una captura en el directorio actual y salir, añade `--capture`
tras `--` (sobrescribe `ciacco-mock.png`).

Macroquad dibuja la escena con tres portadas del banco y versos de muestra.
La ventana vertical prueba la distribución en Windows. Sin audio, dispositivos,
perfil, núcleo ni shader Lava. La maqueta redibuja incluso en pausa.

### Coste de la pausa

Con una única maqueta visible, sin interacción, ejecutar en otra consola.
Tras cinco segundos de espera se toman tres intervalos consecutivos del mismo
proceso. CPU se expresa como porcentaje de un núcleo lógico y la memoria se
lee al final de cada intervalo. Repetir con procesos nuevos para comparar cambios.

```powershell
$p = Get-Process -Name ciacco-mock
if (@($p).Count -ne 1) { throw 'Se requiere una maqueta' }
Start-Sleep -Seconds 5
1..3 | ForEach-Object {
    $p.Refresh()
    $cpu = $p.TotalProcessorTime
    $timer = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 5
    $p.Refresh()
    [pscustomobject]@{
        CPU_pct_un_nucleo = [math]::Round(100 * ($p.TotalProcessorTime - $cpu).TotalSeconds / $timer.Elapsed.TotalSeconds, 2)
        Privada_MiB = [math]::Round($p.PrivateMemorySize64 / 1MB, 2)
        Residente_MiB = [math]::Round($p.WorkingSet64 / 1MB, 2)
    }
}
```

## Comparación futura

Este protocolo prepara una comparación exploratoria con el escritorio Qt Release.
La maqueta aún no permite medir paridad con el producto ni decidir una migración.
Sus límites funcionales se describen en los [contratos del renderer](../../docs/desarrollo/contratos-renderer.md).

### Preparación común

- Registrar revisión, cambios locales, hash de cada ejecutable, compilador y perfil
  Release; usar la misma máquina, GPU, controlador, energía, resolución, escala,
  refresco y estado de efectos. Ventanas visibles y expuestas, sin cargas rivales.
- Usar entradas y recorrido equivalentes: fixture sintético `art` del
  [banco de Windows](https://github.com/dbqp01/ciacco/blob/473bc137/bench/README.md#medir-la-memoria-del-escritorio-real-en-windows),
  416 pistas y 104 portadas; perfiles temporales separados y nuevos por proceso.
  Igualar tamaño visible, contenido, orden, animación y tratamiento de imágenes.
- Definir antes de medir inicio y fin de cada fase, calentamiento, duración,
  frecuencia de muestreo y método de instrumentación. Alternar el orden de las
  variantes; realizar al menos tres corridas completas por variante e informar
  mediana y rango, sin mezclar ejecuciones o configuraciones diferentes.
- Mantener constante el trabajo del observador y medir su coste por separado.
  Distinguir primera y segunda apertura en el mismo proceso; no llamarlas caché
  fría del sistema operativo. Conservar resultados y configuración sin datos personales.

### Escenarios progresivos

1. **Ventana y contenido estático:** arranque hasta primer contenido visible y
   reposo. Comprobar tamaño, texto y carátulas equivalentes.
2. **Biblioteca:** primera y segunda apertura de Álbumes y Canciones, seguida de
   scroll con el mismo número y ritmo de eventos. Verificar contenido y posición.
   Tomar muestras antes de consultar, con el catálogo cargado y tras dibujar
   las filas y portadas. Si ambas tareas se solapan, informar el coste conjunto.
   Registrar cuántas pistas están en memoria y cuántas filas se dibujan.
3. **Navegación:** Inicio → biblioteca → Inicio, por proceso y con ciclos iguales;
   medir apertura, cierre y retención tras 10 y 60 segundos.
4. **Animación y efectos:** reproducir una escena equivalente con efectos iguales;
   incluir portadas, letras y Lava con paridad visual; repetir sin efectos como diagnóstico separado. Solo comparar el trabajo que
   ambas implementaciones realmente realizan.
5. **Recorrido integrado:** cuando exista funcionalidad equivalente, medir
   interacción y reproducción con el mismo núcleo y datos, y verificar por separado
   audio, estado, teclado, accesibilidad y corrección visual.

Priorizar memoria privada con paridad visual comprobada. Para cada fase registrar tiempo hasta contenido, intervalos entre cuadros y p95,
CPU del proceso y por núcleo, memoria privada y residente, además de GPU si el
método es comparable. Definir qué evento marca cada cuadro: render terminado,
presentación al sistema y presentación física no son intercambiables. Anotar
cuadros perdidos, errores, diferencias funcionales y límites; no inferir fluidez
visible ni ausencia de cortes de audio de una sola métrica.

### Letra superpuesta en Windows

Aplicar los [casos del contrato](../../docs/desarrollo/contratos-renderer.md#letra-superpuesta).
Fijar aplicación de primer plano, escena, tamaño, pista sintética y tiempos.
Alternar A (apagada), B (una línea fija) y C (sincronizada) en orden ABC,
BCA y CAB. Por variante calentar 10 s, medir 30 s de avance y 30 s en pausa.
Desactivar y muestrear recuperación a 10 y 60 s antes de la siguiente ronda.
Registrar por proceso CPU, memoria privada, GPU y VRAM a 1 Hz. Conservar
los intervalos de presentación de la aplicación en primer plano, p95 y
cuadros perdidos. Para C registrar por verso la diferencia en ms entre
presentación y tiempo previsto en el mismo reloj monotónico, reiniciando
la referencia tras cada salto. Si solo hay tiempos de envío, declararlos.
Marcar métricas sin instrumento como pendientes. Comparar B−A y C−B por
ronda. Fijar presupuestos tras medir A y su variación. Detener la prueba
ante robo de foco, bloqueo de entrada o regresión de reproducción.

### Referencias y límites

El [arnés de biblioteca](https://github.com/dbqp01/ciacco/blob/473bc137/bench/README.md#scroll-y-latencia-del-escritorio-visible-sin-audio)
mide el ejecutable Qt real y su p95 entre cuadros completados por Qt, no la
cadencia física. `windows-memory.ps1` usa escritorio privado y mide rutas y
memoria; no acredita fluidez visible ni sonido. El [banco nativo](../native/README.md)
carga el QML del mock con un driver propio: sirve para aislar costes, no representa
el producto completo. Sus resultados no son una línea base directa para una app
Rust. Antes de comparar, el futuro arnés Rust debe reproducir las condiciones,
carga y definición de cada métrica, o declarar la comparación no válida.

Un resultado de rendimiento solo informa una decisión posterior: no sustituye
pruebas funcionales ni establece un objetivo de migración, plazo o consumo.
