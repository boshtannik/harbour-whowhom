import QtQuick 2.6

// Все пользовательские формулировки, которые нельзя взять прямо из разметки:
// названия видов событий, состояние расчёта и коды ошибок из Rust.
// Исходный язык — английский; переводы лежат в translations/*.ts.
QtObject {
    function kindShort(key) {
        switch (key) {
        case "i_gave":           return qsTr("I gave")
        case "i_received":       return qsTr("I received")
        case "other_gave":       return qsTr("Other gave")
        case "other_received":   return qsTr("Other received")
        }
        return key
    }

    function kindFull(key) {
        switch (key) {
        case "i_gave":           return qsTr("I gave")
        case "i_received":       return qsTr("I received")
        case "other_gave":       return qsTr("Other person gave")
        case "other_received":   return qsTr("Other person received")
        }
        return key
    }

    function stateLabel(state) {
        switch (state) {
        case "owed":             return qsTr("Owed to me")
        case "owe":              return qsTr("I owe")
        case "settled":          return qsTr("Settled")
        }
        return ""
    }

    // Коды приходят из core/bridge и не зависят от языка.
    function errorText(code) {
        switch (code) {
        case "open_log_first":      return qsTr("Open a log first")
        case "unknown_kind":        return qsTr("Unknown entry type")
        case "event_not_found":     return qsTr("Entry not found")
        case "log_not_found":       return qsTr("Log not found")
        case "wrong_pin":           return qsTr("Wrong PIN")
        case "empty_name":          return qsTr("Enter a name")
        case "duplicate_name":      return qsTr("This name is already used")
        case "duplicate_event_id":  return qsTr("This entry already exists")
        case "invalid_amount":      return qsTr("Enter an amount greater than zero")
        case "invalid_pin":         return qsTr("PIN: digits only, up to 32 characters")
        case "pins_required":       return qsTr("Enter both PINs")
        case "already_protected":   return qsTr("The log is already protected")
        case "not_protected":       return qsTr("The log is not protected")
        case "random_failed":       return qsTr("Could not obtain random data")
        case "save_failed":         return qsTr("Could not save the data")
        case "load_failed":         return qsTr("Could not load the data")
        }
        return qsTr("Something went wrong")
    }
}
