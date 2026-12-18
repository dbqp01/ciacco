import QtQuick
import QtQuick.Controls
import Ciacco.Desktop

// Host-only preview page. No polling, discovery, networking, or persisted data.
Column {
    id: lab
    required property var store
    spacing: 10
    property var snapshot: ({})
    property string credential: ""
    property string feedback: ""
    readonly property var track: store.currentTrack
    readonly property bool hasLocalTrack: (track?.id || 0) > 0 && store.pluginLyricsTrack !== true

    function refresh() {
        const result = store.jamHost("status", {});
        if (result?.ok) snapshot = result.data || ({});
        else {
            snapshot = ({});
            feedback = result?.error || qsTr("La sala local no está disponible.");
        }
    }
    function run(action, payload) {
        credential = "";
        const result = store.jamHost(action, payload || ({}));
        feedback = result?.ok ? "" : result?.error || qsTr("No se pudo completar la acción.");
        if (result?.ok && action === "admit") credential = result.data?.token || "";
        if (result?.ok && action === "approve") feedback = qsTr("Propuesta añadida a la cola.");
        refresh();
    }
    function offerTitle(id) {
        const offer = (snapshot.offers || []).find(entry => entry.id === id);
        return offer ? offer.title + (offer.artist ? " · " + offer.artist : "") : qsTr("Oferta %1").arg(id);
    }
    onVisibleChanged: if (!visible) credential = "";
    Component.onCompleted: refresh()

    Text {
        width: parent.width
        text: lab.snapshot.open
                ? qsTr("Abierta solo en este equipo · puerto %1").arg(lab.snapshot.port || "")
                : qsTr("Cerrada. No es visible en Wi‑Fi ni en Internet.")
        color: Theme.textSecondary
        font.family: Theme.font
        font.pixelSize: 13
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }

    Flow {
        width: parent.width
        spacing: 8
        GestureButton {
            objectName: "jamLabToggle"
            text: lab.snapshot.open ? qsTr("Cerrar sala") : qsTr("Abrir sala local")
            onClicked: lab.run(lab.snapshot.open ? "close" : "open")
        }
        GestureButton {
            objectName: "jamLabRefresh"
            visible: lab.snapshot.open === true
            text: qsTr("Actualizar sala")
            onClicked: lab.refresh()
        }
        GestureButton {
            objectName: "jamLabGuest"
            visible: lab.snapshot.open === true
            text: qsTr("Admitir invitado")
            onClicked: lab.run("admit")
        }
        GestureButton {
            objectName: "jamLabPublish"
            visible: lab.snapshot.open === true
            enabled: lab.hasLocalTrack
            text: qsTr("Ofrecer pista actual")
            Accessible.description: lab.hasLocalTrack ? lab.track.title || "" : qsTr("Reproduce una pista de tu biblioteca local.")
            onClicked: lab.run("publish", {track_id:lab.track.id})
        }
    }

    Column {
        width: parent.width
        spacing: 5
        visible: lab.credential.length > 0
        Text {
            width: parent.width
            text: qsTr("Código temporal. Entrégalo solo al invitado en este equipo.")
            color: Theme.textSecondary
            font.family: Theme.font
            font.pixelSize: 12
            wrapMode: Text.Wrap
        }
        TextField {
            id: token
            objectName: "jamLabInvitation"
            width: parent.width
            readOnly: true
            echoMode: TextInput.Password
            text: lab.credential
            Accessible.name: qsTr("Código temporal del invitado")
        }
        GestureButton {
            objectName: "jamLabCopy"
            text: qsTr("Copiar invitación local")
            onClicked: {
                if (lab.store.copyJamInvitation(lab.credential)) {
                    lab.credential = "";
                    lab.feedback = qsTr("Invitación copiada.");
                } else lab.feedback = qsTr("No se pudo copiar la invitación.");
            }
        }
    }

    Text {
        width: parent.width
        visible: lab.feedback.length > 0
        text: lab.feedback
        color: Theme.text
        font.family: Theme.font
        font.pixelSize: 12
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        Accessible.role: Accessible.StaticText
        Accessible.name: text
    }

    Text {
        width: parent.width
        visible: lab.snapshot.open === true
        text: qsTr("Propuestas · %1").arg((lab.snapshot.proposals || []).length)
        color: Theme.text
        font.family: Theme.font
        font.weight: 650
        font.pixelSize: 13
    }
    Repeater {
        model: lab.snapshot.proposals || []
        delegate: Column {
            required property var modelData
            width: lab.width
            spacing: 4
            Text {
                width: parent.width
                text: qsTr("%1 · Invitado %2").arg(lab.offerTitle(parent.modelData.offer)).arg(parent.modelData.guest)
                color: Theme.text
                font.family: Theme.font
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
            }
            Flow {
                width: parent.width
                spacing: 6
                GestureButton {
                    objectName: "jamLabApprove"
                    text: qsTr("Añadir a la cola")
                    Accessible.description: lab.offerTitle(parent.parent.modelData.offer)
                    onClicked: lab.run("approve", {id:parent.parent.modelData.id})
                }
                GestureButton {
                    text: qsTr("Rechazar")
                    Accessible.description: lab.offerTitle(parent.parent.modelData.offer)
                    onClicked: lab.run("reject", {id:parent.parent.modelData.id})
                }
            }
        }
    }

    Repeater {
        model: lab.snapshot.guests || []
        delegate: GestureButton {
            required property var modelData
            objectName: "jamLabRevoke"
            text: qsTr("Revocar a invitado %1").arg(modelData)
            onClicked: lab.run("revoke", {id:modelData})
        }
    }
    Repeater {
        model: lab.snapshot.offers || []
        delegate: GestureButton {
            required property var modelData
            text: qsTr("Retirar: %1").arg(modelData.title)
            width: Math.min(implicitWidth, lab.width)
            onClicked: lab.run("withdraw", {id:modelData.id})
        }
    }
}
