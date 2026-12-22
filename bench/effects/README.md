# Bench de efectos — Qt 6.12 / Qt Quick

Este banco se usó para evaluar Qt Quick antes de migrar el escritorio.
Las escenas son prototipos QML: Python (PySide6) abre la ventana y recoge las
mediciones. Estas cifras no describen el reproductor v5 en ejecución.

**Equipo:** Windows 11 26200, RTX 3050 6 GB, pantalla 1920×1080 @ 125 % (144 Hz).
Qt 6.12.1. Ventana lógica 1536×864 → 1920×1080 físicos salvo donde se indique.

## Escenas

| Escena | Qué prueba |
|---|---|
| `blank` | Suelo de RAM/CPU: una ventana con un rect animado y nada más. |
| `bloom` | 5 pases: orbes procedurales (28), captura a 1/4, blur H, blur V, composite. Bandas simuladas a 60 Hz. |
| `glass` | 45 tarjetas en scroll; 3, 6 o 9 superficies con `ShaderEffectSource` + `MultiEffect` (blur 3–28 px, saturación 1.15–1.45). |
| `karaoke` | Japonés, chino, árabe e inglés; texto horneado una vez y máscara feather de dos texturas; ola de progreso en shader. |
| `float` | Ventana 360×440 transparente, sin marco, always-on-top, tarjeta redondeada, blur 52 px y anillo. |

## Resultados

Medidos con warmup de 2 s y 6–8 s de ventana. `p95` es el percentil 95 del
frame; `RAM` es memoria privada del proceso.

| Escena | FPS medio | p05 fps | p95 frame | RAM | Arranque |
|---|---:|---:|---:|---:|---:|
| blank (suelo) | 142,5 | 137,8 | 7,26 ms | 112,0 MB | 361 ms |
| bloom 1080p | 120,0 | 71,5 | 13,96 ms | 122,2 MB | 393 ms |
| bloom + audio Python 60 Hz | 120,3 | 71,8 | 13,94 ms | 121,3 MB | 398 ms |
| glass 3 superficies | 138,4 | 137,1 | 7,29 ms | 150,3 MB | 399 ms |
| glass 6 superficies | 138,1 | 136,6 | 7,32 ms | 167,6 MB | 392 ms |
| glass 9 superficies | 138,0 | 137,2 | 7,28 ms | 184,3 MB | 421 ms |
| glass 9 @ 2560×1440 | 137,9 | 137,7 | 7,26 ms | 185,5 MB | 400 ms |
| karaoke 1080p | 141,4 | 137,4 | 7,28 ms | 149,0 MB | 490 ms |
| karaoke @ 200 % DPI (960×540 lógicos) | 141,4 | 135,9 | 7,36 ms | 158,6 MB | 403 ms |
| floating player | 142,8 | 136,8 | 7,31 ms | 160,0 MB | 636 ms |

La RAM escala ~6 MB por superficie de cristal (150 → 184 MB de 3 a 9). El
arranque incluye cargar QML y, en `float`, crear dos ventanas; no es el cold
start de la app completa.

**CPU:** el proceso se movió entre ~2 % y ~28 % según escena y run. La medición
no es fiable con ventanas que Windows puede ocluir, así que no se usa como gate.
Los gates de CPU (≤2 % en reposo, ≤5 % en karaoke a 60 fps) necesitan la app
completa con la ventana expuesta y el render capado.

## Lecciones que afectan al diseño

- **Canvas 2D no sirve para la ola de progreso.** Un `Canvas` a 60 Hz con
  `shadowBlur` y un `Timer` de repintado dejó la escena en **14 fps y ~95 % CPU**;
  el mismo `Timer` seguía quemando CPU con el Canvas oculto. La ola pasó a un
  `ShaderEffect` (`wave.frag`): **141 fps** y el coste del Canvas desapareció.
- **El texto del karaoke se hornea, no se rasteriza por frame.** Dos `Text`
  (dim y bright) se capturan una vez con `grabToImage`; un solo shader mezcla
  ambas texturas con la máscara feather. Un `Text` suelto como fuente de
  `ShaderEffect` no produce textura fiable, y apilar shader + textos depende del
  orden de capas. La mezcla de dos texturas elimina ambos problemas.
- **Uniformes escalares en QSB no son fiables.** Varios `property real` en el
  bloque std140 se perdían o se reordenaban. Todos los parámetros van empaquetados
  en `property color` (vec4), que sí funciona.
- **`MultiEffect` mide el blur en relativo.** `blur` va de 0 a 1 sobre `blurMax`;
  para “blur 22 px” hay que usar `blurMax: 64` y `blur: 22/64`.
- **El z-order no era el problema.** Un `ShaderEffect` opaco a `z: 1` tapa
  correctamente un `Text` a `z: 0`; el fallo del karaoke era la composición de
  las capas, no el orden.
- **PySide6 sirve para medir, no para enviar.** El suelo del harness es 112 MB
  (intérprete + Qt). La app C++ no paga ese suelo; el puente Python→QML a 60 Hz
  tampoco existirá (las bandas llegarán por el core Rust).

## Reproducir

En Git Bash para Windows, desde la raíz del repositorio:

```bash
cd bench
python -m venv .venv
.venv/Scripts/pip install PySide6 psutil
cd effects
for f in shaders/*.frag; do
  ../.venv/Scripts/pyside6-qsb --glsl 440 --hlsl 50 --msl 12 -o "$f.qsb" "$f"
done
../.venv/Scripts/python main.py --scene bloom
../.venv/Scripts/python main.py --scene glass --glass-count 9
../.venv/Scripts/python main.py --scene karaoke
QT_SCALE_FACTOR=1.6 ../.venv/Scripts/python main.py --scene karaoke --width 960 --height 540
../.venv/Scripts/python main.py --scene glass --glass-count 9 --width 2048 --height 1152
../.venv/Scripts/python main.py --scene float
```

Cada corrida escribe `out/<escena>.json` y `out/<escena>.png`. La ventana se
mantiene always-on-top para que D3D11 no omita el present y los números sean
comparables.

## Límites

- Es un bench de efectos, no la app: no incluye biblioteca, audio real, FFI ni
  el resto del shell.
- El caso 2560×1440 usa una ventana mayor que la pantalla; `grabWindow()` captura
  la superficie completa y el render es a esa resolución, pero no se ve entera.
- El arranque de `float` incluye la ventana principal del harness.
- Los PNG son capturas del contenido de la ventana, no del compositor.
