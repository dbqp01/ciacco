"""Package an already-built Qt application. Does not sign, publish or install it."""
import argparse
import ctypes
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
parser.add_argument('--output', type=Path, help='Write the installer to this path')
parser.add_argument('--verify-only', action='store_true',
                    help='Check the deployment and isolated launch without building an installer')
args = parser.parse_args()
deploy = shutil.which('windeployqt')
if deploy is None:
    raise SystemExit('windeployqt is required from the Qt kit used to build Ciacco')
qtpaths = shutil.which('qtpaths', path=str(Path(deploy).parent))
if qtpaths is None:
    raise SystemExit('qtpaths is required from the same Qt kit as windeployqt')
plugins = Path(subprocess.check_output(
    [qtpaths, '--query', 'QT_INSTALL_PLUGINS'], text=True, encoding='utf-8').strip())
version = tomllib.loads((root / 'crates/desktop-ffi/Cargo.toml').read_text(encoding='utf-8'))['package']['version']
output = args.output.resolve() if args.output else root / 'target' / f'Ciacco_{version}_x64-setup.exe'
with tempfile.TemporaryDirectory() as work:
    stage = Path(work) / 'app'
    stage.mkdir()
    exe = stage / 'ciacco_desktop.exe'
    shutil.copy2(args.executable, exe)
    # The Windows shell needs a native PE icon, not only a Qt resource.
    extract_icons = ctypes.WinDLL("shell32", use_last_error=True).ExtractIconExW
    extract_icons.argtypes = [ctypes.c_wchar_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint]
    extract_icons.restype = ctypes.c_uint
    if extract_icons(str(exe), -1, None, None, 0) in (0, 0xffffffff):
        raise SystemExit("The Windows executable has no native application icon")
    shutil.copytree(here / 'licenses', stage / 'licenses')
    subprocess.run([deploy, '--release', '--qmldir', root / 'desktop/qml', exe], check=True)
    if not (stage / 'platforms' / 'qwindows.dll').is_file():
        raise SystemExit('The deployment does not include the native Windows platform plugin')
    # windeployqt only ships the native Windows platform by default. Supply
    # the offscreen test adapter separately rather than shipping it to users.
    test_plugins = Path(work) / 'smoke-plugins'
    (test_plugins / 'platforms').mkdir(parents=True)
    shutil.copy2(plugins / 'platforms' / 'qoffscreen.dll', test_plugins / 'platforms')
    # Test the deployed DLLs without the developer's Qt or MinGW in PATH.
    env = {k: v for k, v in os.environ.items() if not k.startswith(('QT_', 'QML'))}
    env.update(PATH=str(Path(os.environ['SystemRoot']) / 'System32'),
               QT_PLUGIN_PATH=str(test_plugins), QT_QPA_PLATFORM='offscreen',
               QT_QPA_FONTDIR=str(Path(os.environ['SystemRoot']) / 'Fonts'),
               QT_QUICK_BACKEND='software')
    subprocess.run([exe, '--smoke', '--no-audio', '--no-sync', '--no-agent-api',
                    '--app-data', Path(work) / 'profile'], env=env, cwd=stage, check=True, timeout=180)
    # Delete only shipped paths; leave user files, profiles and playlists alone.
    remove = Path(work) / 'remove.nsh'
    # Reserve one path separator, and the extra 12 characters Win32 may need
    # to create a directory without long-path policy. NSIS StrLen counts UTF-16.
    path_budget = len(r'\Uninstall.exe')
    with remove.open('w', encoding='utf-8-sig') as stream:
        for path in sorted(stage.rglob('*'), reverse=True):
            rel = str(path.relative_to(stage))
            is_dir = path.is_dir()
            path_budget = max(path_budget, 1 + len(rel.encode('utf-16-le')) // 2 + (12 if is_dir else 0))
            if path.name.startswith(('Qt6Graphs', 'Qt6CanvasPainter', 'Qt6HttpServer',
                                     'Qt6Quick3D', 'Qt6QuickTimeline', 'Qt6VirtualKeyboard')):
                raise SystemExit(f'Unexpected Qt module: {rel}')
            command = 'RMDir' if is_dir else 'Delete'
            escaped_rel = rel.replace('$', '$$')
            print(f'{command} "$INSTDIR\\{escaped_rel}"', file=stream)
    if args.verify_only:
        print('Verified native Qt deployment and isolated startup; no installer created.')
        raise SystemExit(0)
    subprocess.run([args.makensis, '/V2', f'/DVERSION={version}', f'/DPAYLOAD={stage}',
                    f'/DPAYLOAD_PATH_BUDGET={path_budget}',
                    f'/DREMOVE_LIST={remove}', f'/DOUTPUT={output}', here / 'desktop.nsi'], check=True)
print(output)
