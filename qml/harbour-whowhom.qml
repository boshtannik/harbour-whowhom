import QtQuick 2.6
import Sailfish.Silica 1.0
import "pages"

ApplicationWindow {
    id: app

    // Id лога, который нужно открыть, когда страница списка снова активна.
    property string pendingLogId: ""

    function openLog(id) {
        if (typeof bridge === "undefined")
            return
        bridge.select_log(id)
        pageStack.push(Qt.resolvedUrl("pages/LogPage.qml"), { logId: id })
    }

    function openCreateLog() {
        pageStack.push(Qt.resolvedUrl("pages/CreateLogDialog.qml"))
    }

    initialPage: Component { LogsPage { } }

    cover: Component {
        CoverBackground {
            Column {
                anchors.centerIn: parent
                width: parent.width - 2 * Theme.paddingLarge
                spacing: Theme.paddingSmall

                Label {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    text: qsTr("Who Whom")
                    font.pixelSize: Theme.fontSizeLarge
                }

                Label {
                    width: parent.width
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    text: qsTr("Offline debt log")
                    color: Theme.secondaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                }
            }
        }
    }
}
