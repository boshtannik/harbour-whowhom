//! Offline person-to-person debt log.
//!
//! The crate is deliberately free of Qt and of any file-system access: the GUI
//! layer owns the JSON file, while everything that can be reasoned about — the
//! logs, their events, the running balance, name uniqueness and optional
//! two-participant PIN protection — lives here and is covered by ordinary unit
//! tests.

pub mod log;
pub mod receipt;

pub use log::{
    format_amount, parse_amount, Error, Event, EventKind, Id, Log, LogAccess, Pin, Store,
    Timestamp, PIN_ITERATIONS, PIN_MAX_LENGTH,
};
pub use receipt::{render_receipt, ReceiptLanguage};
