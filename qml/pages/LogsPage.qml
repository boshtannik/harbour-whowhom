import QtQuick 2.6
import Sailfish.Silica 1.0
import "../components"

Page {
    id: page

    property var logsModel: []

    Labels { id: labels }

    function refresh() {
        if (typeof bridge === "undefined") {
            logsModel = []
            return
        }
        try {
            logsModel = JSON.parse(bridge.logs)
        } catch (e) {
            logsModel = []
        }
    }

    Component.onCompleted: refresh()

    onStatusChanged: {
        if (status === PageStatus.Active && app.pendingLogId !== "") {
            var id = app.pendingLogId
            app.pendingLogId = ""
            // Открываем без анимации: пользователь только что закрыл диалог,
            // и так сразу попадает в созданный лог без «мигания» списка.
            pageStack.push(Qt.resolvedUrl("LogPage.qml"), { logId: id },
                           PageStackAction.Immediate)
        }
    }

    Connections {
        target: (typeof bridge !== "undefined") ? bridge : null
        onLogs_changed: page.refresh()
        onError_changed: {
            if (bridge.error.length > 0)
                errorBanner.show(labels.errorText(bridge.error))
        }
    }

    SilicaListView {
        id: list
        anchors.fill: parent
        model: page.logsModel

        header: PageHeader {
            title: qsTr("Who Whom")
        }

        delegate: ListItem {
            id: item
            contentHeight: Math.max(Theme.itemSizeMedium,
                                    mainColumn.height + 2 * Theme.paddingMedium,
                                    balanceColumn.height + 2 * Theme.paddingMedium)

            Column {
                id: mainColumn
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                      - balanceColumn.width - Theme.paddingLarge
                anchors.verticalCenter: parent.verticalCenter
                spacing: Theme.paddingSmall / 2

                Label {
                    width: parent.width
                    text: modelData.name
                    truncationMode: TruncationMode.Fade
                    font.pixelSize: Theme.fontSizeMedium
                    color: item.highlighted ? Theme.highlightColor : Theme.primaryColor
                }

                Label {
                    width: parent.width
                    visible: modelData.label.length > 0
                    text: modelData.label
                    truncationMode: TruncationMode.Fade
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                }

                Label {
                    width: parent.width
                    visible: modelData.protected
                    text: qsTr("Protected by PINs")
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                }
            }

            Column {
                id: balanceColumn
                anchors {
                    right: parent.right
                    rightMargin: Theme.horizontalPageMargin
                    verticalCenter: parent.verticalCenter
                }
                width: Math.min(item.width * 0.45,
                                Math.max(stateLabel.implicitWidth,
                                         balanceLabel.visible ? balanceLabel.implicitWidth : 0))
                spacing: Theme.paddingSmall / 2

                Label {
                    id: stateLabel
                    width: parent.width
                    horizontalAlignment: Text.AlignRight
                    truncationMode: TruncationMode.Fade
                    text: labels.stateLabel(modelData.state)
                    color: modelData.state === "settled" ? Theme.secondaryColor
                                                         : Theme.highlightColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                }

                Label {
                    id: balanceLabel
                    width: parent.width
                    horizontalAlignment: Text.AlignRight
                    truncationMode: TruncationMode.Fade
                    visible: modelData.state !== "settled"
                    text: modelData.balance_text
                          + (modelData.label.length > 0 ? " " + modelData.label : "")
                    font.pixelSize: Theme.fontSizeMedium
                }
            }

            menu: ContextMenu {
                MenuItem {
                    text: qsTr("Delete")
                    onClicked: {
                        var logId = modelData.id
                        var logName = modelData.name
                        remorseItem.execute(item, qsTr("Delete “%1”").arg(logName),
                                            function() { bridge.delete_log(logId) })
                    }
                }
                MenuItem {
                    text: qsTr("Rename")
                    onClicked: {
                        var logId = modelData.id
                        var current = modelData.name
                        pageStack.push(Qt.resolvedUrl("TextDialog.qml"), {
                            dialogTitle: qsTr("Log name"),
                            fieldLabel: qsTr("Name"),
                            initialText: current,
                            allowEmpty: false,
                            onSave: function(text) { bridge.rename_log(logId, text) }
                        })
                    }
                }
                MenuItem {
                    text: qsTr("Edit label")
                    onClicked: {
                        var logId = modelData.id
                        var current = modelData.label
                        pageStack.push(Qt.resolvedUrl("TextDialog.qml"), {
                            dialogTitle: qsTr("Log label"),
                            fieldLabel: qsTr("Currency, unit or note"),
                            initialText: current,
                            allowEmpty: true,
                            onSave: function(text) { bridge.set_label(logId, text) }
                        })
                    }
                }
            }

            onClicked: app.openLog(modelData.id)

            RemorseItem { id: remorseItem }
        }

        PullDownMenu {
            MenuLabel {
                text: typeof bridge !== "undefined" ? bridge.version : ""
            }
            // Разрушительное — сверху.
            MenuItem {
                text: qsTr("Delete all logs")
                enabled: list.count > 0
                onClicked: remorse.execute(qsTr("Delete all logs?"), function() {
                    bridge.delete_all_logs()
                }, 8000)
            }
            // Созидательное — снизу.
            MenuItem {
                text: qsTr("Create new log")
                onClicked: app.openCreateLog()
            }
        }

        ViewPlaceholder {
            enabled: list.count === 0
            text: qsTr("No logs yet")
            hintText: qsTr("Pull down to create the first log")
        }

        VerticalScrollDecorator {}
    }

    RemorsePopup {
        id: remorse
    }

    ErrorBanner {
        id: errorBanner
    }
}
