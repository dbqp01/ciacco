"""Synthetic checks for the separate-executable APK validation."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location(
    "check_apk", Path(__file__).resolve().parents[2] / "scripts/check-apk.py"
)
checker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(checker)


prepare_spec = importlib.util.spec_from_file_location(
    "prepare_bridge", Path(__file__).resolve().parent / "prepare-ytm-bridge.py"
)
prepare = importlib.util.module_from_spec(prepare_spec)
prepare_spec.loader.exec_module(prepare)


def bundle(*, drop=None, drop_core=None, wrong_hash=False, service=False, stored=False,
           dirty=False, wrong_patch=False, omit_patch=False, false_clean=False):
    data = io.BytesIO()
    content = b"synthetic binary"
    descriptor = {
        "id": "yt-music", "license": "GPL-3.0-or-later", "runtime": "http",
        "endpoint": "http://127.0.0.1:47910", "allowLocalhost": True,
        "defaultEnabled": False, "allowedDomains": [], "configSchema": [],
        "capabilities": ["auth"],
    }
    if service:
        descriptor["service"] = {}
    provenance = {
        "repository": "https://github.com/dbqp01/ciacco-ytm-bridge",
        "license": "GPL-3.0-or-later", "revision": "a" * 40, "tree": "b" * 40,
        "binarySha256": {abi: hashlib.sha256(content).hexdigest() for abi in checker.BRIDGE_ABIS},
    }
    source_patch = b"diff --git a/src/fixture.rs b/src/fixture.rs\n-synthetic\n+fixed\n"
    if dirty:
        provenance["sourceKind"] = "workingTree"
        provenance["baseRevision"] = provenance.pop("revision")
        provenance["baseTree"] = provenance.pop("tree")
        provenance["patchFile"] = "source.patch"
        provenance["patchSha256"] = hashlib.sha256(source_patch).hexdigest()
    if false_clean:
        provenance["sourceKind"] = "clean"
    if wrong_hash:
        provenance["binarySha256"]["arm64-v8a"] = "bad"
    with zipfile.ZipFile(data, "w", compression=zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED) as archive:
        for abi in checker.BRIDGE_ABIS:
            if abi != drop_core:
                archive.writestr(f"lib/{abi}/libciacco_android_ffi.so", content)
            if abi != drop:
                archive.writestr(f"lib/{abi}/{checker.BRIDGE_NAME}", content)
        if dirty and not omit_patch:
            archive.writestr(checker.BRIDGE_ASSETS + "source.patch",
                             b"wrong" if wrong_patch else source_patch)
        for name, entry in {
            "manifest.json": json.dumps(descriptor), "source.json": json.dumps(provenance),
            "NOTICE": "synthetic notice", "LICENSE": "synthetic license",
        }.items():
            archive.writestr(checker.BRIDGE_ASSETS + name, entry)
    return zipfile.ZipFile(data)


class BundleTests(unittest.TestCase):
    def validate(self, archive, extraction=True, required=True):
        with archive, patch.object(
            checker.subprocess, "check_output", return_value=(
                "A: http://schemas.android.com/apk/res/android:extractNativeLibs(0x010104ea)="
                + str(extraction).lower()
            )
        ):
            return checker.check_bridge_bundle(
                "synthetic.apk", archive, [i for i in archive.infolist() if i.filename.endswith(".so")],
                "aapt2", required
            )

    def test_valid_both(self):
        self.assertEqual(len(self.validate(bundle())), 2)

    def test_working_tree_exact_patch(self):
        self.assertEqual(len(self.validate(bundle(dirty=True))), 2)

    def test_working_tree_wrong_patch(self):
        with self.assertRaisesRegex(ValueError, "patch SHA-256 mismatch"):
            self.validate(bundle(dirty=True, wrong_patch=True))

    def test_working_tree_missing_patch(self):
        with self.assertRaisesRegex(ValueError, "patch provenance"):
            self.validate(bundle(dirty=True, omit_patch=True))

    def test_working_tree_not_clean(self):
        with self.assertRaisesRegex(ValueError, "clean GPL source provenance"):
            self.validate(bundle(dirty=True, false_clean=True))

    def test_missing_abi(self):
        with self.assertRaisesRegex(ValueError, "both ABIs"):
            self.validate(bundle(drop="x86_64"))

    def test_missing_core_abi(self):
        with self.assertRaisesRegex(ValueError, "core JNI libraries"):
            self.validate(bundle(drop_core="x86_64"))

    def test_wrong_hash(self):
        with self.assertRaisesRegex(ValueError, "recorded local build"):
            self.validate(bundle(wrong_hash=True))

    def test_forbid_service(self):
        with self.assertRaisesRegex(ValueError, "service installer"):
            self.validate(bundle(service=True))

    def test_forbid_stored_pie(self):
        with self.assertRaisesRegex(ValueError, "compressed"):
            self.validate(bundle(stored=True))

    def test_manifest_must_extract(self):
        with self.assertRaisesRegex(ValueError, "native extraction"):
            self.validate(bundle(), extraction=False)

    def test_bridge_elf_wrong_architecture(self):
        with patch.object(checker.subprocess, "check_output", return_value=(
                "Type: DYN (Position-Independent Executable file)\nMachine: AArch64\n")):
            with self.assertRaisesRegex(ValueError, "architecture"):
                checker.check_bridge_elf("lib/x86_64/" + checker.BRIDGE_NAME,
                                         "synthetic.so", "readelf", "")

    def test_bridge_elf_requires_bionic(self):
        name = "lib/arm64-v8a/" + checker.BRIDGE_NAME
        with patch.object(checker.subprocess, "check_output", return_value=(
                "Type: DYN (Position-Independent Executable file)\nMachine: AArch64\n")):
            with self.assertRaisesRegex(ValueError, "Bionic linker"):
                checker.check_bridge_elf(name, "synthetic.so", "readelf", "")
            checker.check_bridge_elf(name, "synthetic.so", "readelf",
                                     "[Requesting program interpreter: /system/bin/linker64]")

    def test_core_only_is_optional(self):
        data = io.BytesIO()
        with zipfile.ZipFile(data, "w"):
            pass
        self.assertEqual(self.validate(zipfile.ZipFile(data), required=False), {})
        with self.assertRaisesRegex(ValueError, "both ABIs"):
            self.validate(zipfile.ZipFile(data), required=True)


class SourceSnapshotTests(unittest.TestCase):
    def snapshot(self, *, untracked=b"", changed=b"src/credential.rs\0", sha=None,
                 working_tree=True):
        content = b"synthetic diff"
        def raw_git(_repo, *args):
            if args[0] == "ls-files":
                return untracked
            if "--name-only" in args:
                return changed
            return content
        with patch.object(prepare, "git", side_effect=["a" * 40, "b" * 40, " M src/credential.rs"]), \
             patch.object(prepare, "git_bytes", side_effect=raw_git):
            return prepare.source_snapshot(Path("."), "a" * 40, working_tree,
                                           sha or hashlib.sha256(content).hexdigest())

    def test_exact_patch(self):
        meta, source_patch = self.snapshot()
        self.assertEqual(meta["baseRevision"], "a" * 40)
        self.assertNotIn("revision", meta)
        self.assertEqual(meta["patchSha256"], hashlib.sha256(source_patch).hexdigest())

    def test_untracked_is_not_silently_omitted(self):
        with self.assertRaisesRegex(ValueError, "untracked"):
            self.snapshot(untracked=b"src/fresh.rs\0")

    def test_non_source_changes_not_embedded(self):
        with self.assertRaisesRegex(ValueError, "only Rust source"):
            self.snapshot(changed=b"private-profile.json\0")

    def test_wrong_build_patch_hash(self):
        with self.assertRaisesRegex(ValueError, "actual binary build"):
            self.snapshot(sha="0" * 64)

    def test_dirty_tree_requires_explicit_opt_in(self):
        with self.assertRaisesRegex(ValueError, "clean build revision"):
            self.snapshot(working_tree=False)


if __name__ == "__main__":
    unittest.main()
