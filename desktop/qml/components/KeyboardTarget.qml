import QtQuick
import QtQuick.Templates as T
import Ciacco.Desktop

// Retain real focus and accessibility. Pointer input may take precedence
// even when Qt keeps the same focus item and emits no new focus event.
T.Control {
    id: root

    focusPolicy: Qt.TabFocus
    hoverEnabled: false
    readonly property bool keyboardFocus: activeFocus && !pointerInput
        && (keyboardInput || visualFocus || focusReason === Qt.OtherFocusReason)
    readonly property bool strongFocusCue: Qt.styleHints.accessibility?.contrastPreference === Qt.HighContrast
    readonly property real focusCueHeight: strongFocusCue ? 3 : 2
    property bool pointerInput: false
    property bool keyboardInput: false

    function usePointer(takeFocus = true) {
        if (takeFocus) forceActiveFocus(Qt.MouseFocusReason);
        keyboardInput = false;
        pointerInput = true;
    }

    function useKeys() {
        keyboardInput = true;
        pointerInput = false;
    }

    onActiveFocusChanged: {
        keyboardInput = false;
        pointerInput = false;
    }
}
