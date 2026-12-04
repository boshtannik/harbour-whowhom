import QtQuick 2.6
import Sailfish.Silica 1.0
import "../components"

// Проверка обоих ПИН-кодов перед действием с событиями. Обычный Dialog:
// свайп вправо принимает, влево отменяет. Принятие включается только когда
// оба ПИНа верны; при неверном ПИНе диалог остаётся открытым.
Dialog {
    id: dialog

    property string logId: ""
    property string dialogTitle: qsTr("PINs")
    property string hint: qsTr("Enter both participants' PINs")
    property var onConfirmed

    // Куда перейти после подтверждения (необязательно). Переход выполняется
    // средствами PageStack, иначе наше всплывающее окно само закрывается и
    // «съедает» только что открытую страницу.
    property Component destination: null
    property var destinationProperties: null

    property string errorText: ""
    property bool pinsCorrect: false

    readonly property bool pinsEntered:
        ownerPin.text.length > 0 && otherPin.text.length > 0

    Labels { id: labels }

    // Пока ПИНы не проверены, свайп вправо заблокирован.
    canAccept: dialog.pinsCorrect

    function recheckPins() {
        if (typeof bridge === "undefined" || !dialog.pinsEntered) {
            dialog.pinsCorrect = false
            dialog.errorText = ""
            return
        }
        var ok = bridge.check_pins(dialog.logId, ownerPin.text, otherPin.text)
        dialog.pinsCorrect = ok
        dialog.errorText = ok ? "" : labels.errorText("wrong_pin")
    }

    onOpened: {
        ownerPin.forceActiveFocus()
        // Задаём переход только после того, как PageStack подключился к
        // диалогу: иначе цель не будет подготовлена и подтверждение просто
        // закроет окно.
        if (dialog.destination) {
            dialog.acceptDestinationProperties =
                    dialog.destinationProperties ? dialog.destinationProperties : {}
            dialog.acceptDestinationAction = PageStackAction.Replace
            dialog.acceptDestination = dialog.destination
        }
    }

    onAccepted: {
        var owner = ownerPin.text
        var other = otherPin.text
        if (dialog.onConfirmed)
            dialog.onConfirmed(owner, other)
    }

    // Не дёргаем проверку на каждую букву: ПИН хешируется с солью.
    Timer {
        id: recheckTimer
        interval: 120
        onTriggered: dialog.recheckPins()
    }

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingMedium

            DialogHeader {
                title: dialog.dialogTitle
                acceptText: qsTr("Confirm")
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                wrapMode: Text.Wrap
                text: dialog.hint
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
                onTextChanged: {
                    dialog.pinsCorrect = false
                    dialog.errorText = ""
                    recheckTimer.restart()
                }
                EnterKey.enabled: dialog.pinsEntered
                EnterKey.iconSource: "image://theme/icon-m-enter-next"
                EnterKey.onClicked: otherPin.forceActiveFocus()
            }

            TextField {
                id: otherPin
                width: parent.width
                label: qsTr("Second participant's PIN")
                echoMode: TextInput.Password
                inputMethodHints: Qt.ImhDigitsOnly | Qt.ImhNoPredictiveText
                maximumLength: 32
                validator: RegExpValidator { regExp: /^[0-9]*$/ }
                onTextChanged: {
                    dialog.pinsCorrect = false
                    dialog.errorText = ""
                    recheckTimer.restart()
                }
                EnterKey.enabled: dialog.pinsEntered
                EnterKey.iconSource: "image://theme/icon-m-enter-accept"
                EnterKey.onClicked: dialog.accept()
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                visible: dialog.errorText.length > 0
                wrapMode: Text.Wrap
                text: dialog.errorText
                color: Theme.errorColor
                font.pixelSize: Theme.fontSizeSmall
            }

            Item { width: parent.width; height: Theme.paddingLarge }
        }
    }
}
