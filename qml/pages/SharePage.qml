import QtQuick 2.6
import Sailfish.Silica 1.0
import Sailfish.Share 1.0

// Preview and share one log as a plain-text receipt. The generator lives in
// Rust (whowhom-core); this page only selects the language and hands the text
// to Sailfish's system share sheet.
Page {
    id: page

    property string logId: ""
    property string logName: ""
    property var languages: []
    property string languageCode: "en"
    property string receiptText: ""

    function timezoneOffsetMinutes() {
        // JS returns minutes west of UTC; the receipt generator expects east.
        return -new Date().getTimezoneOffset()
    }

    function updateReceipt() {
        if (typeof bridge === "undefined" || page.logId.length === 0) {
            page.receiptText = ""
            return
        }
        page.receiptText = bridge.receipt_text(page.logId, page.languageCode,
                                               page.timezoneOffsetMinutes())
    }

    function languageIndex(code) {
        for (var i = 0; i < page.languages.length; i++) {
            if (page.languages[i].code === code)
                return i
        }
        return 0
    }

    function initialLanguageCode() {
        var locale = Qt.locale().name.toLowerCase()
        var code = locale.split(/[_-]/)[0]
        for (var i = 0; i < page.languages.length; i++) {
            if (page.languages[i].code === code)
                return code
        }
        return "en"
    }

    function shareReceipt() {
        if (page.receiptText.length === 0)
            return
        var name = page.logName.trim().replace(/[\\/:*?"<>|]/g, "_")
        if (name.length === 0)
            name = "whowhom"
        var fileName = name + ".txt"
        shareAction.mimeType = "text/plain"
        shareAction.resources = [{
            "name": fileName,
            "data": page.receiptText,
            "type": "text/plain",
            "status": page.receiptText,
            "linkTitle": fileName
        }]
        shareAction.trigger()
    }

    Component.onCompleted: {
        var parsed = []
        if (typeof bridge !== "undefined") {
            try {
                parsed = JSON.parse(bridge.receipt_languages)
            } catch (e) {
                parsed = []
            }
        }
        page.languages = parsed
        page.languageCode = page.initialLanguageCode()
        languageCombo.currentIndex = Math.max(0, page.languageIndex(page.languageCode))
        page.updateReceipt()
    }

    ShareAction {
        id: shareAction
        title: qsTr("Share receipt")
    }

    SilicaFlickable {
        id: flick

        anchors {
            top: parent.top
            left: parent.left
            right: parent.right
            bottom: shareBar.top
        }
        contentWidth: width
        contentHeight: column.height + Theme.paddingLarge

        Column {
            id: column

            x: Theme.horizontalPageMargin
            width: parent.width - 2 * Theme.horizontalPageMargin
            spacing: Theme.paddingMedium

            PageHeader {
                x: -Theme.horizontalPageMargin
                width: parent.width + 2 * Theme.horizontalPageMargin
                title: qsTr("Share receipt")
                description: page.logName
            }

            ComboBox {
                id: languageCombo

                width: parent.width
                label: qsTr("Language")

                onCurrentIndexChanged: {
                    if (currentIndex >= 0 && currentIndex < page.languages.length) {
                        page.languageCode = page.languages[currentIndex].code
                        page.updateReceipt()
                    }
                }

                menu: ContextMenu {
                    Repeater {
                        model: page.languages

                        MenuItem {
                            text: modelData.name
                        }
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: previewLabel.height + 2 * Theme.paddingMedium
                radius: Theme.paddingMedium
                color: Theme.rgba(Theme.secondaryHighlightColor, 0.12)

                Text {
                    id: previewLabel

                    x: Theme.paddingMedium
                    y: Theme.paddingMedium
                    width: parent.width - 2 * Theme.paddingMedium
                    text: page.receiptText
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: Theme.primaryColor
                    font.pixelSize: Theme.fontSizeExtraSmall
                    font.family: "monospace"
                }
            }
        }
    }

    Item {
        id: shareBar

        anchors {
            left: parent.left
            right: parent.right
            bottom: parent.bottom
        }
        height: shareButton.height + 2 * Theme.paddingLarge

        Button {
            id: shareButton

            anchors.centerIn: parent
            width: parent.width - 2 * Theme.horizontalPageMargin
            text: qsTr("Share")
            enabled: page.receiptText.length > 0
            onClicked: page.shareReceipt()
        }
    }

    VerticalScrollDecorator { flickable: flick }
}
