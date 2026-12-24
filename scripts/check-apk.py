"""Check every native library in an assembled APK, not just the Rust bridge."""
from pathlib import Path
import argparse
import hashlib
import json
import re
import subprocess
import tempfile
import zipfile


def check_segments(name, headers):
    loads = [line.split() for line in headers.splitlines() if line.strip().startswith('LOAD ')]
    if not loads:
        raise ValueError(f'{name}: no LOAD segments')
    for fields in loads:
        alignment = int(fields[-1], 0)
        if alignment < 16384 or (int(fields[1], 0) - int(fields[2], 0)) % 16384:
            raise ValueError(f'{name}: incompatible 16 KB layout: {fields}')


BRIDGE_NAME = "libciacco_ytm_bridge.so"
BRIDGE_ABIS = {"arm64-v8a": "AArch64", "x86_64": "Advanced Micro Devices X86-64"}
BRIDGE_ASSETS = "assets/plugins/yt-music/"


def check_bridge_bundle(apk, archive, libraries, aapt2, required):
    sidecar_entries = [lib for lib in libraries if lib.filename.endswith("/" + BRIDGE_NAME)]
    sidecars = {lib.filename: lib for lib in sidecar_entries}
    metadata_entries = [name for name in archive.namelist() if name.startswith(BRIDGE_ASSETS)]
    if len(sidecar_entries) != len(sidecars) or len(metadata_entries) != len(set(metadata_entries)):
        raise ValueError("Duplicate bridge APK entries")
    metadata_present = bool(metadata_entries)
    if not (sidecars or metadata_present or required):
        return {}
    expected = {f"lib/{abi}/{BRIDGE_NAME}" for abi in BRIDGE_ABIS}
    if set(sidecars) != expected:
        raise ValueError(f"Bundled bridge requires both ABIs, found {sorted(sidecars)}")
    core_abis = {f"lib/{abi}/libciacco_android_ffi.so" for abi in BRIDGE_ABIS}
    if not core_abis.issubset({lib.filename for lib in libraries}):
        raise ValueError("Bundled bridge requires core JNI libraries for both ABIs")
    for name in ("manifest.json", "LICENSE", "NOTICE", "source.json"):
        if not archive.read(BRIDGE_ASSETS + name).strip():
            raise ValueError(f"Empty GPL bridge metadata: {name}")
    manifest = json.loads(archive.read(BRIDGE_ASSETS + "manifest.json"))
    if (manifest.get("id") != "yt-music" or manifest.get("license") != "GPL-3.0-or-later"
            or manifest.get("runtime") != "http" or manifest.get("endpoint") != "http://127.0.0.1:47910"
            or manifest.get("allowLocalhost") is not True or manifest.get("defaultEnabled") is not False
            or manifest.get("allowedDomains") != [] or manifest.get("configSchema") != []
            or "auth" not in manifest.get("capabilities", []) or "service" in manifest):
        raise ValueError("Invalid bundled HTTP manifest or embedded service installer")
    provenance = json.loads(archive.read(BRIDGE_ASSETS + "source.json"))
    if (provenance.get("repository") != "https://github.com/dbqp01/ciacco-ytm-bridge"
            or provenance.get("license") != "GPL-3.0-or-later"):
        raise ValueError("Missing exact GPL source provenance")
    source_kind = provenance.get("sourceKind", "clean")
    if source_kind == "clean":
        if (not re.fullmatch(r"[0-9a-f]{40}", provenance.get("revision", ""))
                or not re.fullmatch(r"[0-9a-f]{40}", provenance.get("tree", ""))
                or any(key in provenance for key in ("baseRevision", "baseTree", "patchSha256", "patchFile"))
                or BRIDGE_ASSETS + "source.patch" in metadata_entries):
            raise ValueError("Invalid clean GPL source provenance")
        source_label = provenance["revision"]
    elif source_kind == "workingTree":
        if (not re.fullmatch(r"[0-9a-f]{40}", provenance.get("baseRevision", ""))
                or not re.fullmatch(r"[0-9a-f]{40}", provenance.get("baseTree", ""))
                or not re.fullmatch(r"[0-9a-f]{64}", provenance.get("patchSha256", ""))
                or provenance.get("patchFile") != "source.patch"
                or any(key in provenance for key in ("revision", "tree"))
                or BRIDGE_ASSETS + "source.patch" not in metadata_entries):
            raise ValueError("Missing exact GPL working-tree source patch provenance")
        source_patch = archive.read(BRIDGE_ASSETS + "source.patch")
        if not source_patch or hashlib.sha256(source_patch).hexdigest() != provenance["patchSha256"]:
            raise ValueError("GPL working-tree source patch SHA-256 mismatch")
        source_label = f"{provenance['baseRevision']} + patch {provenance['patchSha256']}"
    else:
        raise ValueError("Unknown GPL source provenance kind")
    for name, lib in sidecars.items():
        abi = name.split("/")[1]
        if lib.compress_type != zipfile.ZIP_DEFLATED:
            raise ValueError(f"{name}: must be compressed for legacy native extraction")
        if hashlib.sha256(archive.read(lib)).hexdigest() != provenance.get("binarySha256", {}).get(abi):
            raise ValueError(f"{name}: packaged executable differs from recorded local build")
    # Read the assembled binary manifest, not the source manifest. AGP generates
    # extractNativeLibs=true from useLegacyPackaging.
    xml = subprocess.check_output(
        [aapt2, "dump", "xmltree", "--file", "AndroidManifest.xml", apk], text=True)
    if not re.search(r"android:extractNativeLibs(?:\(0x[0-9a-fA-F]+\))?=\s*(?:\(type 0x12\))?(?:0xffffffff|true)\b", xml, re.I):
        raise ValueError("APK must request native extraction for standalone PIE")
    print(f"Bundled GPL bridge: both ABIs, exact SHA-256 and extraction OK ({source_label})")
    return sidecars


def check_bridge_elf(name, path, readelf, headers):
    abi = name.split("/")[1]
    elf = subprocess.check_output([readelf, "-hW", path], text=True)
    if not re.search(r"Type:\s+DYN\b", elf) or not re.search(
            r"Machine:\s+" + re.escape(BRIDGE_ABIS[abi]) + r"\s*$", elf, re.M):
        raise ValueError(f"{name}: wrong executable ELF type or architecture")
    if not re.search(r"Requesting program interpreter:\s*/system/bin/linker64\]", headers):
        raise ValueError(f"{name}: not an Android standalone PIE (missing Bionic linker)")
    print(f"{name}: Android {abi} executable PIE OK")


def check_apk(apk, readelf, zipalign, aapt2="aapt2", require_ytm_bridge=False):
    subprocess.run([zipalign, '-c', '-P', '16', '4', apk], check=True)
    with zipfile.ZipFile(apk) as archive, tempfile.TemporaryDirectory() as tmp:
        libraries = [entry for entry in archive.infolist() if entry.filename.startswith('lib/') and entry.filename.endswith('.so')]
        if 'lib/arm64-v8a/libciacco_android_ffi.so' not in {lib.filename for lib in libraries}:
            raise ValueError('Missing arm64-v8a Rust bridge')
        sidecars = check_bridge_bundle(apk, archive, libraries, aapt2, require_ytm_bridge)
        for lib in libraries:
            path = Path(tmp) / 'library.so'
            path.write_bytes(archive.read(lib))
            headers = subprocess.check_output([readelf, '-lW', path], text=True)
            check_segments(lib.filename, headers)
            if lib.filename in sidecars:
                check_bridge_elf(lib.filename, path, readelf, headers)
            if lib.filename.endswith('/libciacco_android_ffi.so'):
                bindings = Path(__file__).resolve().parents[1] / 'devices/app/src/main/java/io/ciacco/app/ffi/ciacco_android_ffi.kt'
                expected = set(re.findall(r'external fun (uniffi_\w+)\(', bindings.read_text(encoding='utf-8')))
                symbols = subprocess.check_output([readelf, '--dyn-syms', '-W', path], text=True)
                exports = {line.split()[-1] for line in symbols.splitlines() if ' GLOBAL ' in line and ' UND ' not in line}
                if not expected or expected - exports:
                    raise ValueError(f'{lib.filename}: Kotlin/UniFFI mismatch, missing {sorted(expected - exports)}')
                # The CPAL bootstrap uses plain JNI, outside the generated UniFFI bindings.
                bootstrap = 'Java_io_ciacco_app_ffi_AndroidAudioContext_install'
                if bootstrap not in exports:
                    raise ValueError(f'{lib.filename}: missing Android audio bootstrap {bootstrap}')
                print(f'{lib.filename}: {len(expected)} UniFFI exports + Android audio JNI OK')
            print(f'{lib.filename}: 16 KB OK')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('apk', type=Path)
    parser.add_argument('--readelf', default='llvm-readelf')
    parser.add_argument('--zipalign', default='zipalign')
    parser.add_argument('--aapt2', default='aapt2')
    parser.add_argument('--require-ytm-bridge', action='store_true')
    args = parser.parse_args()
    check_apk(args.apk, args.readelf, args.zipalign, args.aapt2, args.require_ytm_bridge)
