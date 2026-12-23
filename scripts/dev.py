"""Small, targeted development loop. This never replaces the v5 release checks."""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "desktop"
QUICK = DESKTOP / "tests" / "quick"
RUNNER = DESKTOP / "tests" / "fixtures" / "run_native_ui.py"
PACKAGES = ("ciacco-core", "desktop-ffi", "android-ffi", "ciacco")
AUDIO_TESTS = (
    "audio::tests::gapless_preload_advances_to_next_track_on_eof",
    "audio::tests::crossfade_transitions_smoothly_to_preloaded_track",
    "audio::tests::seek_on_full_ring_resumes_with_audio",
)


def arguments(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-j", "--jobs", type=int, default=2,
                        help="parallel build jobs and Rust test threads (default: 2)")
    modes = parser.add_subparsers(dest="mode", required=True)
    modes.add_parser("list", help="list Qt test file names, without building")
    modes.add_parser("controls", help="isolated QML controls, no native compilation")
    modes.add_parser("audio", help="exact crossfade, gapless and seek audio tests, no audio hardware")
    modes.add_parser("app", help="incremental Debug desktop build without QML AOT")
    for name, help_text in (("check", "Rust type checks without linking"),
                            ("rust", "Rust unit tests for one package")):
        mode = modes.add_parser(name, help=help_text)
        mode.add_argument("-p", "--package", choices=PACKAGES, default=PACKAGES[0])
        if name == "rust":
            mode.add_argument("filter", nargs="?", help="substring of a Rust test name")
    ui = modes.add_parser("ui", help="build only the UI test target; run one Qt file")
    ui.add_argument("case", help="e.g. studiosidecar; see list")
    ui.add_argument("--build-dir", type=Path, help="existing M2/M3 CMake build tree")
    ui.add_argument("--no-build", action="store_true", help="reuse the existing Qt test executable")
    ui.add_argument("--test", action="append", default=[], metavar="Case::test_name",
                    help="run only this function from the chosen file (repeatable)")
    args = parser.parse_args(argv)
    if args.jobs < 1:
        parser.error("jobs must be positive")
    return args


def cases():
    return {p.stem.removeprefix("tst_"): p for p in sorted(QUICK.glob("tst_*.qml"))}


def cmake_config(directory):
    cache = directory / "CMakeCache.txt"
    if not cache.is_file():
        return {}
    config = {}
    for line in cache.read_text(encoding="utf-8", errors="replace").splitlines():
        if line.startswith(("#", "//")) or "=" not in line:
            continue
        key, value = line.split("=", 1)
        config[key.partition(":")[0]] = value
    if (Path(config.get("CMAKE_HOME_DIRECTORY", "")) != DESKTOP
            or config.get("BUILD_TESTING") != "ON"
            or config.get("CIACCO_UI_TESTS") != "ON"
            or config.get("CMAKE_GENERATOR") != "Ninja"
            or config.get("CIACCO_RUST_PROFILE") not in {"release", "debug"}):
        return {}
    return config


def local_trees():
    return [*DESKTOP.glob("build*"), *(ROOT / "target").glob("qt-*")]


def ensure_idle(extra=None):
    # Both Rust profiles update target/cxxbridge. Never race an ongoing Qt build.
    for path in [*local_trees(), *([extra] if extra else [])]:
        if (path / ".ninja_lock").exists():
            raise ValueError(f"Build in use: {path}. Wait for Ninja to finish.")


def build_tree(requested=None):
    if requested:
        choices = [requested.resolve()]
    else:
        choices = [p for p in local_trees() if (p / "CMakeCache.txt").is_file()]
        # A newer release cache must not turn the next fast iteration into an LTO build.
        dev_build = ROOT / "target" / "qt-dev"
        choices.sort(key=lambda p: (p == dev_build, (p / "CMakeCache.txt").stat().st_mtime),
                     reverse=True)
    for path in choices:
        config = cmake_config(path)
        if config:
            return path, config
    raise ValueError("No configured Qt test build. Configure M2/M3 in docs/verificacion-v5.md.")


def environment(jobs, config=None):
    env = os.environ.copy()
    for key in ("CARGO_BUILD_JOBS", "CMAKE_BUILD_PARALLEL_LEVEL", "RAYON_NUM_THREADS"):
        env[key] = str(jobs)
    # Use the same compiler and Qt as CMake, without changing the user's shell.
    bins = []
    if config and config.get("CMAKE_CXX_COMPILER"):
        bins.append(Path(config["CMAKE_CXX_COMPILER"]).parent)
    if config and config.get("Qt6_DIR"):
        qt = Path(config["Qt6_DIR"]).parents[2]
        env["QT_ROOT_DIR"] = str(qt)
        bins.append(qt / "bin")
    elif env.get("QT_ROOT_DIR"):
        bins.append(Path(env["QT_ROOT_DIR"]) / "bin")
    env["PATH"] = os.pathsep.join([*(str(p) for p in bins), env.get("PATH", "")])
    return env


def run(command, env, cwd=ROOT, *, capture=False):
    print("+", subprocess.list2cmdline(command), flush=True)
    start = time.monotonic()
    result = subprocess.run(command, cwd=cwd, env=env, check=False,
                            stdout=subprocess.PIPE if capture else None)
    print(f"[{time.monotonic() - start:.2f} s] {Path(command[0]).name}", flush=True)
    if capture:
        output = result.stdout.decode("utf-8", errors="replace")
        print(output, end="", flush=True)
    result.check_returncode()
    return output if capture else None


def rust(args, env):
    package = ["--locked", "-p", args.package, "-j", str(args.jobs)]
    if args.mode == "check":
        run(["cargo", "check", *package, "--tests"], env)
        return
    target = ["--bin", "ciacco"] if args.package == "ciacco" else ["--lib"]
    filters = [args.filter] if args.filter else []
    output = run(["cargo", "test", *package, *target, "--", "--test-threads",
                  str(args.jobs), *filters], env, capture=True)
    if not re.search(r"^test result: ok\. [1-9][0-9]* passed;", output, re.MULTILINE):
        raise ValueError("No Rust test passed; check the filter. Integration tests are in M1.")


def audio(jobs, env):
    output = run(["cargo", "test", "--locked", "-p", "ciacco-core", "--lib", "-j", str(jobs),
                  "--", "--exact", "--test-threads", str(jobs), *AUDIO_TESTS], env, capture=True)
    passed = set(re.findall(r"^test (\S+) \.\.\. ok\r?$", output, re.MULTILINE))
    missing = [name for name in AUDIO_TESTS if name not in passed]
    if missing:
        raise ValueError("Required audio tests did not pass: " + ", ".join(missing))


def build_native(build, target, jobs, env, release=False):
    profile = ["--release"] if release else []
    # Cargo owns dependency freshness. CMake alone would silently reuse an old FFI.
    run(["cargo", "build", "--locked", "-p", "desktop-ffi", *profile,
         "--target-dir", str(ROOT / "target"), "-j", str(jobs)], env)
    run(["cmake", "--build", str(build), "--target", target, "--parallel", str(jobs)], env)


def app(jobs, env):
    build = ROOT / "target" / "qt-dev"
    if (build / "CMakeCache.txt").is_file():
        config = cmake_config(build)
        if (config.get("CMAKE_BUILD_TYPE") != "Debug" or config.get("CIACCO_DEV_QML") != "ON"
                or config.get("CIACCO_RUST_PROFILE") != "debug"):
            raise ValueError(f"Not a dedicated dev build, refusing to overwrite: {build}")
        env = environment(jobs, config)
    else:
        options = [f"-DCMAKE_PREFIX_PATH={env['QT_ROOT_DIR']}"] if env.get("QT_ROOT_DIR") else []
        run(["cmake", "-S", str(DESKTOP), "-B", str(build), "-G", "Ninja",
             "-DCMAKE_BUILD_TYPE=Debug", "-DCIACCO_RUST_PROFILE=debug",
             "-DBUILD_TESTING=ON", "-DCIACCO_UI_TESTS=ON", "-DCIACCO_DEV_QML=ON", *options], env)
    build_native(build, "ciacco_desktop", jobs, env)


def ui(args):
    source = cases().get(args.case)
    if not source:
        raise ValueError(f"Unknown UI test: {args.case}. See 'list'.")
    if any(not re.fullmatch(r"\w+::test_\w+", name) for name in args.test):
        raise ValueError("--test expects Case::test_name.")
    build, config = build_tree(args.build_dir)
    env = environment(args.jobs, config)
    if args.no_build:
        if (build / ".ninja_lock").exists():
            raise ValueError(f"Build in use: {build}. Wait for Ninja to finish.")
    else:
        ensure_idle(build)
        build_native(build, "ciacco_ui_tests", args.jobs, env, config["CIACCO_RUST_PROFILE"] == "release")
    exe = build / ("ciacco_ui_tests.exe" if os.name == "nt" else "ciacco_ui_tests")
    if not exe.is_file():
        raise ValueError(f"Missing {exe.name} in {build}. Run again without --no-build.")
    if args.no_build:
        print(f"Reusing {exe}; embedded QML and native code are not rebuilt.", flush=True)
    if not (build / "ciacco-test-screen.json").is_file():
        raise ValueError("Missing offscreen config. Reconfigure the M2/M3 build.")
    env.update(QT_QPA_PLATFORM="offscreen:configfile=ciacco-test-screen.json",
               QT_QUICK_BACKEND="software")
    if os.name == "nt":
        env["QT_QPA_FONTDIR"] = str(Path(env["WINDIR"]) / "Fonts")
    # -input loads one real QML test, not the whole tree filtered by a test name.
    # Keep the exact same runner and loopback fixtures as the full CTest suite.
    with tempfile.TemporaryDirectory(prefix="ciacco-dev-") as tmp:
        report = Path(tmp) / "ui.txt"
        try:
            run([sys.executable, "-I", str(RUNNER), str(exe), "-input", str(source),
                 *args.test, "-o", f"{report},txt"], env, cwd=build)
        finally:
            text = report.read_text(encoding="utf-8", errors="replace") if report.exists() else ""
            print(text, end="", flush=True)
        if not re.search(r"^PASS\s+: .*::test_", text, re.MULTILINE):
            raise ValueError("No Qt test passed; check the chosen file and skipped tests.")
        passed = set(re.findall(r"^PASS\s+: .*::(\w+::test_\w+)\(", text, re.MULTILINE))
        missing = [name for name in args.test if name not in passed]
        if missing:
            raise ValueError("Required Qt tests did not pass: " + ", ".join(missing))


def main(argv=None):
    args = arguments(argv)
    if args.mode == "list":
        print(*cases(), sep="\n")
    elif args.mode == "ui":
        ui(args)
    else:
        try:
            _, config = build_tree()
        except ValueError:
            config = None
        env = environment(args.jobs, config)
        if args.mode == "controls":
            run([sys.executable, "-I", str(ROOT / "scripts" / "test-quick.py")], env)
        elif args.mode == "audio":
            # Core-only tests do not build or touch the shared CXX bridge.
            audio(args.jobs, env)
        else:
            ensure_idle()
            if args.mode == "app":
                app(args.jobs, env)
            else:
                rust(args, env)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(f"dev: {exc}")
