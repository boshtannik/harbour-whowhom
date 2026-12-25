import QtQuick 2.6
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property string logId: ""
    property var detail: null
    property var eventsModel: []
    property bool isProtected: false

    // Старые ПИНы, подтверждённые перед сменой: нужны диалогу новых ПИНов.
    property string verifiedOwnerPin: ""
    property string verifiedOtherPin: ""

    Labels { id: labels }

    Component {
        id: eventDialogComponent
        EventDialog {
            // ПИНы подтверждены диалогом и сохранены на странице лога.
            ownerPin: page.verifiedOwnerPin
            otherPin: page.verifiedOtherPin
        }
    }

    Component {
        id: pinsDialogComponent
        PinsDialog {}
    }

    function refresh() {
        var parsed = null
        if (typeof bridge !== "undefined") {
            try {
                parsed = JSON.parse(bridge.log_detail)
            } catch (e) {
                parsed = null
            }
        }
        if (parsed && parsed.id !== page.logId)
            parsed = null
        detail = parsed
        eventsModel = parsed ? parsed.events : []
        isProtected = parsed ? parsed.protected : false
    }

    function formatDate(seconds) {
        return Qt.formatDateTime(new Date(seconds * 1000), "dd.MM.yyyy HH:mm")
    }

    // ПИН-коды спрашиваются только у защищённого лога. Если задана страница
    // назначения, после верных ПИНов открывается она (переход делает
    // PageStack); иначе вызывается callback с пустыми строками или с ПИНами.
    function withPins(title, callback, destination, destinationProperties) {
        if (!page.isProtected) {
            page.verifiedOwnerPin = ""
            page.verifiedOtherPin = ""
            if (destination)
                pageStack.push(destination, destinationProperties || {})
            else if (callback)
                callback("", "")
            return
        }
        pageStack.push(Qt.resolvedUrl("PinDialog.qml"), {
            logId: page.logId,
            dialogTitle: title,
            destination: destination ? destination : null,
            destinationProperties: destinationProperties || null,
            onConfirmed: callback ? function(owner, other) {
                callback(owner, other)
            } : null
        })
    }

    function addEvent() {
        page.withPins(qsTr("Add entry"), function(owner, other) {
            page.verifiedOwnerPin = owner
            page.verifiedOtherPin = other
        }, eventDialogComponent, {
            mode: "add"
        })
    }

    function editEvent(event) {
        page.withPins(qsTr("Edit entry"), function(owner, other) {
            page.verifiedOwnerPin = owner
            page.verifiedOtherPin = other
        }, eventDialogComponent, {
            mode: "edit",
            eventId: event.id,
            initialKind: event.kind,
            initialAmount: event.amount_input,
            initialNote: event.note || ""
        })
    }

    function deleteEvent(event) {
        page.withPins(qsTr("Delete entry"), function(owner, other) {
            eventRemorse.execute(qsTr("Delete entry?"), function() {
                bridge.delete_event(event.id, owner, other)
            }, 4000)
        })
    }

    function deleteLog() {
        remorse.execute(qsTr("Delete log?"), function() {
            bridge.delete_log(page.logId)
            pageStack.pop()
        }, 4000)
    }

    function renameLog() {
        pageStack.push(Qt.resolvedUrl("TextDialog.qml"), {
            dialogTitle: qsTr("Log name"),
            fieldLabel: qsTr("Name"),
            initialText: page.detail ? page.detail.name : "",
            allowEmpty: false,
            onSave: function(text) { bridge.rename_log(page.logId, text) }
        })
    }

    function editLabel() {
        pageStack.push(Qt.resolvedUrl("TextDialog.qml"), {
            dialogTitle: qsTr("Log label"),
            fieldLabel: qsTr("Currency, unit or note"),
            initialText: page.detail ? page.detail.label : "",
            allowEmpty: true,
            onSave: function(text) { bridge.set_label(page.logId, text) }
        })
    }

    function removeProtection() {
        page.withPins(qsTr("Remove protection"), function(owner, other) {
            bridge.remove_protection(page.logId, owner, other)
        })
    }

    function managePins() {
        if (!page.isProtected) {
            pageStack.push(Qt.resolvedUrl("PinsDialog.qml"), {
                dialogTitle: qsTr("Protect log"),
                onSave: function(owner, other) {
                    bridge.protect_log(page.logId, owner, other)
                }
            })
            return
        }
        page.withPins(qsTr("Change PINs"), function(oldOwner, oldOther) {
            page.verifiedOwnerPin = oldOwner
            page.verifiedOtherPin = oldOther
        }, pinsDialogComponent, {
            dialogTitle: qsTr("New PINs"),
            onSave: function(owner, other) {
                bridge.change_pins(page.logId, page.verifiedOwnerPin,
                                   page.verifiedOtherPin, owner, other)
            }
        })
    }

    Component.onCompleted: {
        if (typeof bridge !== "undefined")
            bridge.select_log(page.logId)
        refresh()
    }

    onStatusChanged: {
        if (status === PageStatus.Active)
            refresh()
    }

    Connections {
        target: (typeof bridge !== "undefined") ? bridge : null
        onLog_detail_changed: page.refresh()
        onError_changed: {
            if (bridge.error.length > 0)
                errorBanner.show(labels.errorText(bridge.error))
        }
    }

    SilicaListView {
        id: list
        anchors {
            top: parent.top
            left: parent.left
            right: parent.right
            bottom: totalPanel.top
        }
        model: page.eventsModel

        header: PageHeader {
            title: page.detail ? page.detail.name : qsTr("Log")
            description: {
                if (!page.detail)
                    return ""
                var parts = []
                if (page.detail.protected)
                    parts.push(qsTr("Protected by PINs"))
                if (page.detail.label.length > 0)
                    parts.push(page.detail.label)
                return parts.join(" · ")
            }
        }

        delegate: ListItem {
            id: eventItem
            contentHeight: Math.max(Theme.itemSizeMedium,
                                    eventColumn.height + 2 * Theme.paddingMedium)

            Column {
                id: eventColumn
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                      - amountLabel.width - Theme.paddingLarge
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.paddingSmall / 2

                Label {
                    width: parent.width
                    text: labels.kindShort(modelData.kind)
                    truncationMode: TruncationMode.Fade
                    font.pixelSize: Theme.fontSizeMedium
                    color: eventItem.highlighted ? Theme.highlightColor
                                                 : Theme.primaryColor
                }

                Label {
                    width: parent.width
                    visible: (modelData.note || "").length > 0
                    text: modelData.note || ""
                    wrapMode: Text.Wrap
                    font.pixelSize: Theme.fontSizeSmall
                    color: eventItem.highlighted ? Theme.highlightColor
                                                 : Theme.primaryColor
                }

                Label {
                    width: parent.width
                    text: page.formatDate(modelData.created_at)
                    truncationMode: TruncationMode.Fade
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                }
            }

            Label {
                id: amountLabel
                anchors {
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                text: modelData.signed
                color: modelData.sign > 0 ? Theme.highlightColor
                                          : Theme.secondaryColor
                font.pixelSize: Theme.fontSizeMedium
            }

            menu: ContextMenu {
                MenuItem {
                    text: qsTr("Delete")
                    onClicked: page.deleteEvent(modelData)
                }
                MenuItem {
                    text: qsTr("Edit")
                    onClicked: page.editEvent(modelData)
                }
            }

            onClicked: page.editEvent(modelData)
        }

        footer: Item {
            width: list.width
            height: Theme.paddingLarge
        }

        PullDownMenu {
            MenuItem {
                text: qsTr("Share")
                onClicked: pageStack.push(Qt.resolvedUrl("SharePage.qml"), {
                    logId: page.logId,
                    logName: page.detail ? page.detail.name : ""
                })
            }
            // Разрушительное — сверху.
            MenuItem {
                text: qsTr("Delete log")
                onClicked: page.deleteLog()
            }
            MenuItem {
                text: qsTr("Remove protection")
                visible: page.isProtected
                onClicked: page.removeProtection()
            }
            MenuItem {
                text: qsTr("Rename")
                onClicked: page.renameLog()
            }
            MenuItem {
                text: qsTr("Edit label")
                onClicked: page.editLabel()
            }
            MenuItem {
                text: page.isProtected ? qsTr("Change PINs")
                                       : qsTr("Protect with PINs")
                onClicked: page.managePins()
            }
            // Созидательное — снизу.
            MenuItem {
                text: qsTr("Add entry")
                onClicked: page.addEvent()
            }
        }

        ViewPlaceholder {
            enabled: list.count === 0 && page.detail !== null
            text: qsTr("No entries yet")
            hintText: qsTr("Pull down to add the first entry")
        }

        VerticalScrollDecorator {}
    }

    // Чековая строка внизу: состояние расчёта и сумма.
    Rectangle {
        id: totalPanel
        anchors {
            left: parent.left
            right: parent.right
            bottom: parent.bottom
        }
        height: Theme.itemSizeMedium
        color: Theme.rgba(Theme.highlightBackgroundColor, 0.15)

        Label {
            id: stateLabel
            anchors {
                left: parent.left
                leftMargin: Theme.horizontalPageMargin
                verticalCenter: parent.verticalCenter
            }
            width: parent.width / 2 - Theme.horizontalPageMargin
            truncationMode: TruncationMode.Fade
            text: page.detail ? labels.stateLabel(page.detail.state) : ""
            color: page.detail && page.detail.state !== "settled"
                   ? Theme.highlightColor : Theme.secondaryColor
            font.pixelSize: Theme.fontSizeMedium
        }

        Label {
            id: sumLabel
            anchors {
                right: parent.right
                rightMargin: Theme.horizontalPageMargin
                verticalCenter: parent.verticalCenter
            }
            width: parent.width / 2 - Theme.horizontalPageMargin
            horizontalAlignment: Text.AlignRight
            elide: Text.ElideLeft
            text: {
                if (!page.detail)
                    return ""
                var value = page.detail.state === "settled"
                        ? "0" : page.detail.balance_text
                if (page.detail.label.length > 0)
                    value += " " + page.detail.label
                return value
            }
            font.pixelSize: Theme.fontSizeLarge
        }
    }

    RemorsePopup {
        id: remorse
    }

    RemorsePopup {
        id: eventRemorse
    }

    ErrorBanner {
        id: errorBanner
    }
}
