import QtQuick
import Ciacco.Desktop

Text {
    id: root

    property string caption: ""
    text: caption
    color: Theme.muted
    font.family: Theme.font
    font.pixelSize: 12
    font.weight: 600
    font.letterSpacing: 0
}
