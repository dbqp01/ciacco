"""Package an already-built Qt application. Does not sign, publish or install it."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

here = Path(__file__).resolve().parent
root = here.parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('executable', type=Path)
parser.add_argument('--makensis', default='makensis')
args = parser.parse_args()
version = tomllib.loads((root / 'crates/desktop-ffi/Cargo.toml').read_text(encoding='utf-8'))['package']['version']
output = root / 'target' / f'Ciacco_{version}_x64-setup.exe'
with tempfile.TemporaryDirectory() as work:
    stage = Path(work) / 'app'
    stage.mkdir()
    exe = stage / 'ciacco_desktop.exe'
    shutil.copy2(args.executable, exe)
    shutil.copytree(here / 'licenses', stage / 'licenses')
    subprocess.run(['windeployqt', '--release', '--qmldir', root / 'desktop/qml', exe], check=True)
    # Test the deployed DLLs, not the developer's Qt installation.
    env = {k: v for k, v in os.environ.items() if not k.startswith(('QT_', 'QML'))}
    env.update(PATH=str(Path(os.environ['SystemRoot']) / 'System32'),
               QT_QPA_PLATFORM='offscreen', QT_QUICK_BACKEND='software')
    subprocess.run([exe, '--smoke', '--no-audio', '--no-sync', '--no-agent-api',
                    '--app-data', Path(work) / 'profile'], env=env, cwd=stage, check=True, timeout=180)
    # Delete only shipped paths; leave user files, profiles and playlists alone.
    remove = Path(work) / 'remove.nsh'
    with remove.open('w', encoding='utf-8-sig') as stream:
        for path in sorted(stage.rglob('*'), reverse=True):
            rel = str(path.relative_to(stage)).replace('$', '$$')
            if path.name.startswith(('Qt6Graphs', 'Qt6CanvasPainter', 'Qt6HttpServer',
                                     'Qt6Quick3D', 'Qt6QuickTimeline', 'Qt6VirtualKeyboard')):
                raise SystemExit(f'Unexpected Qt module: {rel}')
            command = 'RMDir' if path.is_dir() else 'Delete'
            print(f'{command} "$INSTDIR\\{rel}"', file=stream)
    subprocess.run([args.makensis, '/V2', f'/DVERSION={version}', f'/DPAYLOAD={stage}',
                    f'/DREMOVE_LIST={remove}', f'/DOUTPUT={output}', here / 'desktop.nsi'], check=True)
print(output)
