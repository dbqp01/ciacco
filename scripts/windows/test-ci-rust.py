"""Compile Windows Rust test targets together, then run the required suites."""
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FFI = ROOT / 'crates/desktop-ffi/Cargo.toml'
CORE = ROOT / 'crates/ciacco-core/Cargo.toml'
AUDIO_TESTS = (
    'audio::tests::crossfade_transitions_smoothly_to_preloaded_track',
    'audio::tests::gapless_preload_advances_to_next_track_on_eof',
    'audio::tests::seek_on_full_ring_resumes_with_audio',
)


def main():
    ffi_tests = set()
    core_tests = set()
    command = [
        'cargo', 'test', '--locked', '--no-run', '--message-format=json',
        '-p', 'desktop-ffi', '-p', 'ciacco-core',
    ]
    with subprocess.Popen(command, cwd=ROOT, stdout=subprocess.PIPE,
                          text=True, encoding='utf-8', errors='replace') as build:
        for line in build.stdout:
            try:
                message = json.loads(line)
            except ValueError:
                print(line, end='', flush=True)
                continue
            if message.get('reason') == 'compiler-message':
                rendered = message['message'].get('rendered')
                if rendered:
                    print(rendered, end='', file=sys.stderr, flush=True)
            if (message.get('reason') != 'compiler-artifact'
                    or not message.get('executable') or not message['profile']['test']):
                continue
            manifest = Path(message['manifest_path']).resolve()
            executable = message['executable']
            target = message['target']['name']
            if manifest == FFI:
                ffi_tests.add((target, executable))
            elif manifest == CORE and target == 'ciacco_core':
                core_tests.add(executable)
        if build.wait() != 0:
            return build.returncode

    if not any(name == 'ciacco_desktop_ffi' for name, _ in ffi_tests) or len(core_tests) != 1:
        raise SystemExit('Cargo did not produce the expected Windows Rust test binaries.')

    (core_exe,) = core_tests
    inventory = subprocess.check_output(
        [core_exe, '--list', '--format', 'terse'], cwd=CORE.parent, encoding='utf-8',
    ).splitlines()
    missing = [name for name in AUDIO_TESTS if f'{name}: test' not in inventory]
    if missing:
        raise SystemExit('Missing Windows audio tests: ' + ', '.join(missing))

    for target, executable in sorted(ffi_tests):
        print(f'Running Windows FFI suite: {target}', flush=True)
        subprocess.run([executable], cwd=FFI.parent, check=True)
    print('Running mandatory Windows audio transitions', flush=True)
    subprocess.run([core_exe, '--exact', *AUDIO_TESTS], cwd=CORE.parent, check=True)
    return 0


if __name__ == '__main__':
    sys.exit(main())
