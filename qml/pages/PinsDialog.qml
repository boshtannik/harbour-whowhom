import QtQuick 2.6
import Sailfish.Silica 1.0

// Ввод новой пары ПИН-кодов: при первичной защите или при смене.
Dialog {
    id: dialog

    property string dialogTitle: qsTr("PINs")
    property var onSave

    readonly property bool pinsValid:
        ownerPin.text.length > 0 && otherPin.text.length > 0
        && ownerPin.acceptableInput && otherPin.acceptableInput

    canAccept: pinsValid

    onAccepted: {
        if (dialog.onSave)
            dialog.onSave(ownerPin.text, otherPin.text)
    }

    onOpened: ownerPin.forceActiveFocus()

    Column {
        width: parent.width

        DialogHeader {
            title: dialog.dialogTitle
            acceptText: qsTr("Save")
        }

        Label {
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * Theme.horizontalPageMargin
            wrapMode: Text.Wrap
            text: qsTr("Each participant enters their own PIN. "
                      + "Digits only, up to 32 characters.")
            color: Theme.secondaryColor
            font.pixelSize: Theme.fontSizeSmall
        }

        TextField {
            id: ownerPin
            width: parent.width
            label: qsTr("First participant's PIN")
            echoMode: TextInput.Password
            inputMethodHints: Qt.ImhDigitsOnly | Qt.ImhNoPredictiveText
            maximumLength: 32
            validator: RegExpValidator { regExp: /^[0-9]*$/ }
        }

        TextField {
            id: otherPin
            width: parent.width
            label: qsTr("Second participant's PIN")
            echoMode: TextInput.Password
            inputMethodHints: Qt.ImhDigitsOnly | Qt.ImhNoPredictiveText
            maximumLength: 32
            validator: RegExpValidator { regExp: /^[0-9]*$/ }
        }
    }
}
