#!/usr/bin/env python3
"""Mock funcional de Ciacco sobre Qt Quick 6.12 (PySide6).

Mide FPS, frame time, CPU del proceso y RAM con la ventana expuesta. El
movimiento se genera con un Timer QML de 16 ms, así que el techo real son
~62.5 presents/s, no los 144 Hz del monitor.
"""

from __future__ import annotations

import argparse
import json
import os
import statistics
import sys
import time
from pathlib import Path

from PySide6.QtCore import QObject, QUrl, Qt
from PySide6.QtGui import QGuiApplication, QSurfaceFormat
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickWindow
from PySide6.QtTest import QTest

import psutil

HERE = Path(__file__).resolve().parent
QML = HERE / "qml" / "Mock.qml"


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--view", default="home",
                   choices=["home", "albums", "artists", "tracks", "settings", "search", "nowplaying"])
    p.add_argument("--query", default="")
    p.add_argument("--position", type=int, default=46200, help="posición simulada en ms")
    p.add_argument("--theme", default="dark", choices=["dark", "light"])
    p.add_argument("--effects", action=argparse.BooleanOptionalAction, default=True)
    p.add_argument("--playing", action=argparse.BooleanOptionalAction, default=True)
    p.add_argument("--seconds", type=float, default=8.0)
    p.add_argument("--warmup", type=float, default=2.0)
    p.add_argument("--out", default=str(HERE / "out"))
    p.add_argument("--screenshot", default="")
    p.add_argument("--suite", action="store_true", help="corre la batería de escenarios")
    p.add_argument("--tour", action="store_true", help="captura todas las vistas")
    p.add_argument("--interactive", action="store_true", help="abre la ventana sin medir")
    p.add_argument("--always-on-top", action=argparse.BooleanOptionalAction, default=None)
    return p.parse_args()


def now_ms() -> float:
    return time.perf_counter() * 1000.0


class Runner:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.out = Path(args.out)
        self.out.mkdir(parents=True, exist_ok=True)
        self.frames: list[float] = []
        self.last_frame = 0.0
        self.startup_ms = 0.0
        self.t0 = now_ms()

        fmt = QSurfaceFormat()
        fmt.setAlphaBufferSize(8)
        QSurfaceFormat.setDefaultFormat(fmt)

        self.app = QGuiApplication(sys.argv)
        self.engine = QQmlApplicationEngine()
        ctx = self.engine.rootContext()
        ctx.setContextProperty("benchMockView", args.view)
        ctx.setContextProperty("benchMockTheme", args.theme)
        ctx.setContextProperty("benchMockEffects", args.effects)
        ctx.setContextProperty("benchMockPlaying", args.playing)
        ctx.setContextProperty("benchMockQuery", args.query)
        ctx.setContextProperty("benchMockPosition", args.position)
        ctx.setContextProperty("benchMockMode", bool(args.suite or not args.tour and not args.interactive))

        self.engine.load(QUrl.fromLocalFile(str(QML)))
        if not self.engine.rootObjects():
            raise SystemExit("QML no cargó: revisa los errores de arriba")
        self.root: QQuickWindow = self.engine.rootObjects()[0]
        self.root.frameSwapped.connect(self._on_frame)
        self.store: QObject | None = self.root.findChild(QObject, "store")
        if self.store is None:
            raise SystemExit("No se encontró el Store (objectName 'store')")

        if args.always_on_top is None:
            args.always_on_top = not args.interactive
        if args.always_on_top:
            self.root.setFlags(self.root.flags() | Qt.WindowType.WindowStaysOnTopHint)
        self.root.show()
        self.root.raise_()

        self._wait_first_frame()
        QTest.qWait(600)

    def _on_frame(self) -> None:
        t = time.perf_counter()
        if self.last_frame:
            self.frames.append(t)
        self.last_frame = t
        if not self.startup_ms:
            self.startup_ms = now_ms() - self.t0

    def _wait_first_frame(self) -> None:
        limit = time.perf_counter() + 5.0
        while time.perf_counter() < limit and not self.startup_ms:
            QTest.qWait(16)

    # ---- state ---------------------------------------------------------
    def set_state(self, view: str, playing: bool, effects: bool, *,
                  queue: bool = False, floating: bool = False,
                  query: str = "", position: int = 46200,
                  selected_album: int | None = None) -> None:
        self.store.setProperty("playing", playing)
        self.store.setProperty("effects", effects)
        self.store.setProperty("lite", not effects)
        self.store.setProperty("queueOpen", queue)
        self.store.setProperty("floatingOpen", floating)
        self.store.setProperty("query", query)
        self.store.setProperty("positionMs", position)
        self.store.setProperty("lastTick", 0)
        if selected_album is not None:
            self.store.setProperty("selectedAlbum", selected_album)
        self.store.setProperty("section", view)
        self.root.raise_()
        QTest.qWait(700)

    # ---- measurement ---------------------------------------------------
    def measure(self, label: str) -> dict:
        self.frames.clear()
        self.last_frame = 0.0
        end = time.perf_counter() + self.args.seconds
        cpu0 = time.process_time()
        wall0 = time.perf_counter()
        exposed = []
        hud_next = wall0 + 0.5
        hud_frames = len(self.frames)
        hud_t = wall0
        while time.perf_counter() < end:
            QTest.qWait(100)
            exposed.append(bool(self.root.isExposed()))
            t = time.perf_counter()
            if t >= hud_next:
                fps_now = sum(1 for x in self.frames if x >= hud_t) / max(1e-6, t - hud_t)
                cpu_now = (time.process_time() - cpu0) / max(1e-6, t - wall0) * 100.0
                ram = psutil.Process().memory_info().rss / (1024 * 1024)
                self.root.setProperty("hudText", f"{fps_now:4.0f} fps · {cpu_now:4.1f}% core · {ram:5.0f} MB")
                hud_next = t + 0.5
        wall = time.perf_counter() - wall0
        cpu = time.process_time() - cpu0
        ram = psutil.Process().memory_info().rss / (1024 * 1024)
        stamps = [t - wall0 for t in self.frames]
        fps = len(stamps) / wall if wall else 0.0
        deltas = [(b - a) * 1000.0 for a, b in zip(stamps, stamps[1:])]
        p95 = statistics.quantiles(deltas, n=20)[18] if len(deltas) >= 20 else (max(deltas) if deltas else 0.0)
        bins = [0] * int(wall)
        for s in stamps:
            if 0 <= int(s) < len(bins):
                bins[int(s)] += 1
        full_bins = bins[:-1] if len(bins) > 1 else bins
        fps_p05 = statistics.quantiles(full_bins, n=20)[0] if len(full_bins) >= 2 else fps
        one_core = cpu / wall * 100.0 if wall else 0.0
        total = one_core / (os.cpu_count() or 1)
        dpr = self.root.devicePixelRatio()
        shot = ""
        if self.args.screenshot:
            shot = str(Path(self.args.screenshot))
        elif self.args.suite:
            shot = str(self.out / f"{label}.png")
        if shot:
            Path(shot).parent.mkdir(parents=True, exist_ok=True)
            QTest.qWait(120)
            img = self.root.grabWindow()
            if not img.isNull():
                img.save(shot)
        result = {
            "label": label,
            "view": self.store.property("section"),
            "effects": bool(self.store.property("effects")),
            "playing": bool(self.store.property("playing")),
            "fps_mean": round(fps, 1),
            "fps_p05": round(float(fps_p05), 1),
            "frame_p95_ms": round(float(p95), 2),
            "cpu_one_core_pct": round(one_core, 2),
            "cpu_total_pct": round(total, 2),
            "ram_mb": round(ram, 1),
            "startup_ms": round(self.startup_ms),
            "exposed_fraction": round(sum(exposed) / len(exposed), 3) if exposed else 0.0,
            "frames": len(stamps),
            "seconds": round(wall, 2),
            "window": {
                "logical": [self.root.width(), self.root.height()],
                "dpr": round(dpr, 3),
                "physical": [round(self.root.width() * dpr), round(self.root.height() * dpr)],
            },
            "screenshot": shot,
        }
        print(json.dumps(result, ensure_ascii=False))
        return result

    def save(self, name: str, data) -> None:
        path = self.out / name
        path.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"→ {path}")

    # ---- modes ---------------------------------------------------------
    def suite(self) -> None:
        scenarios = [
            ("home-60", dict(view="home", playing=True, effects=True)),
            ("albums-60", dict(view="albums", playing=True, effects=True, selected_album=4)),
            ("tracks-60", dict(view="tracks", playing=True, effects=True)),
            ("nowplaying", dict(view="nowplaying", playing=True, effects=True)),
            ("nowplaying-lite", dict(view="nowplaying", playing=True, effects=False)),
            ("queue", dict(view="home", playing=True, effects=True, queue=True)),
            ("floating", dict(view="home", playing=True, effects=True, floating=True)),
            ("home-idle", dict(view="home", playing=False, effects=True)),
        ]
        results = []
        QTest.qWait(int(self.args.warmup * 1000))
        for label, kwargs in scenarios:
            self.set_state(**kwargs)
            results.append(self.measure(label))
            if kwargs.get("floating"):
                self._grab_floating(self.out / "floating-window.png")
            self.store.setProperty("queueOpen", False)
            self.store.setProperty("floatingOpen", False)
            QTest.qWait(200)
            self.store.setProperty("section", "home")
            QTest.qWait(250)
        self.save("suite.json", results)

    def _grab_floating(self, path: Path) -> None:
        for w in QGuiApplication.allWindows():
            if w.title() == "Ciacco flotante" and isinstance(w, QQuickWindow):
                QTest.qWait(250)
                img = w.grabWindow()
                if not img.isNull():
                    img.save(str(path))
                    print(f"→ {path}")

    def tour(self) -> None:
        shots = self.out / "tour"
        shots.mkdir(parents=True, exist_ok=True)
        steps = [
            ("home", dict(view="home", playing=True, effects=True), ""),
            ("albums", dict(view="albums", playing=True, effects=True, selected_album=4), ""),
            ("artists", dict(view="artists", playing=True, effects=True), ""),
            ("tracks", dict(view="tracks", playing=True, effects=True), ""),
            ("settings", dict(view="settings", playing=True, effects=True), ""),
            ("search", dict(view="search", playing=True, effects=True, query="Rupatrupa"), ""),
            ("nowplaying", dict(view="nowplaying", playing=True, effects=True), ""),
            ("queue", dict(view="home", playing=True, effects=True, queue=True), ""),
            ("floating", dict(view="home", playing=True, effects=True, floating=True), "floating-window.png"),
        ]
        for name, kwargs, extra in steps:
            self.set_state(**kwargs)
            QTest.qWait(400)
            img = self.root.grabWindow()
            if not img.isNull():
                path = shots / f"{name}.png"
                img.save(str(path))
                print(f"→ {path}")
            if extra:
                self._grab_floating(shots / extra)
                QTest.qWait(200)
            self.store.setProperty("queueOpen", False)
            self.store.setProperty("floatingOpen", False)
            QTest.qWait(200)
        self.store.setProperty("section", "home")
        self.store.setProperty("dark", False)
        QTest.qWait(600)
        img = self.root.grabWindow()
        if not img.isNull():
            path = shots / "home-light.png"
            img.save(str(path))
            print(f"→ {path}")
        self.store.setProperty("dark", True)

    def run(self) -> None:
        if self.args.suite:
            self.suite()
            return
        if self.args.tour:
            self.tour()
            return
        if self.args.interactive:
            self.app.exec()
            return
        QTest.qWait(int(self.args.warmup * 1000))
        result = self.measure(self.args.view)
        self.save("measure.json", result)


def main() -> None:
    if os.name == "nt":
        import ctypes

        ctypes.windll.winmm.timeBeginPeriod(1)
    args = parse_args()
    runner = Runner(args)
    runner.run()
    runner.root.close()
    QGuiApplication.processEvents()
    if os.name == "nt":
        import ctypes

        ctypes.windll.winmm.timeEndPeriod(1)


if __name__ == "__main__":
    main()
