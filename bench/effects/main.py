"""Ciacco desktop effects bench.

Runs the main visual effects on Qt 6.12 QML (via PySide6, same Qt Quick engine
the C++ app would use) and records frame pacing, CPU and private memory.

This is a measurement harness, not the shipping app. QML is the deliverable;
Python only drives the process and collects numbers.
"""

from __future__ import annotations

import argparse
import json
import math
import os
import statistics
import sys
import time
from pathlib import Path

import psutil
import PySide6
from PySide6.QtCore import Qt, QTimer, QUrl
from PySide6.QtGui import QGuiApplication, QSurfaceFormat
from PySide6.QtQml import QQmlApplicationEngine, QQmlComponent
from PySide6.QtQuick import QQuickWindow

HERE = Path(__file__).resolve().parent


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser()
    p.add_argument("--scene", choices=["bloom", "glass", "karaoke", "float", "blank"], default="bloom")
    p.add_argument("--width", type=int, default=1536)
    p.add_argument("--height", type=int, default=864)
    p.add_argument("--warmup", type=float, default=2.0)
    p.add_argument("--duration", type=float, default=8.0)
    p.add_argument("--glass-count", type=int, default=9)
    p.add_argument("--python-audio", action="store_true")
    p.add_argument("--out", type=Path, default=HERE / "out")
    return p.parse_args()


def main() -> int:
    args = parse_args()
    args.out.mkdir(parents=True, exist_ok=True)

    # Required for the transparent floating window.
    QQuickWindow.setDefaultAlphaBuffer(True)
    fmt = QSurfaceFormat()
    fmt.setAlphaBufferSize(8)
    fmt.setDepthBufferSize(24)
    fmt.setStencilBufferSize(8)
    QSurfaceFormat.setDefaultFormat(fmt)

    t0 = time.perf_counter()
    app = QGuiApplication(sys.argv)

    engine = QQmlApplicationEngine()
    engine.warnings.connect(lambda warnings: [print(w.toString(), file=sys.stderr) for w in warnings])
    ctx = engine.rootContext()
    ctx.setContextProperty("benchWidth", args.width)
    ctx.setContextProperty("benchHeight", args.height)
    ctx.setContextProperty("benchScene", args.scene)
    ctx.setContextProperty("benchGlassCount", args.glass_count)
    ctx.setContextProperty("benchPythonAudio", args.python_audio)

    engine.load(QUrl.fromLocalFile(str(HERE / "qml" / "Main.qml")))
    if not engine.rootObjects():
        print("QML failed to load", file=sys.stderr)
        return 2
    root = engine.rootObjects()[0]
    window = root if isinstance(root, QQuickWindow) else root.findChild(QQuickWindow)
    if window is None:
        print("No QQuickWindow found", file=sys.stderr)
        return 2

    # Keep the measured window visible over the terminal: an occluded window
    # lets D3D11 skip present work and CPU numbers stop being comparable.
    window.setFlag(Qt.WindowStaysOnTopHint, True)
    window.show()
    window.raise_()
    window.requestActivate()

    target = window
    floating = None
    if args.scene == "float":
        component = QQmlComponent(engine, QUrl.fromLocalFile(str(HERE / "qml" / "FloatingWindow.qml")))
        floating = component.create()
        if floating is None:
            print(component.errorString(), file=sys.stderr)
            return 3
        floating.show()
        target = floating

    proc = psutil.Process()
    proc.cpu_percent(None)
    frames: list[tuple[float, float]] = []  # (timestamp, delta)
    cpu_samples: list[float] = []
    ram_samples: list[float] = []
    last = [None]
    first_frame = [None]

    def on_frame() -> None:
        now = time.perf_counter()
        if first_frame[0] is None:
            first_frame[0] = now
        if last[0] is not None:
            dt = now - last[0]
            if 0.0 < dt < 0.5:
                frames.append((now, dt))
        last[0] = now

    target.afterAnimating.connect(on_frame)

    # Python-driven audio bands: measures binding overhead at 60 Hz.
    audio_timer = None
    if args.python_audio:
        audio_timer = QTimer()
        audio_timer.setInterval(16)

        def audio_tick() -> None:
            t = time.perf_counter() - t0
            root.setProperty("kick", 0.5 + 0.5 * math.sin(t * 7.1))
            root.setProperty("low", 0.5 + 0.5 * math.sin(t * 1.7 + 1.0))
            root.setProperty("mid", 0.5 + 0.5 * math.sin(t * 3.3 + 2.0))
            root.setProperty("high", 0.5 + 0.5 * math.sin(t * 11.0 + 3.0))

        audio_timer.timeout.connect(audio_tick)
        audio_timer.start()

    measure_start = [None]
    screenshot_done = [False]
    finished = [False]

    def set_stats(force: bool = False) -> None:
        now = time.perf_counter()
        if measure_start[0] is None and first_frame[0] is not None:
            measure_start[0] = first_frame[0] + args.warmup
        recent = [dt for ts, dt in frames if measure_start[0] is not None and ts >= measure_start[0]]
        recent = recent[-1200:]
        if len(recent) >= 10:
            fps = len(recent) / sum(recent)
            ordered = sorted(recent)
            p50 = ordered[int(len(ordered) * 0.50)] * 1000
            p95 = ordered[int(len(ordered) * 0.95)] * 1000
        else:
            fps = p50 = p95 = 0.0
        cpu = proc.cpu_percent(None)
        ram = proc.memory_info().private / (1024 * 1024)
        if measure_start[0] is not None and now >= measure_start[0]:
            cpu_samples.append(cpu)
            ram_samples.append(ram)
        text = (
            f"Qt {PySide6.__version__}  |  {args.scene}  |  "
            f"FPS {fps:5.1f}  p50 {p50:5.2f} ms  p95 {p95:5.2f} ms  |  "
            f"CPU {cpu:4.1f}%  RAM {ram:5.0f} MB"
        )
        root.setProperty("statsText", text)

    stats_timer = QTimer()
    stats_timer.setInterval(500)
    stats_timer.timeout.connect(set_stats)
    stats_timer.start()

    suffix = args.scene
    if args.scene == "glass":
        suffix += f"-glass{args.glass_count}"
    if args.python_audio:
        suffix += "-pyaudio"
    scale = os.environ.get("QT_SCALE_FACTOR", "")
    if scale:
        suffix += f"-scale{scale}"
    shot_path = args.out / f"{suffix}.png"
    json_path = args.out / f"{suffix}.json"

    def take_shot() -> None:
        if screenshot_done[0] or finished[0]:
            return
        screenshot_done[0] = True
        image = target.grabWindow()
        image.save(str(shot_path))

    def finish() -> None:
        if finished[0]:
            return
        finished[0] = True
        stats_timer.stop()
        if audio_timer is not None:
            audio_timer.stop()
        if measure_start[0] is not None:
            measured = [dt for ts, dt in frames if ts >= measure_start[0]]
        else:
            measured = [dt for _, dt in frames]
        if not measured:
            print("no frames measured", file=sys.stderr)
            app.quit()
            return
        ordered = sorted(measured)
        dpr = target.devicePixelRatio()
        result = {
            "scene": args.scene,
            "qt": PySide6.__version__,
            "glass_count": args.glass_count if args.scene == "glass" else None,
            "python_audio": args.python_audio,
            "logical_size": [args.width, args.height],
            "device_pixel_ratio": dpr,
            "physical_size": [round(args.width * dpr), round(args.height * dpr)],
            "frames": len(measured),
            "fps_mean": round(len(measured) / sum(measured), 2),
            "fps_p05": round(1.0 / ordered[int(len(ordered) * 0.95)], 2),
            "frame_ms_p50": round(statistics.median(measured) * 1000, 3),
            "frame_ms_p95": round(ordered[int(len(ordered) * 0.95)] * 1000, 3),
            "frame_ms_p99": round(ordered[int(len(ordered) * 0.99)] * 1000, 3),
            "frame_ms_max": round(ordered[-1] * 1000, 3),
            "cpu_percent_mean": round(statistics.mean(cpu_samples), 2) if cpu_samples else None,
            "cpu_percent_max": round(max(cpu_samples), 2) if cpu_samples else None,
            "ram_private_mb_mean": round(statistics.mean(ram_samples), 1) if ram_samples else None,
            "ram_private_mb_max": round(max(ram_samples), 1) if ram_samples else None,
            "startup_ms": round((first_frame[0] - t0) * 1000, 1) if first_frame[0] else None,
            "screenshot": str(shot_path),
        }
        json_path.write_text(json.dumps(result, indent=2), encoding="utf-8")
        print(json.dumps(result, indent=2))
        app.quit()

    def schedule() -> None:
        start_at = (first_frame[0] if first_frame[0] is not None else time.perf_counter()) + args.warmup
        delay_shot = max(0.0, (start_at + 1.0 - time.perf_counter()) * 1000)
        delay_end = max(0.0, (start_at + args.duration - time.perf_counter()) * 1000)
        QTimer.singleShot(int(delay_shot), take_shot)
        QTimer.singleShot(int(delay_end), finish)

    # Wait until the first frame has been produced before scheduling.
    poll = QTimer()
    poll.setInterval(50)

    def check() -> None:
        if first_frame[0] is not None:
            poll.stop()
            schedule()

    poll.timeout.connect(check)
    poll.start()

    rc = app.exec()
    if floating is not None:
        floating.close()
    return rc


if __name__ == "__main__":
    raise SystemExit(main())
