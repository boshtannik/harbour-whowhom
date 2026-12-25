//! Rust ↔ QML bridge for «Кто кому».
//!
//! QML only shows JSON snapshots and calls small commands. The ledger itself,
//! the balance and the PIN checks all live in `whowhom-core`; this module owns
//! the JSON file through [`Storage`] and translates between QML strings and
//! core types.

use std::time::{SystemTime, UNIX_EPOCH};

use qmetaobject::*;
use whowhom_core::{
    format_amount, parse_amount, render_receipt, Error, EventKind, Id, Log, LogAccess, Pin,
    ReceiptLanguage, Store,
};

use crate::storage::Storage;

#[derive(QObject)]
pub struct AppBridge {
    base: qt_base_class!(trait QObject),

    /// All logs for the main screen, newest data as JSON.
    logs: qt_property!(QString; NOTIFY logs_changed),
    logs_changed: qt_signal!(),

    /// The currently opened log with its events as JSON (`null` if none).
    log_detail: qt_property!(QString; NOTIFY log_detail_changed),
    log_detail_changed: qt_signal!(),

    /// Last error, empty when everything is fine.
    error: qt_property!(QString; NOTIFY error_changed),
    error_changed: qt_signal!(),

    /// The four event kinds, so QML never has to invent keys.
    event_kinds: qt_property!(QString; CONST),

    /// Build version: `1.0.0-4` in the RPM, Cargo version outside it.
    version: qt_property!(QString; CONST),

    /// Languages the receipt generator supports, as JSON `[{code,name}]`.
    receipt_languages: qt_property!(QString; CONST),

    store: Store,
    storage: Storage,
    selected: Option<Id>,

    create_log: qt_method!(
        fn(
            &mut self,
            name: QString,
            label: QString,
            protect: bool,
            owner_pin: QString,
            other_pin: QString,
        ) -> QString
    ),
    select_log: qt_method!(fn(&mut self, id: QString)),
    add_event: qt_method!(
        fn(
            &mut self,
            kind: QString,
            amount: QString,
            note: QString,
            owner_pin: QString,
            other_pin: QString,
        ) -> bool
    ),
    update_event: qt_method!(
        fn(
            &mut self,
            event_id: QString,
            kind: QString,
            amount: QString,
            note: QString,
            owner_pin: QString,
            other_pin: QString,
        ) -> bool
    ),
    delete_event: qt_method!(
        fn(&mut self, event_id: QString, owner_pin: QString, other_pin: QString) -> bool
    ),
    verify_pins:
        qt_method!(fn(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool),
    /// Silent check used by the PIN dialog to enable the swipe-to-accept
    /// gesture. It never writes to `error`, so typing cannot flash banners.
    check_pins:
        qt_method!(fn(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool),
    protect_log:
        qt_method!(fn(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool),
    change_pins: qt_method!(
        fn(
            &mut self,
            log_id: QString,
            old_owner: QString,
            old_other: QString,
            new_owner: QString,
            new_other: QString,
        ) -> bool
    ),
    remove_protection:
        qt_method!(fn(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool),
    rename_log: qt_method!(fn(&mut self, log_id: QString, name: QString) -> bool),
    set_label: qt_method!(fn(&mut self, log_id: QString, label: QString) -> bool),
    receipt_text: qt_method!(
        fn(&mut self, log_id: QString, language: QString, utc_offset_minutes: i32) -> QString
    ),
    delete_log: qt_method!(fn(&mut self, log_id: QString)),
    delete_all_logs: qt_method!(fn(&mut self)),
}

impl Default for AppBridge {
    fn default() -> Self {
        let storage = Storage::new();
        let mut bridge = Self {
            base: Default::default(),
            logs: QString::default(),
            logs_changed: Default::default(),
            log_detail: QString::from("null"),
            log_detail_changed: Default::default(),
            error: QString::default(),
            error_changed: Default::default(),
            event_kinds: QString::from(event_kinds_json()),
            version: QString::from(build_version()),
            receipt_languages: QString::from(receipt_languages_json()),
            store: Store::default(),
            storage,
            selected: None,
            create_log: Default::default(),
            select_log: Default::default(),
            add_event: Default::default(),
            update_event: Default::default(),
            delete_event: Default::default(),
            verify_pins: Default::default(),
            check_pins: Default::default(),
            protect_log: Default::default(),
            change_pins: Default::default(),
            remove_protection: Default::default(),
            rename_log: Default::default(),
            set_label: Default::default(),
            receipt_text: Default::default(),
            delete_log: Default::default(),
            delete_all_logs: Default::default(),
        };

        match bridge.storage.load() {
            Ok(store) => bridge.store = store,
            Err(_) => bridge.set_error("load_failed"),
        }
        bridge.publish_logs();
        bridge.publish_log();
        bridge
    }
}

impl AppBridge {
    // === Commands from QML =================================================

    /// Create a log. Returns the new id as a string, or an empty string.
    fn create_log(
        &mut self,
        name: QString,
        label: QString,
        protect: bool,
        owner_pin: QString,
        other_pin: QString,
    ) -> QString {
        let name = name.to_string();
        let label = label.to_string();
        let now = now_secs();
        let result = if protect {
            let owner = owner_pin.to_string();
            let other = other_pin.to_string();
            self.store
                .create_protected_log(&name, &label, now, &owner, &other)
        } else {
            self.store.create_log(&name, &label, now)
        };

        match result {
            Ok(id) => {
                self.persist();
                self.publish_logs();
                self.set_error("");
                QString::from(id.to_string())
            }
            Err(e) => {
                self.set_error(&e.to_string());
                QString::default()
            }
        }
    }

    /// Open a log. An unknown id simply clears the detail view.
    fn select_log(&mut self, id: QString) {
        let id = parse_id(&id.to_string());
        self.selected = id.filter(|id| self.store.get(*id).is_some());
        self.publish_log();
    }

    fn add_event(
        &mut self,
        kind: QString,
        amount: QString,
        note: QString,
        owner_pin: QString,
        other_pin: QString,
    ) -> bool {
        let Some(log_id) = self.selected else {
            return self.fail_code("open_log_first");
        };
        let Some(kind) = kind_from_key(&kind.to_string()) else {
            return self.fail_code("unknown_kind");
        };
        let amount = match parse_amount(&amount.to_string()) {
            Ok(amount) => amount,
            Err(e) => return self.fail_error(&e),
        };

        let note = note.to_string();
        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        let access = access(&owner, &other);
        match self
            .store
            .add_event(log_id, kind, amount, &note, now_secs(), access.as_ref())
        {
            Ok(_) => {
                self.persist();
                self.publish_logs();
                self.publish_log();
                self.set_error("");
                true
            }
            Err(e) => self.fail_error(&e),
        }
    }

    fn update_event(
        &mut self,
        event_id: QString,
        kind: QString,
        amount: QString,
        note: QString,
        owner_pin: QString,
        other_pin: QString,
    ) -> bool {
        let Some(log_id) = self.selected else {
            return self.fail_code("open_log_first");
        };
        let Some(event_id) = parse_id(&event_id.to_string()) else {
            return self.fail_code("event_not_found");
        };
        let Some(kind) = kind_from_key(&kind.to_string()) else {
            return self.fail_code("unknown_kind");
        };
        let amount = match parse_amount(&amount.to_string()) {
            Ok(amount) => amount,
            Err(e) => return self.fail_error(&e),
        };

        let note = note.to_string();
        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        let access = access(&owner, &other);
        match self
            .store
            .update_event(log_id, event_id, kind, amount, &note, access.as_ref())
        {
            Ok(()) => {
                self.persist();
                self.publish_logs();
                self.publish_log();
                self.set_error("");
                true
            }
            Err(e) => self.fail_error(&e),
        }
    }

    fn delete_event(&mut self, event_id: QString, owner_pin: QString, other_pin: QString) -> bool {
        let Some(log_id) = self.selected else {
            return self.fail_code("open_log_first");
        };
        let Some(event_id) = parse_id(&event_id.to_string()) else {
            return self.fail_code("event_not_found");
        };

        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        let access = access(&owner, &other);
        match self.store.delete_event(log_id, event_id, access.as_ref()) {
            Ok(_) => {
                self.persist();
                self.publish_logs();
                self.publish_log();
                self.set_error("");
                true
            }
            Err(e) => self.fail_error(&e),
        }
    }

    /// Check both PINs without changing anything. Used by the PIN gate.
    fn verify_pins(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return self.fail_code("log_not_found");
        };
        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        let verified = self
            .store
            .get(log_id)
            .map(|log| log.verify_pins(&owner, &other));
        match verified {
            Some(true) => {
                self.set_error("");
                true
            }
            Some(false) => self.fail_code("wrong_pin"),
            None => self.fail_code("log_not_found"),
        }
    }

    /// Same check as `verify_pins`, but side-effect free: QML calls it while
    /// the user is typing to decide whether the accept swipe is allowed.
    fn check_pins(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return false;
        };
        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        self.store
            .get(log_id)
            .map(|log| log.verify_pins(&owner, &other))
            .unwrap_or(false)
    }

    fn protect_log(&mut self, log_id: QString, owner_pin: QString, other_pin: QString) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return self.fail_code("log_not_found");
        };
        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        let result = match self.store.get_mut(log_id) {
            Some(log) => log.protect(&owner, &other),
            None => Err(Error::LogNotFound(log_id)),
        };
        match result {
            Ok(()) => self.after_change(),
            Err(e) => self.fail_error(&e),
        }
    }

    fn change_pins(
        &mut self,
        log_id: QString,
        old_owner: QString,
        old_other: QString,
        new_owner: QString,
        new_other: QString,
    ) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return self.fail_code("log_not_found");
        };
        let new_owner = match Pin::generate(&new_owner.to_string()) {
            Ok(pin) => pin,
            Err(e) => return self.fail_error(&e),
        };
        let new_other = match Pin::generate(&new_other.to_string()) {
            Ok(pin) => pin,
            Err(e) => return self.fail_error(&e),
        };

        let old_owner = old_owner.to_string();
        let old_other = old_other.to_string();
        let access = LogAccess::new(&old_owner, &old_other);
        let result = match self.store.get_mut(log_id) {
            Some(log) => log.change_pins(&access, new_owner, new_other),
            None => Err(Error::LogNotFound(log_id)),
        };
        match result {
            Ok(()) => self.after_change(),
            Err(e) => self.fail_error(&e),
        }
    }

    fn remove_protection(
        &mut self,
        log_id: QString,
        owner_pin: QString,
        other_pin: QString,
    ) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return self.fail_code("log_not_found");
        };
        let owner = owner_pin.to_string();
        let other = other_pin.to_string();
        let access = LogAccess::new(&owner, &other);
        let result = match self.store.get_mut(log_id) {
            Some(log) => log.remove_protection(&access),
            None => Err(Error::LogNotFound(log_id)),
        };
        match result {
            Ok(()) => self.after_change(),
            Err(e) => self.fail_error(&e),
        }
    }

    fn rename_log(&mut self, log_id: QString, name: QString) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return self.fail_code("log_not_found");
        };
        match self.store.rename_log(log_id, &name.to_string()) {
            Ok(()) => self.after_change(),
            Err(e) => self.fail_error(&e),
        }
    }

    fn set_label(&mut self, log_id: QString, label: QString) -> bool {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return self.fail_code("log_not_found");
        };
        match self.store.set_label(log_id, &label.to_string()) {
            Ok(()) => self.after_change(),
            Err(e) => self.fail_error(&e),
        }
    }

    /// Render a plain-text receipt for one log in the requested language.
    /// `utc_offset_minutes` is the local offset east of UTC.
    fn receipt_text(
        &mut self,
        log_id: QString,
        language: QString,
        utc_offset_minutes: i32,
    ) -> QString {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return QString::default();
        };
        let Some(log) = self.store.get(log_id) else {
            return QString::default();
        };
        let language = ReceiptLanguage::from_code(&language.to_string());
        QString::from(render_receipt(log, language, utc_offset_minutes))
    }

    /// Delete a log. Deliberately needs no PINs: a person must always be able
    /// to throw away the whole ledger, even without the other participant.
    fn delete_log(&mut self, log_id: QString) {
        let Some(log_id) = parse_id(&log_id.to_string()) else {
            return;
        };
        if self.store.delete_log(log_id).is_some() {
            if self.selected == Some(log_id) {
                self.selected = None;
            }
            self.persist();
            self.publish_logs();
            self.publish_log();
            self.set_error("");
        }
    }

    /// Delete every log. Also needs no PINs, for the same reason.
    fn delete_all_logs(&mut self) {
        if self.store.is_empty() {
            return;
        }
        self.store.delete_all_logs();
        self.selected = None;
        self.persist();
        self.publish_logs();
        self.publish_log();
        self.set_error("");
    }

    // === Internal helpers ==================================================

    fn after_change(&mut self) -> bool {
        self.persist();
        self.publish_logs();
        self.publish_log();
        self.set_error("");
        true
    }

    fn persist(&mut self) {
        if self.storage.save(&self.store).is_err() {
            self.set_error("save_failed");
        }
    }

    fn publish_logs(&mut self) {
        let value = QString::from(logs_json(&self.store));
        if self.logs != value {
            self.logs = value;
            self.logs_changed();
        }
    }

    fn publish_log(&mut self) {
        let value = match self.selected.and_then(|id| self.store.get(id)) {
            Some(log) => QString::from(log_detail_json(log)),
            None => QString::from("null"),
        };
        if self.log_detail != value {
            self.log_detail = value;
            self.log_detail_changed();
        }
    }

    fn set_error(&mut self, value: &str) {
        let value = QString::from(value);
        if self.error != value {
            self.error = value;
            self.error_changed();
        }
    }

    /// Report a core error by its stable translation code, never by text:
    /// the QML side owns the wording and the language.
    fn fail_error(&mut self, error: &Error) -> bool {
        self.set_error(error.code());
        false
    }

    fn fail_code(&mut self, code: &str) -> bool {
        self.set_error(code);
        false
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn parse_id(text: &str) -> Option<Id> {
    text.parse().ok()
}

fn kind_from_key(key: &str) -> Option<EventKind> {
    EventKind::ALL
        .iter()
        .copied()
        .find(|kind| kind.key() == key)
}

fn access<'a>(owner: &'a str, other: &'a str) -> Option<LogAccess<'a>> {
    if owner.is_empty() && other.is_empty() {
        None
    } else {
        Some(LogAccess::new(owner, other))
    }
}

fn build_version() -> &'static str {
    option_env!("WHOWHOM_BUILD_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

fn event_kinds_json() -> String {
    let items: Vec<serde_json::Value> = EventKind::ALL
        .iter()
        .map(|kind| serde_json::json!({ "key": kind.key() }))
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
}

fn receipt_languages_json() -> String {
    let items: Vec<serde_json::Value> = ReceiptLanguage::ALL
        .iter()
        .map(|language| {
            serde_json::json!({
                "code": language.code(),
                "name": language.native_name(),
            })
        })
        .collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
}

fn logs_json(store: &Store) -> String {
    let items: Vec<serde_json::Value> =
        store.logs_by_name().into_iter().map(summary_json).collect();
    serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
}

fn summary_json(log: &Log) -> serde_json::Value {
    let balance = log.balance();
    serde_json::json!({
        "id": log.id.to_string(),
        "name": log.name,
        "label": log.label,
        "protected": log.is_protected(),
        "balance": balance,
        "balance_text": format_units(balance),
        "state": state_key(balance),
        "events_count": log.events().len(),
        "created_at": log.created_at,
    })
}

fn log_detail_json(log: &Log) -> String {
    let balance = log.balance();
    let events: Vec<serde_json::Value> = log
        .events_oldest_first()
        .into_iter()
        .map(|event| {
            let signed = event.signed_amount();
            serde_json::json!({
                "id": event.id.to_string(),
                "kind": event.kind.key(),
                "amount": format_units(event.amount),
                "amount_input": format_amount(event.amount).replace('.', ","),
                "signed": if signed < 0 {
                    format!("− {}", format_units(signed))
                } else {
                    format!("+ {}", format_units(signed))
                },
                "sign": event.kind.sign(),
                "note": event.note,
                "created_at": event.created_at,
            })
        })
        .collect();

    serde_json::to_string(&serde_json::json!({
        "id": log.id.to_string(),
        "name": log.name,
        "label": log.label,
        "protected": log.is_protected(),
        "balance": balance,
        "balance_text": format_units(balance),
        "state": state_key(balance),
        "created_at": log.created_at,
        "events": events,
    }))
    .unwrap_or_else(|_| "null".into())
}

fn state_key(balance: i64) -> &'static str {
    match balance {
        value if value > 0 => "owed",
        value if value < 0 => "owe",
        _ => "settled",
    }
}

/// Absolute amount with space-grouped thousands and a comma before kopecks.
fn format_units(amount: i64) -> String {
    let plain = format_amount(amount.abs());
    let (whole, fraction) = match plain.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (plain.as_str(), None),
    };
    let grouped = group_digits(whole);
    match fraction {
        Some(fraction) => format!("{grouped},{fraction}"),
        None => grouped,
    }
}

fn group_digits(digits: &str) -> String {
    let bytes = digits.as_bytes();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, byte) in bytes.iter().enumerate() {
        if index > 0 && (bytes.len() - index) % 3 == 0 {
            out.push(' ');
        }
        out.push(*byte as char);
    }
    out
}
