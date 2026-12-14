"""Run the actual QML controls without the executable's embedded module."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile

scripts = Path(__file__).resolve().parent
qml = scripts.parent / 'desktop/qml'
with tempfile.TemporaryDirectory() as tmp:
    module = Path(tmp) / 'Ciacco/Desktop'
    module.mkdir(parents=True)
    shutil.copy(qml / 'Theme.qml', module)
    shutil.copy(qml / 'components/SeekBar.qml', module)
    (module / 'qmldir').write_text(
        'module Ciacco.Desktop\nsingleton Theme 5.0 Theme.qml\nSeekBar 5.0 SeekBar.qml\n',
        encoding='utf-8',
    )
    report = Path(tmp) / 'test.txt'
    result = subprocess.run(
        ['qmltestrunner', '-import', tmp, '-input', str(scripts / 'quick'), '-o', f'{report},txt'],
        env=dict(os.environ, QT_QPA_PLATFORM='offscreen', QT_QUICK_BACKEND='software'),
        timeout=60,
    )
    if report.is_file():
        print(report.read_text(encoding='utf-8'))
    result.check_returncode()
    if not report.is_file() or 'test_pointer()' not in report.read_text(encoding='utf-8'):
        raise SystemExit('Playback tests did not run')
