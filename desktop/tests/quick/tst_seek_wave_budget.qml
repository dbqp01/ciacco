import QtQuick
import QtTest
import Ciacco.Desktop

Item {
    width: 360
    height: 80
    SeekBar {
        id: seek
        anchors.centerIn: parent
        width: 320
        height: 20
        wavy: true
        value: 0.55
    }
    BrandMark { id: mark; size: 24 }
    TestCase {
        name: "SeekWaveBudget"
        when: windowShown
        function test_brand_clock_stops_when_hidden() {
            const previous = Theme.motion;
            try {
                Theme.motion = true;
                mark.Window.window.requestActivate();
                tryCompare(mark.Window.window, "active", true);
                const timer = findChild(mark, "brandSpinClock");
                verify(!!timer);
                compare(timer.running, false);
                mark.live = true;
                tryCompare(timer, "running", true);
                tryVerify(() => mark.rotorAngle > 0);
                mark.visible = false;
                compare(timer.running, false);
                compare(mark.rotorAngle, 0);
                mark.visible = true;
                tryCompare(timer, "running", true);
                Theme.motion = false;
                compare(timer.running, false);
            } finally {
                mark.live = false;
                mark.visible = true;
                Theme.motion = previous;
            }
        }

        function test_silence_wakes_and_settles() {
            const previous = Theme.motion;
            try {
                Theme.motion = true;
                const timer = findChild(seek, "seekWaveClock");
                verify(!!timer);
                seek.playing = true;
                seek.level = 0;
                wait(160);
                compare(timer.running, false);
                compare(seek.paintWave, false);
                seek.level = 0.09;
                tryCompare(seek, "paintWave", true);
                compare(timer.running, true);
                seek.level = 0;
                tryCompare(timer, "running", false, 1500);
                compare(seek.paintWave, false);
                compare(seek.displayFraction, 0.55);
                seek.level = 0.07;
                tryCompare(timer, "running", true);
                Theme.motion = false;
                compare(timer.running, false);
                compare(seek.paintWave, false);
            } finally {
                seek.playing = false;
                seek.level = 0;
                Theme.motion = previous;
            }
        }
    }
}
