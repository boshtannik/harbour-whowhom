import QtQuick 2.6
import Sailfish.Silica 1.0
import "../components"

// Добавление и изменение записи. Дата ставится автоматически в Rust в
// момент создания; при изменении дата не трогается.
Dialog {
    id: dialog

    property string mode: "add"
    property string eventId: ""
    property string initialKind: "i_gave"
    property string initialAmount: ""
    property string initialNote: ""
    property string ownerPin: ""
    property string otherPin: ""

    Labels { id: labels }

    readonly property var kindKeys: [
        "i_gave", "i_received", "other_gave", "other_received"
    ]

    canAccept: amountField.text.trim().length > 0

    Component.onCompleted: {
        for (var i = 0; i < kindKeys.length; i++) {
            if (kindKeys[i] === dialog.initialKind) {
                combo.currentIndex = i
                break
            }
        }
    }

    onAccepted: {
        var kind = kindKeys[combo.currentIndex]
        if (dialog.mode === "add")
            bridge.add_event(kind, amountField.text, noteField.text,
                             dialog.ownerPin, dialog.otherPin)
        else
            bridge.update_event(dialog.eventId, kind, amountField.text,
                                noteField.text,
                                dialog.ownerPin, dialog.otherPin)
    }

    onOpened: amountField.forceActiveFocus()

    Column {
        width: parent.width

        DialogHeader {
            title: dialog.mode === "add" ? qsTr("New entry")
                                         : qsTr("Edit entry")
            acceptText: qsTr("Save")
        }

        ComboBox {
            id: combo
            label: qsTr("What happened")
            menu: ContextMenu {
                MenuItem { text: labels.kindFull("i_gave") }
                MenuItem { text: labels.kindFull("i_received") }
                MenuItem { text: labels.kindFull("other_gave") }
                MenuItem { text: labels.kindFull("other_received") }
            }
        }

        TextField {
            id: amountField
            width: parent.width
            label: qsTr("Amount")
            placeholderText: qsTr("For example, 1500.50")
            text: dialog.initialAmount
            inputMethodHints: Qt.ImhFormattedNumbersOnly
            EnterKey.enabled: dialog.canAccept
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: dialog.accept()
        }

        TextField {
            id: noteField
            width: parent.width
            label: qsTr("Note (optional)")
            placeholderText: qsTr("For example, laundry")
            text: dialog.initialNote
            EnterKey.enabled: dialog.canAccept
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: dialog.accept()
        }

        Label {
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * Theme.horizontalPageMargin
            wrapMode: Text.Wrap
            text: qsTr("The amount is always positive: the selected option "
                      + "sets the direction.")
            color: Theme.secondaryColor
            font.pixelSize: Theme.fontSizeExtraSmall
        }
    }
}
