"""Check every native library in an assembled APK, not just the Rust bridge."""
from pathlib import Path
import argparse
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


def check_apk(apk, readelf, zipalign):
    subprocess.run([zipalign, '-c', '-P', '16', '4', apk], check=True)
    with zipfile.ZipFile(apk) as archive, tempfile.TemporaryDirectory() as tmp:
        libraries = [entry for entry in archive.infolist() if entry.filename.startswith('lib/') and entry.filename.endswith('.so')]
        if 'lib/arm64-v8a/libciacco_android_ffi.so' not in {lib.filename for lib in libraries}:
            raise ValueError('Missing arm64-v8a Rust bridge')
        for lib in libraries:
            path = Path(tmp) / 'library.so'
            path.write_bytes(archive.read(lib))
            headers = subprocess.check_output([readelf, '-lW', path], text=True)
            check_segments(lib.filename, headers)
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
    args = parser.parse_args()
    check_apk(args.apk, args.readelf, args.zipalign)
