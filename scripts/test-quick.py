"""Run the actual QML controls without the executable's embedded module."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile

scripts = Path(__file__).resolve().parent
qml = scripts.parent / 'desktop/qml'
components = ('ActionButton', 'AppIcon', 'ButtonGesture', 'GestureButton', 'GestureMenuItem',
              'IconButton', 'PlayGlyph', 'PluginAccountPanel', 'SeekBar', 'ToggleSwitch')
required_tests = (
    'PlaybackPosition::test_keyboard()',
    'PlaybackPosition::test_pointer()',
    'PlaybackPosition::test_preview_commits_once_on_release()',
    'PlaybackPosition::test_track_change_cancels_stale_seek()',
    'PlaybackPosition::test_continuous_volume_without_duplicate_release()',
    'ControlAccessibility::test_press_routes()',
    'ControlAccessibility::test_disabled_accessibility()',
    'ControlAccessibility::test_toggle_and_seek()',
    'ControlAccessibility::test_text_contrast(dark)',
    'ControlAccessibility::test_text_contrast(light)',
    'ControlMotion::test_touch_and_stable_target()',
    'ControlMotion::test_keyboard_activate_and_reopen()',
    'ControlMotion::test_semantic_atlas(heart)',
    'PluginAccountState::test_guest_mode_hides_account_actions()',
)

with tempfile.TemporaryDirectory() as tmp:
    module = Path(tmp) / 'Ciacco/Desktop'
    module.mkdir(parents=True)
    shutil.copy(qml / 'Theme.qml', module)
    shutil.copy(qml / 'components/GlyphScore.js', module)
    shutil.copy(qml / 'components/CiaccoGlyphs.js', module)
    qmldir = ['module Ciacco.Desktop', 'singleton Theme 5.0 Theme.qml']
    for name in components:
        shutil.copy(qml / 'components' / f'{name}.qml', module)
        qmldir.append(f'{name} 5.0 {name}.qml')
    (module / 'qmldir').write_text('\n'.join(qmldir) + '\n', encoding='utf-8')
    tests = Path(tmp) / 'tests'
    shutil.copytree(scripts / 'quick', tests)
    shutil.copy(scripts.parent / 'desktop/tests/quick/tst_button_motion.qml', tests)
    report = Path(tmp) / 'test.txt'
    result = subprocess.run(
        ['qmltestrunner', '-import', tmp, '-input', str(tests), '-o', f'{report},txt'],
        env=dict(os.environ, QT_QPA_PLATFORM='offscreen', QT_QUICK_BACKEND='software',
                 QT_QUICK_CONTROLS_STYLE='Basic'),
        timeout=60,
    )
    contents = report.read_text(encoding='utf-8') if report.is_file() else ''
    if contents:
        print(contents)
    result.check_returncode()
    missing = [name for name in required_tests if f'PASS   : qmltestrunner::{name}' not in contents]
    if missing:
        raise SystemExit('Required Qt Quick tests did not pass: ' + ', '.join(missing))
