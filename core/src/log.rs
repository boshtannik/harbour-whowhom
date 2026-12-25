//! Logs, events and the running balance.
//!
//! A **log** is one independent ledger with a unique name and an optional
//! free-form label (`₽`, `$`, `билеты`, …). An **event** is one money movement
//! inside a log. The balance is always the sum of the signed event amounts:
//!
//! ```text
//! balance = Σ(Я дал) + Σ(Другой человек получил)
//!         − Σ(Я получил) − Σ(Другой человек дал)
//! ```
//!
//! A positive balance means the other person owes the user; a negative one
//! means the user owes the other person.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;

/// Stable identifier. Ids are never reused, including after an undo.
pub type Id = u64;

/// Unix timestamp in seconds. The GUI supplies it, so tests stay deterministic.
pub type Timestamp = i64;

/// Number of SHA-256 rounds used for a PIN. Stored inside [`Pin`], so hashes
/// created with a different cost still verify.
pub const PIN_ITERATIONS: u32 = 120_000;

/// Maximum PIN length. PINs are digits only; there is no minimum length
/// beyond being non-empty.
pub const PIN_MAX_LENGTH: usize = 32;

/// A salted, iterated SHA-256 hash of one participant's PIN.
///
/// Plaintext PINs are never stored. A log is protected exactly when these
/// hashes are present; there is no separate `protected` flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    salt: String,
    hash: String,
    iterations: u32,
}

impl Pin {
    /// Hash a new PIN with a fresh random salt.
    pub fn generate(pin: &str) -> Result<Self, Error> {
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|_| Error::RandomSource)?;
        Self::with_salt(pin, &salt, PIN_ITERATIONS)
    }

    /// Hash a PIN with a caller-supplied salt. Used by tests and by callers
    /// that bring their own randomness.
    pub fn with_salt(pin: &str, salt: &[u8], iterations: u32) -> Result<Self, Error> {
        validate_pin(pin)?;
        if iterations == 0 {
            return Err(Error::InvalidPin);
        }
        let hash = derive_pin(pin, salt, iterations);
        Ok(Self {
            salt: to_hex(salt),
            hash: to_hex(&hash),
            iterations,
        })
    }

    /// Whether `pin` matches this hash. Comparison is constant-time.
    pub fn verify(&self, pin: &str) -> bool {
        let Ok(salt) = from_hex(&self.salt) else {
            return false;
        };
        let Ok(expected) = from_hex(&self.hash) else {
            return false;
        };
        let actual = derive_pin(pin, &salt, self.iterations);
        constant_time_eq(&actual, &expected)
    }
}

fn validate_pin(pin: &str) -> Result<(), Error> {
    if pin.is_empty()
        || pin.len() > PIN_MAX_LENGTH
        || !pin.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(Error::InvalidPin);
    }
    Ok(())
}

fn derive_pin(pin: &str, salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut digest = Sha256::new();
    digest.update(salt);
    digest.update(pin.as_bytes());
    digest.update(salt);
    let mut output: [u8; 32] = digest.finalize().into();

    for _ in 1..iterations {
        let mut round = Sha256::new();
        round.update(output);
        round.update(salt);
        output = round.finalize().into();
    }
    output
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0u8;
    for (a, b) in left.iter().zip(right) {
        difference |= a ^ b;
    }
    difference == 0
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn from_hex(text: &str) -> Result<Vec<u8>, ()> {
    if !text.len().is_multiple_of(2) {
        return Err(());
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.chunks_exact(2) {
        let high = hex_value(pair[0])?;
        let low = hex_value(pair[1])?;
        out.push(high << 4 | low);
    }
    Ok(out)
}

fn hex_value(byte: u8) -> Result<u8, ()> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(()),
    }
}

/// The two PINs entered for one protected-log action. Both are required: the
/// person holding the phone cannot record money alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogAccess<'a> {
    pub owner: &'a str,
    pub other: &'a str,
}

impl<'a> LogAccess<'a> {
    pub fn new(owner: &'a str, other: &'a str) -> Self {
        Self { owner, other }
    }
}

/// One money movement inside a log.
///
/// The four kinds are intentionally phrased from both sides: `IGave` and
/// `OtherReceived` describe the same direction, as do `IReceived` and
/// `OtherGave`. The UI lets the user pick the wording that fits the situation;
/// the balance treats equivalent pairs identically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// «Я дал» — I gave money to the other person.
    IGave,
    /// «Я получил» — I received money from the other person.
    IReceived,
    /// «Другой человек дал» — the other person gave money to me.
    OtherGave,
    /// «Другой человек получил» — the other person received money from me.
    OtherReceived,
}

impl EventKind {
    pub const ALL: [EventKind; 4] = [
        EventKind::IGave,
        EventKind::IReceived,
        EventKind::OtherGave,
        EventKind::OtherReceived,
    ];

    /// `+1` for money the other person now owes, `-1` for money the user owes.
    pub fn sign(self) -> i64 {
        match self {
            EventKind::IGave | EventKind::OtherReceived => 1,
            EventKind::IReceived | EventKind::OtherGave => -1,
        }
    }

    /// Stable key used by the QML bridge. All wording lives in QML so it can
    /// be translated; the core stays language-neutral.
    pub fn key(self) -> &'static str {
        match self {
            EventKind::IGave => "i_gave",
            EventKind::IReceived => "i_received",
            EventKind::OtherGave => "other_gave",
            EventKind::OtherReceived => "other_received",
        }
    }
}

/// One record inside a log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub id: Id,
    pub kind: EventKind,
    /// Positive amount in hundredths (`150000` = 1 500.00).
    pub amount: i64,
    /// Optional free-form note ("For a laundry").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub created_at: Timestamp,
}

impl Event {
    /// Amount with the direction applied.
    pub fn signed_amount(&self) -> i64 {
        self.kind.sign() * self.amount
    }
}

/// One independent ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Log {
    pub id: Id,
    pub name: String,
    /// Optional free-form label: currency, unit, or just a note.
    #[serde(default)]
    pub label: String,
    pub created_at: Timestamp,
    /// Owner's PIN hash. Absent for an unprotected log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_owner: Option<Pin>,
    /// Other participant's PIN hash. Absent for an unprotected log.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_other: Option<Pin>,
    events: Vec<Event>,
}

impl Log {
    fn new(id: Id, name: String, label: String, created_at: Timestamp) -> Self {
        Self {
            id,
            name,
            label,
            created_at,
            pin_owner: None,
            pin_other: None,
            events: Vec::new(),
        }
    }

    /// A log is protected when PIN hashes are present. No separate flag is
    /// stored, so the serialized data itself says whether protection is on.
    pub fn is_protected(&self) -> bool {
        self.pin_owner.is_some() || self.pin_other.is_some()
    }

    /// Both PINs must match. A half-written log with only one hash never
    /// verifies, so corrupt data stays locked instead of silently opening.
    pub fn verify_pins(&self, owner_pin: &str, other_pin: &str) -> bool {
        match (&self.pin_owner, &self.pin_other) {
            (Some(owner), Some(other)) => owner.verify(owner_pin) && other.verify(other_pin),
            _ => false,
        }
    }

    /// Enforce protection for one mutation. Unprotected logs ignore `access`.
    ///
    /// This is the single gate every event mutation goes through, and it lives
    /// on the log itself — not on the store or on the GUI.
    pub fn check_access(&self, access: Option<&LogAccess<'_>>) -> Result<(), Error> {
        if !self.is_protected() {
            return Ok(());
        }
        let access = access.ok_or(Error::PinsRequired)?;
        if self.verify_pins(access.owner, access.other) {
            Ok(())
        } else {
            Err(Error::WrongPin)
        }
    }

    /// Protect an unprotected log. Both hashes are set together, so the log is
    /// never left half-protected.
    pub fn set_pins(&mut self, owner: Pin, other: Pin) -> Result<(), Error> {
        if self.is_protected() {
            return Err(Error::AlreadyProtected);
        }
        self.pin_owner = Some(owner);
        self.pin_other = Some(other);
        Ok(())
    }

    /// Hash two plaintext PINs and protect the log with them.
    pub fn protect(&mut self, owner_pin: &str, other_pin: &str) -> Result<(), Error> {
        let owner = Pin::generate(owner_pin)?;
        let other = Pin::generate(other_pin)?;
        self.set_pins(owner, other)
    }

    /// Replace both PIN hashes after checking the current pair.
    pub fn change_pins(
        &mut self,
        access: &LogAccess<'_>,
        owner: Pin,
        other: Pin,
    ) -> Result<(), Error> {
        if !self.is_protected() {
            return Err(Error::NotProtected);
        }
        self.check_access(Some(access))?;
        self.pin_owner = Some(owner);
        self.pin_other = Some(other);
        Ok(())
    }

    /// Remove protection after checking both current PINs.
    pub fn remove_protection(&mut self, access: &LogAccess<'_>) -> Result<(), Error> {
        if !self.is_protected() {
            return Err(Error::NotProtected);
        }
        self.check_access(Some(access))?;
        self.pin_owner = None;
        self.pin_other = None;
        Ok(())
    }

    pub fn set_label(&mut self, label: &str) {
        self.label = label.trim().to_string();
    }

    /// Current balance in hundredths. Positive — the other person owes the
    /// user, negative — the user owes the other person.
    pub fn balance(&self) -> i64 {
        self.events.iter().map(Event::signed_amount).sum()
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    /// Events for display: oldest first (newest at the bottom).
    pub fn events_oldest_first(&self) -> Vec<&Event> {
        let mut sorted: Vec<&Event> = self.events.iter().collect();
        sorted.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        sorted
    }

    pub fn event(&self, event_id: Id) -> Option<&Event> {
        self.events.iter().find(|event| event.id == event_id)
    }

    /// Add an event to this log. The store supplies the globally unique id;
    /// this method checks the PINs and owns the actual insertion.
    pub fn add_event(
        &mut self,
        id: Id,
        kind: EventKind,
        amount: i64,
        note: &str,
        now: Timestamp,
        access: Option<&LogAccess<'_>>,
    ) -> Result<(), Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        self.check_access(access)?;
        if self.events.iter().any(|event| event.id == id) {
            return Err(Error::DuplicateEventId(id));
        }
        self.events.push(Event {
            id,
            kind,
            amount,
            note: note.trim().to_string(),
            created_at: now,
        });
        Ok(())
    }

    pub fn update_event(
        &mut self,
        event_id: Id,
        kind: EventKind,
        amount: i64,
        note: &str,
        access: Option<&LogAccess<'_>>,
    ) -> Result<(), Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        self.check_access(access)?;
        let event = self
            .events
            .iter_mut()
            .find(|event| event.id == event_id)
            .ok_or(Error::EventNotFound(event_id))?;
        event.kind = kind;
        event.amount = amount;
        event.note = note.trim().to_string();
        Ok(())
    }

    /// Remove an event and return it, so the caller can offer an undo.
    pub fn delete_event(
        &mut self,
        event_id: Id,
        access: Option<&LogAccess<'_>>,
    ) -> Result<Event, Error> {
        self.check_access(access)?;
        let index = self
            .events
            .iter()
            .position(|event| event.id == event_id)
            .ok_or(Error::EventNotFound(event_id))?;
        Ok(self.events.remove(index))
    }

    /// Put a deleted event back, preserving its id. The same PINs that were
    /// needed to delete it are needed to undo the deletion.
    pub fn restore_event(
        &mut self,
        event: Event,
        access: Option<&LogAccess<'_>>,
    ) -> Result<(), Error> {
        if event.amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        self.check_access(access)?;
        if !self.events.iter().any(|existing| existing.id == event.id) {
            self.events.push(event);
        }
        Ok(())
    }
}

/// Everything the application stores in `data.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Store {
    #[serde(default = "default_version")]
    version: u32,
    #[serde(default = "default_next_id")]
    next_log_id: Id,
    #[serde(default = "default_next_id")]
    next_event_id: Id,
    #[serde(default)]
    logs: Vec<Log>,
}

fn default_version() -> u32 {
    1
}

fn default_next_id() -> Id {
    1
}

impl Default for Store {
    fn default() -> Self {
        Self {
            version: default_version(),
            next_log_id: default_next_id(),
            next_event_id: default_next_id(),
            logs: Vec::new(),
        }
    }
}

impl Store {
    pub fn logs(&self) -> &[Log] {
        &self.logs
    }

    pub fn is_empty(&self) -> bool {
        self.logs.is_empty()
    }

    pub fn get(&self, log_id: Id) -> Option<&Log> {
        self.logs.iter().find(|log| log.id == log_id)
    }

    pub fn get_mut(&mut self, log_id: Id) -> Option<&mut Log> {
        self.logs.iter_mut().find(|log| log.id == log_id)
    }

    /// Logs for the main screen: alphabetical, case-insensitive.
    pub fn logs_by_name(&self) -> Vec<&Log> {
        let mut sorted: Vec<&Log> = self.logs.iter().collect();
        sorted.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
        });
        sorted
    }

    /// Whether a log name is free. `except` is the log being renamed, so it
    /// does not conflict with itself.
    pub fn name_available(&self, name: &str, except: Option<Id>) -> bool {
        let candidate = normalize_name(name);
        if candidate.is_empty() {
            return false;
        }
        !self
            .logs
            .iter()
            .any(|log| Some(log.id) != except && normalize_name(&log.name) == candidate)
    }

    /// Create an ordinary, editable log.
    pub fn create_log(&mut self, name: &str, label: &str, now: Timestamp) -> Result<Id, Error> {
        self.create_log_inner(name, label, now, None)
    }

    /// Create a PIN-protected log. Both participants choose their own PIN;
    /// from then on both PINs are needed to add, edit or delete events.
    pub fn create_protected_log(
        &mut self,
        name: &str,
        label: &str,
        now: Timestamp,
        owner_pin: &str,
        other_pin: &str,
    ) -> Result<Id, Error> {
        let owner = Pin::generate(owner_pin)?;
        let other = Pin::generate(other_pin)?;
        self.create_log_with_pins(name, label, now, owner, other)
    }

    /// Same as [`Store::create_protected_log`], but takes already-hashed PINs.
    ///
    /// The GUI uses this to hash each participant's PIN at the moment it is
    /// typed, so one participant never has to hold the other's plaintext PIN.
    pub fn create_log_with_pins(
        &mut self,
        name: &str,
        label: &str,
        now: Timestamp,
        pin_owner: Pin,
        pin_other: Pin,
    ) -> Result<Id, Error> {
        self.create_log_inner(name, label, now, Some((pin_owner, pin_other)))
    }

    fn create_log_inner(
        &mut self,
        name: &str,
        label: &str,
        now: Timestamp,
        pins: Option<(Pin, Pin)>,
    ) -> Result<Id, Error> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        if !self.name_available(name, None) {
            return Err(Error::DuplicateName(name.to_string()));
        }

        let id = self.next_log_id;
        let mut log = Log::new(id, name.to_string(), label.trim().to_string(), now);
        if let Some((owner, other)) = pins {
            log.set_pins(owner, other)?;
        }
        self.next_log_id += 1;
        self.logs.push(log);
        Ok(id)
    }

    pub fn rename_log(&mut self, log_id: Id, name: &str) -> Result<(), Error> {
        if self.get(log_id).is_none() {
            return Err(Error::LogNotFound(log_id));
        }
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::EmptyName);
        }
        if !self.name_available(name, Some(log_id)) {
            return Err(Error::DuplicateName(name.to_string()));
        }
        self.get_mut(log_id).expect("checked above").name = name.to_string();
        Ok(())
    }

    pub fn set_label(&mut self, log_id: Id, label: &str) -> Result<(), Error> {
        let log = self.get_mut(log_id).ok_or(Error::LogNotFound(log_id))?;
        log.set_label(label);
        Ok(())
    }

    /// Remove a log and return it, so the caller can offer an undo if needed.
    pub fn delete_log(&mut self, log_id: Id) -> Option<Log> {
        let index = self.logs.iter().position(|log| log.id == log_id)?;
        Some(self.logs.remove(index))
    }

    /// Remove every log and return the snapshot.
    pub fn delete_all_logs(&mut self) -> Vec<Log> {
        std::mem::take(&mut self.logs)
    }

    /// Put deleted logs back. Used by undo; a name that has appeared in the
    /// meantime is left alone so the uniqueness invariant survives.
    pub fn restore_logs(&mut self, logs: Vec<Log>) {
        for log in logs {
            if self.logs.iter().any(|existing| existing.id == log.id)
                || !self.name_available(&log.name, None)
            {
                continue;
            }
            self.logs.push(log);
        }
        self.bump_ids();
    }

    /// Add an event. A protected log requires both PINs; an unprotected log
    /// ignores `access`.
    pub fn add_event(
        &mut self,
        log_id: Id,
        kind: EventKind,
        amount: i64,
        note: &str,
        now: Timestamp,
        access: Option<&LogAccess<'_>>,
    ) -> Result<Id, Error> {
        let event_id = self.next_event_id;
        {
            let log = self.get_mut(log_id).ok_or(Error::LogNotFound(log_id))?;
            log.add_event(event_id, kind, amount, note, now, access)?;
        }
        self.next_event_id += 1;
        Ok(event_id)
    }

    pub fn update_event(
        &mut self,
        log_id: Id,
        event_id: Id,
        kind: EventKind,
        amount: i64,
        note: &str,
        access: Option<&LogAccess<'_>>,
    ) -> Result<(), Error> {
        let log = self.get_mut(log_id).ok_or(Error::LogNotFound(log_id))?;
        log.update_event(event_id, kind, amount, note, access)
    }

    /// Remove an event and return it, so the caller can offer an undo.
    pub fn delete_event(
        &mut self,
        log_id: Id,
        event_id: Id,
        access: Option<&LogAccess<'_>>,
    ) -> Result<Event, Error> {
        let log = self.get_mut(log_id).ok_or(Error::LogNotFound(log_id))?;
        log.delete_event(event_id, access)
    }

    /// Put a deleted event back, preserving its id. The same PINs that were
    /// needed to delete it are needed to undo the deletion.
    pub fn restore_event(
        &mut self,
        log_id: Id,
        event: Event,
        access: Option<&LogAccess<'_>>,
    ) -> Result<(), Error> {
        {
            let log = self.get_mut(log_id).ok_or(Error::LogNotFound(log_id))?;
            log.restore_event(event, access)?;
        }
        self.bump_ids();
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    /// Parse `data.json` and repair id counters if the file predates them.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let mut store: Store = serde_json::from_str(json)?;
        store.bump_ids();
        Ok(store)
    }

    fn bump_ids(&mut self) {
        if let Some(max) = self.logs.iter().map(|log| log.id).max() {
            self.next_log_id = self.next_log_id.max(max + 1);
        }
        if let Some(max) = self
            .logs
            .iter()
            .flat_map(|log| log.events.iter())
            .map(|event| event.id)
            .max()
        {
            self.next_event_id = self.next_event_id.max(max + 1);
        }
    }
}

/// Parse a human-entered amount (`1 500,50`, `1500.5`, `0,05`) into
/// hundredths. Spaces are accepted as thousands separators, comma and dot as
/// decimal separators. Zero and negative amounts are rejected.
pub fn parse_amount(input: &str) -> Result<i64, Error> {
    let mut cleaned = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            ' ' | '\u{00a0}' => {}
            ',' => cleaned.push('.'),
            _ => cleaned.push(ch),
        }
    }

    if cleaned.is_empty() {
        return Err(Error::InvalidAmount);
    }

    let mut parts = cleaned.split('.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    if parts.next().is_some() {
        return Err(Error::InvalidAmount);
    }

    if whole.is_empty() || !whole.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(Error::InvalidAmount);
    }

    let fraction = fraction.unwrap_or("");
    if fraction.len() > 2 || !fraction.chars().all(|ch| ch.is_ascii_digit()) {
        return Err(Error::InvalidAmount);
    }

    let whole: i64 = whole.parse().map_err(|_| Error::InvalidAmount)?;
    let fraction: i64 = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<i64>().map_err(|_| Error::InvalidAmount)? * 10,
        _ => fraction.parse::<i64>().map_err(|_| Error::InvalidAmount)?,
    };

    let amount = whole
        .checked_mul(100)
        .and_then(|value| value.checked_add(fraction))
        .ok_or(Error::InvalidAmount)?;

    if amount <= 0 {
        return Err(Error::InvalidAmount);
    }
    Ok(amount)
}

/// Format hundredths without grouping: `150000` → `1500`, `150050` →
/// `1500.50`. The GUI adds locale-specific grouping and separators.
pub fn format_amount(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let absolute = amount.abs();
    let whole = absolute / 100;
    let fraction = absolute % 100;
    if fraction == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{fraction:02}")
    }
}

fn normalize_name(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Why an operation was rejected. The GUI shows [`Display`] as-is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    EmptyName,
    DuplicateName(String),
    LogNotFound(Id),
    EventNotFound(Id),
    DuplicateEventId(Id),
    InvalidAmount,
    InvalidPin,
    RandomSource,
    PinsRequired,
    WrongPin,
    AlreadyProtected,
    NotProtected,
}

impl Error {
    /// Stable, language-neutral code used by the GUI to look up a translation.
    ///
    /// `Display` is the English source text for logs; the user-facing message
    /// comes from QML (`qsTr`), so adding a language never touches the core.
    pub fn code(&self) -> &'static str {
        match self {
            Error::EmptyName => "empty_name",
            Error::DuplicateName(_) => "duplicate_name",
            Error::LogNotFound(_) => "log_not_found",
            Error::EventNotFound(_) => "event_not_found",
            Error::DuplicateEventId(_) => "duplicate_event_id",
            Error::InvalidAmount => "invalid_amount",
            Error::InvalidPin => "invalid_pin",
            Error::RandomSource => "random_failed",
            Error::PinsRequired => "pins_required",
            Error::WrongPin => "wrong_pin",
            Error::AlreadyProtected => "already_protected",
            Error::NotProtected => "not_protected",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EmptyName => f.write_str("Enter a name"),
            Error::DuplicateName(_) => f.write_str("This name is already used"),
            Error::LogNotFound(_) => f.write_str("Log not found"),
            Error::EventNotFound(_) => f.write_str("Entry not found"),
            Error::DuplicateEventId(_) => f.write_str("This entry already exists"),
            Error::InvalidAmount => f.write_str("Enter an amount greater than zero"),
            Error::InvalidPin => f.write_str("PIN: digits only, up to 32 characters"),
            Error::RandomSource => f.write_str("Could not obtain random data"),
            Error::PinsRequired => f.write_str("Enter both PINs"),
            Error::WrongPin => f.write_str("Wrong PIN"),
            Error::AlreadyProtected => f.write_str("The log is already protected"),
            Error::NotProtected => f.write_str("The log is not protected"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> Store {
        Store::default()
    }

    fn log_with_events() -> (Store, Id) {
        let mut store = store();
        let log_id = store.create_log("Аня", "₽", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 10_000, "", 101, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::OtherReceived, 5_000, "", 102, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::IReceived, 3_000, "", 103, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::OtherGave, 2_000, "", 104, None)
            .unwrap();
        (store, log_id)
    }

    #[test]
    fn create_log_stores_name_and_label() {
        let mut store = store();
        let id = store.create_log("  Аня  ", " ₽ ", 100).unwrap();
        let log = store.get(id).unwrap();

        assert_eq!(log.name, "Аня");
        assert_eq!(log.label, "₽");
        assert_eq!(log.created_at, 100);
        assert_eq!(log.balance(), 0);
        assert!(log.events().is_empty());
        assert_eq!(store.logs().len(), 1);
    }

    #[test]
    fn log_without_label_is_allowed() {
        let mut store = store();
        let id = store.create_log("Аня", "", 100).unwrap();
        assert_eq!(store.get(id).unwrap().label, "");
    }

    #[test]
    fn empty_log_name_is_rejected() {
        let mut store = store();
        assert_eq!(store.create_log("   ", "", 100), Err(Error::EmptyName));
        assert!(store.is_empty());
    }

    #[test]
    fn log_names_are_unique_ignoring_case_and_spaces() {
        let mut store = store();
        store.create_log("Аня", "", 100).unwrap();

        assert_eq!(
            store.create_log("  аня ", "", 101),
            Err(Error::DuplicateName("аня".to_string()))
        );
        assert_eq!(store.logs().len(), 1);
    }

    #[test]
    fn name_availability_can_ignore_the_log_being_renamed() {
        let mut store = store();
        let anya = store.create_log("Аня", "", 100).unwrap();
        store.create_log("Боря", "", 101).unwrap();

        assert!(!store.name_available("аня", None));
        assert!(store.name_available("аня", Some(anya)));
        assert!(store.name_available("Вика", None));
        assert!(!store.name_available("   ", None));
    }

    #[test]
    fn rename_keeps_names_unique() {
        let mut store = store();
        let anya = store.create_log("Аня", "", 100).unwrap();
        let boris = store.create_log("Боря", "", 101).unwrap();

        store.rename_log(anya, "Анюта").unwrap();
        assert_eq!(store.get(anya).unwrap().name, "Анюта");

        // Renaming to itself (same id) is fine.
        store.rename_log(anya, "Анюта").unwrap();

        assert_eq!(
            store.rename_log(boris, "  анюта "),
            Err(Error::DuplicateName("анюта".to_string()))
        );
        assert_eq!(store.get(boris).unwrap().name, "Боря");
    }

    #[test]
    fn rename_rejects_empty_and_unknown_logs() {
        let mut store = store();
        let anya = store.create_log("Аня", "", 100).unwrap();

        assert_eq!(store.rename_log(anya, "  "), Err(Error::EmptyName));
        assert_eq!(store.rename_log(999, "Аня"), Err(Error::LogNotFound(999)));
    }

    #[test]
    fn balance_uses_the_sign_of_each_event_kind() {
        let (store, log_id) = log_with_events();
        let log = store.get(log_id).unwrap();

        // 100 + 50 − 30 − 20 = 100
        assert_eq!(log.balance(), 10_000);
    }

    #[test]
    fn positive_balance_means_the_other_person_owes() {
        let mut store = store();
        let log_id = store.create_log("Аня", "₽", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 1_000, "", 101, None)
            .unwrap();
        assert!(store.get(log_id).unwrap().balance() > 0);
    }

    #[test]
    fn negative_balance_means_the_user_owes() {
        let mut store = store();
        let log_id = store.create_log("Аня", "₽", 100).unwrap();
        store
            .add_event(log_id, EventKind::IReceived, 1_000, "", 101, None)
            .unwrap();
        assert!(store.get(log_id).unwrap().balance() < 0);
    }

    #[test]
    fn zero_and_negative_amounts_are_rejected() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();

        assert_eq!(
            store.add_event(log_id, EventKind::IGave, 0, "", 101, None),
            Err(Error::InvalidAmount)
        );
        assert_eq!(
            store.add_event(log_id, EventKind::IGave, -1, "", 101, None),
            Err(Error::InvalidAmount)
        );
    }

    #[test]
    fn adding_to_unknown_log_is_rejected() {
        let mut store = store();
        assert_eq!(
            store.add_event(999, EventKind::IGave, 100, "", 101, None),
            Err(Error::LogNotFound(999))
        );
    }

    #[test]
    fn update_event_replaces_kind_and_amount() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        let event_id = store
            .add_event(log_id, EventKind::IGave, 100, "", 101, None)
            .unwrap();

        store
            .update_event(log_id, event_id, EventKind::IReceived, 250, "", None)
            .unwrap();

        let log = store.get(log_id).unwrap();
        assert_eq!(log.balance(), -250);
        assert_eq!(log.event(event_id).unwrap().kind, EventKind::IReceived);
        assert_eq!(log.event(event_id).unwrap().amount, 250);
    }

    #[test]
    fn notes_are_trimmed_and_can_be_updated() {
        let mut store = store();
        let log_id = store.create_log("Аня", "CHF", 100).unwrap();
        let event_id = store
            .add_event(
                log_id,
                EventKind::IReceived,
                300,
                "  For a laundry  ",
                101,
                None,
            )
            .unwrap();

        assert_eq!(
            store.get(log_id).unwrap().event(event_id).unwrap().note,
            "For a laundry"
        );

        store
            .update_event(
                log_id,
                event_id,
                EventKind::IReceived,
                350,
                "Laundry and soap",
                None,
            )
            .unwrap();
        assert_eq!(
            store.get(log_id).unwrap().event(event_id).unwrap().note,
            "Laundry and soap"
        );

        store
            .update_event(log_id, event_id, EventKind::IReceived, 300, "", None)
            .unwrap();
        assert_eq!(store.get(log_id).unwrap().event(event_id).unwrap().note, "");
    }

    #[test]
    fn json_round_trip_preserves_notes() {
        let mut store = store();
        let log_id = store.create_log("Аня", "CHF", 100).unwrap();
        let event_id = store
            .add_event(
                log_id,
                EventKind::IReceived,
                300,
                "For a laundry",
                101,
                None,
            )
            .unwrap();
        let json = store.to_json().unwrap();
        let loaded = Store::from_json(&json).unwrap();
        assert_eq!(
            loaded.get(log_id).unwrap().event(event_id).unwrap().note,
            "For a laundry"
        );
        assert!(json.contains("\"note\": \"For a laundry\""));
    }

    #[test]
    fn update_event_rejects_bad_amount_and_unknown_ids() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        let event_id = store
            .add_event(log_id, EventKind::IGave, 100, "", 101, None)
            .unwrap();

        assert_eq!(
            store.update_event(log_id, event_id, EventKind::IGave, 0, "", None),
            Err(Error::InvalidAmount)
        );
        assert_eq!(
            store.update_event(log_id, 999, EventKind::IGave, 100, "", None),
            Err(Error::EventNotFound(999))
        );
        assert_eq!(
            store.update_event(999, event_id, EventKind::IGave, 100, "", None),
            Err(Error::LogNotFound(999))
        );
    }

    #[test]
    fn deleting_an_event_changes_the_balance_and_can_be_undone() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        let event_id = store
            .add_event(log_id, EventKind::IGave, 1_500, "", 101, None)
            .unwrap();

        let deleted = store.delete_event(log_id, event_id, None).unwrap();
        assert_eq!(store.get(log_id).unwrap().balance(), 0);

        store.restore_event(log_id, deleted, None).unwrap();
        assert_eq!(store.get(log_id).unwrap().balance(), 1_500);
        assert_eq!(store.get(log_id).unwrap().events().len(), 1);
    }

    #[test]
    fn events_are_listed_oldest_first() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 100, "", 200, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::IGave, 200, "", 300, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::IGave, 300, "", 100, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::IGave, 400, "", 200, None)
            .unwrap();

        let amounts: Vec<i64> = store
            .get(log_id)
            .unwrap()
            .events_oldest_first()
            .iter()
            .map(|event| event.amount)
            .collect();

        assert_eq!(amounts, vec![300, 100, 400, 200]);
    }

    #[test]
    fn logs_are_listed_alphabetically() {
        let mut store = store();
        store.create_log("Боря", "", 100).unwrap();
        store.create_log("аня", "", 101).unwrap();
        store.create_log("Вика", "", 102).unwrap();

        let names: Vec<&str> = store
            .logs_by_name()
            .iter()
            .map(|log| log.name.as_str())
            .collect();

        assert_eq!(names, vec!["аня", "Боря", "Вика"]);
    }

    #[test]
    fn deleting_a_log_returns_it_for_undo() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 500, "", 101, None)
            .unwrap();

        let deleted = store.delete_log(log_id).unwrap();
        assert!(store.is_empty());
        assert_eq!(deleted.events().len(), 1);

        store.restore_logs(vec![deleted]);
        assert_eq!(store.logs().len(), 1);
        assert_eq!(store.get(log_id).unwrap().balance(), 500);
    }

    #[test]
    fn deleting_all_logs_returns_the_whole_snapshot() {
        let mut store = store();
        store.create_log("Аня", "", 100).unwrap();
        store.create_log("Боря", "", 101).unwrap();

        let snapshot = store.delete_all_logs();
        assert_eq!(snapshot.len(), 2);
        assert!(store.is_empty());

        store.restore_logs(snapshot);
        assert_eq!(store.logs().len(), 2);
    }

    #[test]
    fn restore_does_not_resurrect_a_name_that_was_taken_meanwhile() {
        let mut store = store();
        let old = store.create_log("Аня", "", 100).unwrap();
        let deleted = store.delete_log(old).unwrap();
        store.create_log("Аня", "", 101).unwrap();

        store.restore_logs(vec![deleted]);
        assert_eq!(store.logs().len(), 1);
        assert_eq!(store.logs()[0].created_at, 101);
    }

    #[test]
    fn ids_are_not_reused_after_delete_or_restore() {
        let mut store = store();
        let first = store.create_log("Аня", "", 100).unwrap();
        let deleted = store.delete_log(first).unwrap();
        let second = store.create_log("Боря", "", 101).unwrap();
        store.restore_logs(vec![deleted]);

        let third = store.create_log("Вика", "", 102).unwrap();
        assert_eq!(first, 1);
        assert_eq!(second, 2);
        assert_eq!(third, 3);
    }

    #[test]
    fn json_round_trip_preserves_logs_events_and_counters() {
        let (store, _) = log_with_events();
        let json = store.to_json().unwrap();
        let mut loaded = Store::from_json(&json).unwrap();

        assert_eq!(loaded, store);

        let next = loaded.create_log("Боря", "$", 200).unwrap();
        assert_eq!(next, 2);
    }

    #[test]
    fn from_json_repairs_missing_id_counters() {
        let json = r#"{
            "version": 1,
            "logs": [{
                "id": 7,
                "name": "Аня",
                "label": "",
                "created_at": 1,
                "events": [{
                    "id": 12,
                    "kind": "i_gave",
                    "amount": 100,
                    "created_at": 2
                }]
            }]
        }"#;

        let mut loaded = Store::from_json(json).unwrap();
        let next_log = loaded.create_log("Боря", "", 3).unwrap();
        assert_eq!(next_log, 8);

        let old_event = loaded.get(7).unwrap().event(12).unwrap();
        assert_eq!(old_event.note, "");
        let event = loaded
            .add_event(7, EventKind::IGave, 100, "", 4, None)
            .unwrap();
        assert_eq!(event, 13);
    }

    #[test]
    fn parse_amount_accepts_common_input() {
        assert_eq!(parse_amount("1500"), Ok(150_000));
        assert_eq!(parse_amount(" 1 500,50 "), Ok(150_050));
        assert_eq!(parse_amount("0.5"), Ok(50));
        assert_eq!(parse_amount("0,05"), Ok(5));
        assert_eq!(parse_amount("1.2"), Ok(120));
        assert_eq!(parse_amount("1."), Ok(100));
    }

    #[test]
    fn parse_amount_rejects_bad_input() {
        for input in ["", "   ", "0", "0,00", "-1", "abc", "1.234", "1,2,3", ".5"] {
            assert_eq!(
                parse_amount(input),
                Err(Error::InvalidAmount),
                "input: {input:?}"
            );
        }
    }

    #[test]
    fn format_amount_is_compact() {
        assert_eq!(format_amount(0), "0");
        assert_eq!(format_amount(150_000), "1500");
        assert_eq!(format_amount(150_050), "1500.50");
        assert_eq!(format_amount(150_500), "1505");
        assert_eq!(format_amount(5), "0.05");
        assert_eq!(format_amount(50), "0.50");
        assert_eq!(format_amount(-150_000), "-1500");
    }

    #[test]
    fn event_kind_keys_and_signs_are_consistent() {
        assert_eq!(EventKind::IGave.sign(), 1);
        assert_eq!(EventKind::OtherReceived.sign(), 1);
        assert_eq!(EventKind::IReceived.sign(), -1);
        assert_eq!(EventKind::OtherGave.sign(), -1);

        assert_eq!(EventKind::IGave.key(), "i_gave");
        assert_eq!(EventKind::IReceived.key(), "i_received");
        assert_eq!(EventKind::OtherGave.key(), "other_gave");
        assert_eq!(EventKind::OtherReceived.key(), "other_received");
    }

    // ── PIN protection ────────────────────────────────

    const OWNER_PIN: &str = "1111";
    const OTHER_PIN: &str = "2222";

    /// A protected log with cheap, deterministic hashes. Production logs use
    /// [`PIN_ITERATIONS`] and a random salt; verification reads the cost from
    /// the stored hash, so both forms behave identically.
    fn protected_log() -> (Store, Id) {
        let mut store = store();
        let owner = Pin::with_salt(OWNER_PIN, b"owner-salt", 1_000).unwrap();
        let other = Pin::with_salt(OTHER_PIN, b"other-salt", 1_000).unwrap();
        let log_id = store
            .create_log_inner("Аня", "₽", 100, Some((owner, other)))
            .unwrap();
        (store, log_id)
    }

    fn access() -> LogAccess<'static> {
        LogAccess::new(OWNER_PIN, OTHER_PIN)
    }

    fn pin(value: &str, salt: &[u8]) -> Pin {
        Pin::with_salt(value, salt, 1_000).unwrap()
    }

    #[test]
    fn ordinary_logs_are_not_protected() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        let log = store.get(log_id).unwrap();

        assert!(!log.is_protected());
        assert!(log.pin_owner.is_none());
        assert!(log.pin_other.is_none());
    }

    #[test]
    fn create_protected_log_hashes_both_pins() {
        let mut store = store();
        let log_id = store
            .create_protected_log("Аня", "₽", 100, OWNER_PIN, OTHER_PIN)
            .unwrap();
        let log = store.get(log_id).unwrap();

        assert!(log.is_protected());
        assert!(log.verify_pins(OWNER_PIN, OTHER_PIN));
        assert!(!log.verify_pins(OTHER_PIN, OWNER_PIN));
    }

    #[test]
    fn a_protected_log_can_be_built_from_hashes_collected_one_by_one() {
        let mut store = store();
        let owner = Pin::with_salt(OWNER_PIN, b"owner-salt", 1_000).unwrap();
        let other = Pin::with_salt(OTHER_PIN, b"other-salt", 1_000).unwrap();
        let log_id = store
            .create_log_with_pins("Аня", "₽", 100, owner, other)
            .unwrap();

        assert!(store.get(log_id).unwrap().is_protected());
        let right = access();
        store
            .add_event(log_id, EventKind::IGave, 100, "", 101, Some(&right))
            .unwrap();
        assert_eq!(store.get(log_id).unwrap().balance(), 100);
    }

    #[test]
    fn protected_log_refuses_an_event_without_both_pins() {
        let (mut store, log_id) = protected_log();

        assert_eq!(
            store.add_event(log_id, EventKind::IGave, 1_000, "", 101, None),
            Err(Error::PinsRequired)
        );
        assert_eq!(store.get(log_id).unwrap().events().len(), 0);

        let wrong = LogAccess::new(OWNER_PIN, "0000");
        assert_eq!(
            store.add_event(log_id, EventKind::IGave, 1_000, "", 101, Some(&wrong)),
            Err(Error::WrongPin)
        );
        assert_eq!(store.get(log_id).unwrap().events().len(), 0);

        let right = access();
        store
            .add_event(log_id, EventKind::IGave, 1_000, "", 101, Some(&right))
            .unwrap();
        assert_eq!(store.get(log_id).unwrap().balance(), 1_000);
    }

    #[test]
    fn each_participant_pin_is_checked_separately() {
        let (store, log_id) = protected_log();
        let log = store.get(log_id).unwrap();

        assert!(!log.verify_pins("0000", OTHER_PIN));
        assert!(!log.verify_pins(OWNER_PIN, "0000"));
        assert!(!log.verify_pins(OTHER_PIN, OTHER_PIN));
        assert!(log.verify_pins(OWNER_PIN, OTHER_PIN));
    }

    #[test]
    fn pins_are_serialized_as_hashes_not_plaintext() {
        let (store, log_id) = protected_log();
        let json = store.to_json().unwrap();

        assert!(json.contains("\"pin_owner\""));
        assert!(json.contains("\"pin_other\""));
        assert!(!json.contains(OWNER_PIN));
        assert!(!json.contains(OTHER_PIN));

        let loaded = Store::from_json(&json).unwrap();
        let log = loaded.get(log_id).unwrap();
        assert!(log.is_protected());
        assert!(log.verify_pins(OWNER_PIN, OTHER_PIN));
    }

    #[test]
    fn the_same_pin_hashes_differently_with_a_different_salt() {
        let first = Pin::with_salt("1234", b"salt-one", 1_000).unwrap();
        let second = Pin::with_salt("1234", b"salt-two", 1_000).unwrap();

        assert_ne!(first, second);
        assert!(first.verify("1234"));
        assert!(second.verify("1234"));
    }

    #[test]
    fn pins_are_digits_only() {
        for bad in ["", "12a4", "12 34", "١٢٣٤", "12-34"] {
            assert_eq!(
                Pin::with_salt(bad, b"salt", 1_000),
                Err(Error::InvalidPin),
                "pin: {bad:?}"
            );
        }
    }

    #[test]
    fn one_digit_and_32_digit_pins_are_allowed() {
        let one = Pin::with_salt("1", b"salt", 1_000).unwrap();
        assert!(one.verify("1"));

        let longest = "7".repeat(PIN_MAX_LENGTH);
        let pin = Pin::with_salt(&longest, b"salt", 1_000).unwrap();
        assert!(pin.verify(&longest));
    }

    #[test]
    fn pins_longer_than_32_digits_are_rejected() {
        let too_long = "7".repeat(PIN_MAX_LENGTH + 1);
        assert_eq!(
            Pin::with_salt(&too_long, b"salt", 1_000),
            Err(Error::InvalidPin)
        );
    }

    #[test]
    fn an_existing_log_can_be_protected_and_locks_events() {
        let mut store = store();
        let log_id = store.create_log("Аня", "", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 500, "", 101, None)
            .unwrap();

        store
            .get_mut(log_id)
            .unwrap()
            .set_pins(pin(OWNER_PIN, b"owner-salt"), pin(OTHER_PIN, b"other-salt"))
            .unwrap();
        assert!(store.get(log_id).unwrap().is_protected());
        assert_eq!(
            store.add_event(log_id, EventKind::IGave, 500, "", 102, None),
            Err(Error::PinsRequired)
        );

        let right = access();
        store
            .add_event(log_id, EventKind::IGave, 500, "", 102, Some(&right))
            .unwrap();
        assert_eq!(store.get(log_id).unwrap().balance(), 1_000);

        assert_eq!(
            store.get_mut(log_id).unwrap().set_pins(
                pin(OWNER_PIN, b"another-salt"),
                pin(OTHER_PIN, b"another-salt"),
            ),
            Err(Error::AlreadyProtected)
        );
    }

    #[test]
    fn removing_protection_needs_both_current_pins() {
        let (mut store, log_id) = protected_log();

        let wrong = LogAccess::new(OWNER_PIN, "0000");
        assert_eq!(
            store.get_mut(log_id).unwrap().remove_protection(&wrong),
            Err(Error::WrongPin)
        );
        assert!(store.get(log_id).unwrap().is_protected());

        let right = access();
        store
            .get_mut(log_id)
            .unwrap()
            .remove_protection(&right)
            .unwrap();
        assert!(!store.get(log_id).unwrap().is_protected());

        // Now events can be added without PINs again.
        store
            .add_event(log_id, EventKind::IGave, 100, "", 101, None)
            .unwrap();
        assert_eq!(
            store.get_mut(log_id).unwrap().remove_protection(&right),
            Err(Error::NotProtected)
        );
    }

    #[test]
    fn changing_pins_requires_the_old_pair() {
        let (mut store, log_id) = protected_log();
        let old = access();
        let wrong = LogAccess::new("0000", OTHER_PIN);

        assert_eq!(
            store.get_mut(log_id).unwrap().change_pins(
                &wrong,
                pin("3333", b"new-owner"),
                pin("4444", b"new-other"),
            ),
            Err(Error::WrongPin)
        );

        store
            .get_mut(log_id)
            .unwrap()
            .change_pins(&old, pin("3333", b"new-owner"), pin("4444", b"new-other"))
            .unwrap();
        let new = LogAccess::new("3333", "4444");
        store
            .add_event(log_id, EventKind::IGave, 100, "", 101, Some(&new))
            .unwrap();
        assert_eq!(
            store.add_event(log_id, EventKind::IGave, 100, "", 102, Some(&old)),
            Err(Error::WrongPin)
        );
    }

    #[test]
    fn editing_and_deleting_events_also_need_the_pins() {
        let (mut store, log_id) = protected_log();
        let right = access();
        let event_id = store
            .add_event(log_id, EventKind::IGave, 1_000, "", 101, Some(&right))
            .unwrap();

        assert_eq!(
            store.update_event(log_id, event_id, EventKind::IReceived, 1_000, "", None),
            Err(Error::PinsRequired)
        );
        assert_eq!(
            store.delete_event(log_id, event_id, None),
            Err(Error::PinsRequired)
        );

        store
            .update_event(
                log_id,
                event_id,
                EventKind::IReceived,
                1_000,
                "",
                Some(&right),
            )
            .unwrap();
        let deleted = store.delete_event(log_id, event_id, Some(&right)).unwrap();
        store.restore_event(log_id, deleted, Some(&right)).unwrap();

        assert_eq!(store.get(log_id).unwrap().events().len(), 1);
    }

    #[test]
    fn a_half_written_protected_log_stays_locked() {
        // A corrupted file with only one of the two hashes must fail closed.
        let owner = pin(OWNER_PIN, b"owner-salt");
        let json = format!(
            r#"{{
                "version": 1,
                "logs": [{{
                    "id": 1,
                    "name": "Аня",
                    "label": "",
                    "created_at": 100,
                    "pin_owner": {},
                    "events": []
                }}]
            }}"#,
            serde_json::to_string(&owner).unwrap()
        );
        let mut store = Store::from_json(&json).unwrap();

        assert!(store.get(1).unwrap().is_protected());
        assert!(!store.get(1).unwrap().verify_pins(OWNER_PIN, OTHER_PIN));
        assert_eq!(
            store.add_event(1, EventKind::IGave, 100, "", 101, None),
            Err(Error::PinsRequired)
        );
    }
}
