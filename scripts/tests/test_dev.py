"""Unit checks for the bounded developer loop; no Qt or Rust build required."""
import importlib.util
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch


SPEC = importlib.util.spec_from_file_location("dev", Path(__file__).resolve().parents[1] / "dev.py")
dev = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(dev)


class DevLoopTests(unittest.TestCase):
    def test_controls_never_build(self):
        with patch.object(dev, "run") as run:
            dev.main(["controls"])
            run.assert_called_once()
            self.assertTrue(run.call_args.args[0][-1].endswith("test-quick.py"))

    def test_check_avoids_link_and_scopes_jobs(self):
        old = os.environ.get("CARGO_BUILD_JOBS")
        with patch.object(dev, "ensure_idle"), patch.object(dev, "run") as run:
            dev.main(["-j", "1", "check", "-p", "desktop-ffi"])
            command, env = run.call_args.args
            self.assertEqual(command, ["cargo", "check", "--locked", "-p", "desktop-ffi",
                                       "-j", "1", "--tests"])
            self.assertEqual(env["CARGO_BUILD_JOBS"], "1")
        self.assertEqual(os.environ.get("CARGO_BUILD_JOBS"), old)

    def test_rust_filter_must_match(self):
        with patch.object(dev, "ensure_idle"), patch.object(dev, "run") as run:
            run.return_value = "test result: ok. 0 passed; 0 failed; 420 filtered out"
            with self.assertRaisesRegex(ValueError, "No Rust test"):
                dev.main(["rust", "no-such-case"])
            run.return_value = "test result: ok. 1 passed; 0 failed; 419 filtered out"
            dev.main(["rust", "opus"])
            command = run.call_args.args[0]
            self.assertIn("--lib", command)
            self.assertEqual(command[-3:], ["--test-threads", "2", "opus"])

    def test_only_known_test_files(self):
        with patch.object(dev, "run") as run, self.assertRaisesRegex(ValueError, "Unknown UI"):
            dev.main(["ui", "../not-a-case"])
        run.assert_not_called()

    def test_rejects_busy_tree(self):
        with TemporaryDirectory() as tmp, patch.object(dev, "local_trees", return_value=[]):
            build = Path(tmp)
            (build / ".ninja_lock").touch()
            with self.assertRaisesRegex(ValueError, "Build in use"):
                dev.ensure_idle(build)

    def test_newer_release_cannot_displace_dev_build(self):
        with TemporaryDirectory() as tmp, patch.object(dev, "ROOT", Path(tmp)):
            debug = Path(tmp) / "target" / "qt-dev"
            release = Path(tmp) / "target" / "qt-release"
            for directory, profile in ((debug, "debug"), (release, "release")):
                directory.mkdir(parents=True)
                (directory / "CMakeCache.txt").write_text(
                    f"CMAKE_HOME_DIRECTORY:INTERNAL={dev.DESKTOP}\nBUILD_TESTING:BOOL=ON\n"
                    "CIACCO_UI_TESTS:BOOL=ON\nCMAKE_GENERATOR:INTERNAL=Ninja\n"
                    f"CIACCO_RUST_PROFILE:STRING={profile}\n", encoding="utf-8")
            os.utime(debug / "CMakeCache.txt", (1000000000, 1000000000))
            self.assertEqual(dev.build_tree()[0], debug)
            self.assertEqual(dev.build_tree(release)[0], release.resolve())

    def test_dev_app_build_is_distinct_and_never_release(self):
        with TemporaryDirectory() as tmp, patch.object(dev, "ROOT", Path(tmp)):
            with patch.object(dev, "run") as run:
                dev.app(1, {})
                configure, cargo, cmake = [entry.args[0] for entry in run.call_args_list]
                self.assertIn(str(Path(tmp) / "target" / "qt-dev"), configure)
                self.assertIn("-DCIACCO_DEV_QML=ON", configure)
                self.assertIn("-DCMAKE_BUILD_TYPE=Debug", configure)
                self.assertNotIn("--release", cargo)
                self.assertEqual(cmake[-4:], ["--target", "ciacco_desktop", "--parallel", "1"])
            build = Path(tmp) / "target" / "qt-dev"
            build.mkdir(parents=True)
            (build / "CMakeCache.txt").write_text("CMAKE_BUILD_TYPE:STRING=Release\n",
                                                   encoding="utf-8")
            with patch.object(dev, "run") as run, self.assertRaisesRegex(ValueError, "overwrite"):
                dev.app(1, {})
            run.assert_not_called()

    def test_ui_build_checks_ffi_and_only_builds_one_target(self):
        def simulate(command, env, **kwargs):
            if command[:2] == ["cmake", "--build"]:
                exe = "ciacco_ui_tests.exe" if os.name == "nt" else "ciacco_ui_tests"
                (Path(command[2]) / exe).touch()
            if "-input" in command:
                self.assertEqual(Path(command[command.index("-input") + 1]).name,
                                 "tst_studiosidecar.qml")
                self.assertIn(str(dev.RUNNER), command)
                self.assertEqual(env["QT_QUICK_BACKEND"], "software")
                report = Path(command[-1].removesuffix(",txt"))
                report.write_text("PASS   : ciacco_ui::Fixture::test_example()\n", encoding="utf-8")

        with TemporaryDirectory() as tmp, patch.object(dev, "local_trees", return_value=[]):
            build = Path(tmp)
            (build / "ciacco-test-screen.json").write_text("{}", encoding="utf-8")
            (build / "CMakeCache.txt").write_text(
                f"CMAKE_HOME_DIRECTORY:INTERNAL={dev.DESKTOP}\nBUILD_TESTING:BOOL=ON\n"
                "CIACCO_UI_TESTS:BOOL=ON\nCMAKE_GENERATOR:INTERNAL=Ninja\n"
                "CIACCO_RUST_PROFILE:STRING=release\n", encoding="utf-8")
            with patch.object(dev, "run", side_effect=simulate) as run, patch("builtins.print"):
                dev.main(["ui", "studiosidecar", "--build-dir", tmp])
            self.assertEqual(len(run.call_args_list), 3)
            cargo, cmake, qt = [entry.args[0] for entry in run.call_args_list]
            self.assertIn("desktop-ffi", cargo)
            self.assertIn("--release", cargo)
            self.assertEqual(cmake[-4:], ["--target", "ciacco_ui_tests", "--parallel", "2"])
            self.assertEqual(qt[1], "-I")
            with patch.object(dev, "run"), self.assertRaisesRegex(ValueError, "No Qt test"):
                dev.main(["ui", "studiosidecar", "--build-dir", tmp])


if __name__ == "__main__":
    unittest.main()
