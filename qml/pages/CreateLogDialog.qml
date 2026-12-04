import QtQuick 2.6
import Sailfish.Silica 1.0

// Создание лога: название, необязательная метка и необязательная защита
// двумя ПИН-кодами. После принятия сразу открывается новый лог.
Dialog {
    id: dialog

    property bool submitted: false

    readonly property bool pinsValid: !protectSwitch.checked
            || (ownerPin.text.length > 0 && otherPin.text.length > 0
                && ownerPin.acceptableInput && otherPin.acceptableInput)

    readonly property bool nameTaken: {
        if (dialog.submitted || typeof bridge === "undefined")
            return false
        var want = nameField.text.trim().toLowerCase().replace(/\s+/g, " ")
        if (want.length === 0)
            return false
        try {
            var logs = JSON.parse(bridge.logs)
            for (var i = 0; i < logs.length; i++) {
                if (logs[i].name.toLowerCase().replace(/\s+/g, " ") === want)
                    return true
            }
        } catch (e) {}
        return false
    }

    canAccept: nameField.text.trim().length > 0 && !nameTaken && pinsValid

    onAccepted: {
        dialog.submitted = true
        var id = bridge.create_log(nameField.text, labelField.text,
                                   protectSwitch.checked,
                                   ownerPin.text, otherPin.text)
        if (id !== "") {
            bridge.select_log(id)
            // Открываем лог после того, как диалог закроется и страница
            // логов снова станет активной: так не ломаем переход PageStack.
            app.pendingLogId = id
        } else {
            // Не блокируем закрытие: ошибка уже выставлена в bridge и будет
            // показана баннером на странице логов.
            dialog.submitted = false
        }
    }

    onOpened: nameField.forceActiveFocus()

    Column {
        width: parent.width

        DialogHeader {
            acceptText: qsTr("Create")
        }

        TextField {
            id: nameField
            width: parent.width
            label: dialog.nameTaken ? qsTr("Name already exists")
                                    : qsTr("Name")
            placeholderText: qsTr("For example, Anna")
            inputMethodHints: Qt.ImhNoPredictiveText
            errorHighlight: dialog.nameTaken
            EnterKey.enabled: dialog.canAccept
            EnterKey.iconSource: "image://theme/icon-m-enter-accept"
            EnterKey.onClicked: dialog.accept()
        }

        TextField {
            id: labelField
            width: parent.width
            label: qsTr("Label (optional)")
            placeholderText: qsTr("$, €, tickets or a note")
            inputMethodHints: Qt.ImhNoPredictiveText
        }

        TextSwitch {
            id: protectSwitch
            text: qsTr("Protect with PINs")
            description: qsTr("Both participants enter their own PIN. "
                              + "Without both PINs, entries cannot be added, "
                              + "edited or deleted.")
        }

        Column {
            width: parent.width
            visible: protectSwitch.checked
            spacing: Theme.paddingMedium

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

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                color: Theme.secondaryColor
                font.pixelSize: Theme.fontSizeExtraSmall
                text: qsTr("Digits only, up to 32 characters. "
                          + "PINs are stored as hashes.")
            }
        }
    }
}
