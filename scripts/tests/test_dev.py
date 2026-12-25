"""Unit checks for the bounded Rust developer loop; no actual build required."""
import importlib.util
import os
from pathlib import Path
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location("dev", Path(__file__).resolve().parents[1] / "dev.py")
dev = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(dev)


class DevLoopTests(unittest.TestCase):
    def test_check_avoids_link_and_scopes_jobs(self):
        old = os.environ.get("CARGO_BUILD_JOBS")
        with patch.object(dev, "run") as run:
            dev.main(["-j", "1", "check", "-p", "ciacco-desktop-ui"])
            command, env = run.call_args.args
            self.assertEqual(command, ["cargo", "check", "--locked", "-p", "ciacco-desktop-ui",
                                       "-j", "1", "--tests"])
            self.assertEqual(env["CARGO_BUILD_JOBS"], "1")
        self.assertEqual(os.environ.get("CARGO_BUILD_JOBS"), old)

    def test_rust_filter_must_match(self):
        with patch.object(dev, "run") as run:
            run.return_value = "test result: ok. 0 passed; 0 failed; 420 filtered out"
            with self.assertRaisesRegex(ValueError, "No Rust test"):
                dev.main(["rust", "no-such-case"])
            run.return_value = "test result: ok. 1 passed; 0 failed; 419 filtered out"
            dev.main(["rust", "opus"])
            command = run.call_args.args[0]
            self.assertEqual(command[-3:], ["--test-threads", "2", "opus"])
            self.assertNotIn("--lib", command)  # retain all package test targets

    def test_app_only_builds_native_desktop(self):
        with patch.object(dev.os, "name", "nt"), patch.object(dev, "run") as run:
            dev.main(["-j", "1", "app"])
            run.assert_called_once()
            command = run.call_args.args[0]
            self.assertEqual(command, ["cargo", "build", "--locked", "-p", "ciacco-desktop-ui", "-j", "1"])

    def test_audio_requires_all_named_regressions(self):
        with patch.object(dev, "run") as run:
            run.return_value = f"test {dev.AUDIO_TESTS[0]} ... ok"
            with self.assertRaisesRegex(ValueError, "Required audio tests"):
                dev.main(["audio"])
            run.return_value = "\n".join(f"test {name} ... ok" for name in dev.AUDIO_TESTS)
            dev.main(["audio"])
            self.assertIn("--exact", run.call_args.args[0])


if __name__ == "__main__":
    unittest.main()
