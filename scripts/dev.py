"""Small, targeted development loop. This never replaces the v5 release checks."""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import subprocess
import sys
import time


ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ("ciacco-core", "ciacco-desktop-ui", "android-ffi", "ciacco")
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
    modes.add_parser("audio", help="exact crossfade, gapless and seek regression tests")
    modes.add_parser("app", help="incremental Debug build of the native Windows desktop")
    for name, help_text in (("check", "Rust type checks without linking"),
                            ("rust", "Rust tests for one package")):
        mode = modes.add_parser(name, help=help_text)
        mode.add_argument("-p", "--package", choices=PACKAGES, default=PACKAGES[0])
        if name == "rust":
            mode.add_argument("filter", nargs="?", help="substring of a Rust test name")
    args = parser.parse_args(argv)
    if args.jobs < 1:
        parser.error("jobs must be positive")
    return args


def environment(jobs):
    env = os.environ.copy()
    for key in ("CARGO_BUILD_JOBS", "RAYON_NUM_THREADS"):
        env[key] = str(jobs)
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
    filters = [args.filter] if args.filter else []
    output = run(["cargo", "test", *package, "--", "--test-threads",
                  str(args.jobs), *filters], env, capture=True)
    if not re.search(r"^test result: ok\. [1-9][0-9]* passed;", output, re.MULTILINE):
        raise ValueError("No Rust test passed; check the filter.")


def audio(jobs, env):
    output = run(["cargo", "test", "--locked", "-p", "ciacco-core", "--lib", "-j", str(jobs),
                  "--", "--exact", "--test-threads", str(jobs), *AUDIO_TESTS], env, capture=True)
    passed = set(re.findall(r"^test (\S+) \.\.\. ok\r?$", output, re.MULTILINE))
    missing = [name for name in AUDIO_TESTS if name not in passed]
    if missing:
        raise ValueError("Required audio tests did not pass: " + ", ".join(missing))


def app(jobs, env):
    if os.name != "nt":
        raise ValueError("The native desktop renderer currently supports Windows.")
    run(["cargo", "build", "--locked", "-p", "ciacco-desktop-ui", "-j", str(jobs)], env)


def main(argv=None):
    args = arguments(argv)
    env = environment(args.jobs)
    if args.mode == "audio":
        audio(args.jobs, env)
    elif args.mode == "app":
        app(args.jobs, env)
    else:
        rust(args, env)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(f"dev: {exc}")
