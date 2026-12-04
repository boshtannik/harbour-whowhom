import QtQuick 2.6
import Sailfish.Silica 1.0

// Небольшой диалог для названия лога или его метки.
Dialog {
    id: dialog

    property string dialogTitle: qsTr("Name")
    property string fieldLabel: qsTr("Name")
    property string initialText: ""
    property bool allowEmpty: false
    property var onSave

    canAccept: dialog.allowEmpty || textField.text.trim().length > 0

    onAccepted: {
        if (dialog.onSave)
            dialog.onSave(textField.text.trim())
    }

    onOpened: textField.forceActiveFocus()

    Column {
        width: parent.width

        DialogHeader {
            title: dialog.dialogTitle
            acceptText: qsTr("Save")
        }

        TextField {
            id: textField
            width: parent.width
            label: dialog.fieldLabel
            text: dialog.initialText
            inputMethodHints: Qt.ImhNoPredictiveText
            EnterKey.enabled: dialog.canAccept
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: dialog.accept()
        }
    }
}
