//! Shared receipt renderer for one log.
//!
//! The receipt is plain text so it can be sent through any Sailfish sharing
//! target. All wording lives here (in the core crate) and is covered by host
//! tests; the QML side only supplies the selected language and the device's
//! UTC offset.

use crate::{format_amount, Event, EventKind, Log, Timestamp};

const RULE_WIDTH: usize = 32;
const RULE_EQUALS: &str = "================================";
const RULE_DASHES: &str = "--------------------------------";

/// Languages the receipt generator can produce.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptLanguage {
    English,
    German,
    French,
    Italian,
    Finnish,
    Russian,
    Ukrainian,
}

impl ReceiptLanguage {
    pub const ALL: [ReceiptLanguage; 7] = [
        ReceiptLanguage::English,
        ReceiptLanguage::German,
        ReceiptLanguage::French,
        ReceiptLanguage::Italian,
        ReceiptLanguage::Finnish,
        ReceiptLanguage::Russian,
        ReceiptLanguage::Ukrainian,
    ];

    /// Short locale code (`en`, `de`, …).
    pub fn code(self) -> &'static str {
        match self {
            ReceiptLanguage::English => "en",
            ReceiptLanguage::German => "de",
            ReceiptLanguage::French => "fr",
            ReceiptLanguage::Italian => "it",
            ReceiptLanguage::Finnish => "fi",
            ReceiptLanguage::Russian => "ru",
            ReceiptLanguage::Ukrainian => "uk",
        }
    }

    /// Name shown in the language picker, written in the language itself.
    pub fn native_name(self) -> &'static str {
        match self {
            ReceiptLanguage::English => "English",
            ReceiptLanguage::German => "Deutsch",
            ReceiptLanguage::French => "Français",
            ReceiptLanguage::Italian => "Italiano",
            ReceiptLanguage::Finnish => "Suomi",
            ReceiptLanguage::Russian => "Русский",
            ReceiptLanguage::Ukrainian => "Українська",
        }
    }

    /// Resolve a locale like `ru_RU`, `ru-RU` or `ru`. Unknown languages fall
    /// back to English.
    pub fn from_code(code: &str) -> Self {
        let lowered = code.trim().to_ascii_lowercase();
        let prefix = lowered
            .split(|ch| ch == '_' || ch == '-')
            .next()
            .unwrap_or("");
        match prefix {
            "de" => ReceiptLanguage::German,
            "fr" => ReceiptLanguage::French,
            "it" => ReceiptLanguage::Italian,
            "fi" => ReceiptLanguage::Finnish,
            "ru" => ReceiptLanguage::Russian,
            "uk" => ReceiptLanguage::Ukrainian,
            _ => ReceiptLanguage::English,
        }
    }

    fn strings(self) -> &'static Strings {
        match self {
            ReceiptLanguage::English => &EN,
            ReceiptLanguage::German => &DE,
            ReceiptLanguage::French => &FR,
            ReceiptLanguage::Italian => &IT,
            ReceiptLanguage::Finnish => &FI,
            ReceiptLanguage::Russian => &RU,
            ReceiptLanguage::Ukrainian => &UK,
        }
    }
}

struct Strings {
    title: &'static str,
    subtitle: &'static str,
    log: &'static str,
    label: &'static str,
    period: &'static str,
    entries: &'static str,
    note: &'static str,
    running_balance: &'static str,
    balance: &'static str,
    generated_with: &'static str,
    no_entries: &'static str,
    i_gave: &'static str,
    i_received: &'static str,
    other_gave: &'static str,
    other_received: &'static str,
    you_owe_me: &'static str,
    i_owe_you: &'static str,
    settled: &'static str,
}

static EN: Strings = Strings {
    title: "WHO WHOM",
    subtitle: "Debt receipt",
    log: "Log",
    label: "Label",
    period: "Period",
    entries: "Entries",
    note: "Note",
    running_balance: "Running balance",
    balance: "Balance",
    generated_with: "Generated with Who Whom",
    no_entries: "No entries yet",
    i_gave: "I gave (You received)",
    i_received: "I received (You gave)",
    other_gave: "You gave",
    other_received: "You received",
    you_owe_me: "You owe me",
    i_owe_you: "I owe you",
    settled: "Settled",
};

static DE: Strings = Strings {
    title: "WER WEM",
    subtitle: "Abrechnung",
    log: "Protokoll",
    label: "Bezeichnung",
    period: "Zeitraum",
    entries: "Einträge",
    note: "Notiz",
    running_balance: "Laufender Saldo",
    balance: "Saldo",
    generated_with: "Erstellt mit Wer wem",
    no_entries: "Noch keine Einträge",
    i_gave: "Ich habe gegeben (Du hast erhalten)",
    i_received: "Ich habe erhalten (Du hast gegeben)",
    other_gave: "Du hast gegeben",
    other_received: "Du hast erhalten",
    you_owe_me: "Du schuldest mir",
    i_owe_you: "Ich schulde dir",
    settled: "Ausgeglichen",
};

static FR: Strings = Strings {
    title: "QUI À QUI",
    subtitle: "Reçu de dette",
    log: "Journal",
    label: "Libellé",
    period: "Période",
    entries: "Entrées",
    note: "Note",
    running_balance: "Solde courant",
    balance: "Solde",
    generated_with: "Généré avec Qui à qui",
    no_entries: "Aucune entrée pour l’instant",
    i_gave: "J’ai donné (Tu as reçu)",
    i_received: "J’ai reçu (Tu as donné)",
    other_gave: "Tu as donné",
    other_received: "Tu as reçu",
    you_owe_me: "Tu me dois",
    i_owe_you: "Je te dois",
    settled: "Réglé",
};

static IT: Strings = Strings {
    title: "CHI A CHI",
    subtitle: "Ricevuta del debito",
    log: "Registro",
    label: "Etichetta",
    period: "Periodo",
    entries: "Voci",
    note: "Nota",
    running_balance: "Saldo progressivo",
    balance: "Saldo",
    generated_with: "Generato con Chi a chi",
    no_entries: "Nessuna voce",
    i_gave: "Ho dato (Hai ricevuto)",
    i_received: "Ho ricevuto (Hai dato)",
    other_gave: "Hai dato",
    other_received: "Hai ricevuto",
    you_owe_me: "Mi devi",
    i_owe_you: "Ti devo",
    settled: "Saldato",
};

static FI: Strings = Strings {
    title: "KUKA KENELLE",
    subtitle: "Velkakuitti",
    log: "Loki",
    label: "Tunniste",
    period: "Jakso",
    entries: "Merkinnät",
    note: "Muistiinpano",
    running_balance: "Juokseva saldo",
    balance: "Saldo",
    generated_with: "Luotu sovelluksella Kuka kenelle",
    no_entries: "Ei vielä merkintöjä",
    i_gave: "Annoin (Sinä sait)",
    i_received: "Sain (Sinä annoit)",
    other_gave: "Sinä annoit",
    other_received: "Sinä sait",
    you_owe_me: "Olet minulle velkaa",
    i_owe_you: "Olen sinulle velkaa",
    settled: "Tasattu",
};

static RU: Strings = Strings {
    title: "КТО КОМУ",
    subtitle: "Долговая квитанция",
    log: "Лог",
    label: "Метка",
    period: "Период",
    entries: "Записи",
    note: "Заметка",
    running_balance: "Текущий баланс",
    balance: "Баланс",
    generated_with: "Создано в Кто кому",
    no_entries: "Записей пока нет",
    i_gave: "Я дал (Ты получил)",
    i_received: "Я получил (Ты дал)",
    other_gave: "Ты дал",
    other_received: "Ты получил",
    you_owe_me: "Ты должен мне",
    i_owe_you: "Я должен тебе",
    settled: "В расчёте",
};

static UK: Strings = Strings {
    title: "ХТО КОМУ",
    subtitle: "Боргова квитанція",
    log: "Журнал",
    label: "Мітка",
    period: "Період",
    entries: "Записи",
    note: "Нотатка",
    running_balance: "Поточний баланс",
    balance: "Баланс",
    generated_with: "Створено в Хто кому",
    no_entries: "Записів ще немає",
    i_gave: "Я дав (Ти отримав)",
    i_received: "Я отримав (Ти дав)",
    other_gave: "Ти дав",
    other_received: "Ти отримав",
    you_owe_me: "Ти винен мені",
    i_owe_you: "Я винен тобі",
    settled: "Розраховано",
};

/// Render a plain-text receipt for `log`.
///
/// The receipt is written from the sender's point of view, addressing the
/// other participant as “You”. Entries are listed oldest first with a running
/// balance; a positive balance means “You owe me”, a negative one means “I owe
/// you”. `utc_offset_minutes` is the local offset east of UTC (for example
/// +180 for UTC+3).
pub fn render_receipt(log: &Log, language: ReceiptLanguage, utc_offset_minutes: i32) -> String {
    let s = language.strings();
    let events = log.events_oldest_first();
    let mut lines: Vec<String> = Vec::new();

    lines.push(RULE_EQUALS.to_string());
    lines.push(center(s.title, RULE_WIDTH));
    lines.push(center(s.subtitle, RULE_WIDTH));
    lines.push(RULE_EQUALS.to_string());

    let field_width = [s.log, s.label, s.period, s.entries]
        .iter()
        .map(|label| label.chars().count())
        .max()
        .unwrap_or(0)
        + 1;
    lines.push(field_line(s.log, &log.name, field_width));
    if !log.label.is_empty() {
        lines.push(field_line(s.label, &log.label, field_width));
    }
    if let (Some(first), Some(last)) = (events.first(), events.last()) {
        let first_date = format_date(first.created_at, utc_offset_minutes);
        let last_date = format_date(last.created_at, utc_offset_minutes);
        let period = if first_date == last_date {
            first_date
        } else {
            format!("{first_date} – {last_date}")
        };
        lines.push(field_line(s.period, &period, field_width));
    }
    lines.push(field_line(
        s.entries,
        &events.len().to_string(),
        field_width,
    ));
    lines.push(String::new());

    if events.is_empty() {
        lines.push(s.no_entries.to_string());
        lines.push(String::new());
    } else {
        let mut balance: i64 = 0;
        for (index, event) in events.iter().enumerate() {
            if index > 0 {
                lines.push(String::new());
            }
            let event_time = format_datetime(event.created_at, utc_offset_minutes);
            lines.push(event_time);
            lines.push(format!(
                "{} {}",
                action_label(s, event.kind),
                amount_text(event.amount, &log.label)
            ));
            if !event.note.is_empty() {
                lines.push(format!("{}: {}", s.note, event.note));
            }
            balance += event.signed_amount();
            lines.push(format!(
                "{}: {}",
                s.running_balance,
                balance_phrase(s, balance, &log.label)
            ));
        }
    }

    lines.push(RULE_DASHES.to_string());
    lines.push(format!(
        "{}: {}",
        s.balance,
        balance_phrase(s, log.balance(), &log.label)
    ));
    lines.push(RULE_DASHES.to_string());
    lines.push(s.generated_with.to_string());

    lines.join("\n")
}

fn action_label(s: &Strings, kind: EventKind) -> &'static str {
    match kind {
        EventKind::IGave => s.i_gave,
        EventKind::IReceived => s.i_received,
        EventKind::OtherGave => s.other_gave,
        EventKind::OtherReceived => s.other_received,
    }
}

fn balance_phrase(s: &Strings, balance: i64, unit: &str) -> String {
    if balance > 0 {
        format!("{} {}", s.you_owe_me, amount_text(balance, unit))
    } else if balance < 0 {
        format!("{} {}", s.i_owe_you, amount_text(balance, unit))
    } else {
        s.settled.to_string()
    }
}

fn amount_text(amount: i64, unit: &str) -> String {
    let value = format_display_amount(amount.abs());
    if unit.is_empty() {
        value
    } else {
        format!("{value} {unit}")
    }
}

/// Display amount with space-grouped thousands and a comma before decimals
/// (`150050` -> `1 500,50`), matching the rest of the app.
fn format_display_amount(amount: i64) -> String {
    let plain = format_amount(amount);
    let (whole, fraction) = match plain.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (plain.as_str(), None),
    };
    let digits = whole.as_bytes();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, byte) in digits.iter().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(' ');
        }
        grouped.push(*byte as char);
    }
    match fraction {
        Some(fraction) => format!("{grouped},{fraction}"),
        None => grouped,
    }
}

fn field_line(label: &str, value: &str, width: usize) -> String {
    let head = format!("{label}:");
    format!("{head:<width$} {value}")
}

fn center(text: &str, width: usize) -> String {
    let length = text.chars().count();
    if length >= width {
        return text.to_string();
    }
    let left = (width - length) / 2;
    format!("{}{text}", " ".repeat(left))
}

fn format_date(timestamp: Timestamp, utc_offset_minutes: i32) -> String {
    let (year, month, day, _, _) = local_parts(timestamp, utc_offset_minutes);
    format!("{day:02}.{month:02}.{year:04}")
}

fn format_datetime(timestamp: Timestamp, utc_offset_minutes: i32) -> String {
    let (year, month, day, hour, minute) = local_parts(timestamp, utc_offset_minutes);
    format!("{day:02}.{month:02}.{year:04} {hour:02}:{minute:02}")
}

fn local_parts(timestamp: Timestamp, utc_offset_minutes: i32) -> (i64, u32, u32, u32, u32) {
    let local_seconds = timestamp + i64::from(utc_offset_minutes) * 60;
    let days = local_seconds.div_euclid(86_400);
    let seconds = local_seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = (seconds / 3_600) as u32;
    let minute = ((seconds % 3_600) / 60) as u32;
    (year, month, day, hour, minute)
}

/// Convert days since 1970-01-01 to a proleptic Gregorian date.
/// Uses Howard Hinnant's civil-from-days algorithm.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    const T1: Timestamp = 1_796_116_500; // 2026-12-01 09:15 UTC
    const T2: Timestamp = 1_796_307_600; // 2026-12-03 14:20 UTC
    const T3: Timestamp = 1_796_925_900; // 2026-12-10 18:05 UTC
    const T4: Timestamp = 1_797_766_800; // 2026-12-20 11:40 UTC

    fn sample_log() -> (Store, crate::Id) {
        let mut store = Store::default();
        let log_id = store.create_log("Anna", "CHF", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 1_000, "groceries", T1, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::IReceived, 300, "For a laundry", T2, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::OtherGave, 500, "", T3, None)
            .unwrap();
        store
            .add_event(
                log_id,
                EventKind::OtherReceived,
                400,
                "cinema tickets",
                T4,
                None,
            )
            .unwrap();
        (store, log_id)
    }

    #[test]
    fn english_receipt_matches_the_agreed_layout() {
        let (store, log_id) = sample_log();
        let receipt = render_receipt(store.get(log_id).unwrap(), ReceiptLanguage::English, 0);
        let expected = "\
================================
            WHO WHOM
          Debt receipt
================================
Log:     Anna
Label:   CHF
Period:  01.12.2026 – 20.12.2026
Entries: 4

01.12.2026 09:15
I gave (You received) 10 CHF
Note: groceries
Running balance: You owe me 10 CHF

03.12.2026 14:20
I received (You gave) 3 CHF
Note: For a laundry
Running balance: You owe me 7 CHF

10.12.2026 18:05
You gave 5 CHF
Running balance: You owe me 2 CHF

20.12.2026 11:40
You received 4 CHF
Note: cinema tickets
Running balance: You owe me 6 CHF
--------------------------------
Balance: You owe me 6 CHF
--------------------------------
Generated with Who Whom";
        assert_eq!(receipt, expected);
    }

    #[test]
    fn receipt_shows_i_owe_you_when_balance_is_negative() {
        let mut store = Store::default();
        let log_id = store.create_log("Anna", "CHF", 100).unwrap();
        store
            .add_event(log_id, EventKind::IReceived, 300, "", T1, None)
            .unwrap();
        let receipt = render_receipt(store.get(log_id).unwrap(), ReceiptLanguage::English, 0);
        assert!(receipt.contains("Running balance: I owe you 3 CHF"));
        assert!(receipt.contains("Balance: I owe you 3 CHF"));
        assert!(!receipt.contains("You owe me"));
    }

    #[test]
    fn receipt_is_settled_for_zero_balance_and_empty_log() {
        let mut store = Store::default();
        let log_id = store.create_log("Anna", "", 100).unwrap();
        let empty = render_receipt(store.get(log_id).unwrap(), ReceiptLanguage::English, 0);
        assert!(empty.contains("Entries: 0"));
        assert!(empty.contains("No entries yet"));
        assert!(empty.contains("Balance: Settled"));
        assert!(!empty.contains("Period:"));
        assert!(!empty.contains("Label:"));

        store
            .add_event(log_id, EventKind::IGave, 500, "", T1, None)
            .unwrap();
        store
            .add_event(log_id, EventKind::IReceived, 500, "", T2, None)
            .unwrap();
        let settled = render_receipt(store.get(log_id).unwrap(), ReceiptLanguage::English, 0);
        assert!(settled.contains("Running balance: Settled"));
        assert!(settled.contains("Balance: Settled"));
    }

    #[test]
    fn receipt_uses_the_selected_language() {
        let (store, log_id) = sample_log();
        let log = store.get(log_id).unwrap();
        let ru = render_receipt(log, ReceiptLanguage::Russian, 0);
        assert!(ru.contains("КТО КОМУ"));
        assert!(ru.contains("Я дал (Ты получил) 10 CHF"));
        assert!(ru.contains("Ты должен мне 10 CHF"));
        assert!(ru.contains("Баланс: Ты должен мне 6 CHF"));
        assert!(ru.contains("Создано в Кто кому"));

        let de = render_receipt(log, ReceiptLanguage::German, 0);
        assert!(de.contains("WER WEM"));
        assert!(de.contains("Ich habe gegeben (Du hast erhalten) 10 CHF"));
        assert!(de.contains("Du schuldest mir 10 CHF"));

        let fr = render_receipt(log, ReceiptLanguage::French, 0);
        assert!(fr.contains("QUI À QUI"));
        assert!(fr.contains("Tu me dois 10 CHF"));

        let it = render_receipt(log, ReceiptLanguage::Italian, 0);
        assert!(it.contains("CHI A CHI"));
        assert!(it.contains("Mi devi 10 CHF"));

        let fi = render_receipt(log, ReceiptLanguage::Finnish, 0);
        assert!(fi.contains("KUKA KENELLE"));
        assert!(fi.contains("Olet minulle velkaa 10 CHF"));

        let uk = render_receipt(log, ReceiptLanguage::Ukrainian, 0);
        assert!(uk.contains("ХТО КОМУ"));
        assert!(uk.contains("Ти винен мені 10 CHF"));

        let titles = [
            "WHO WHOM",
            "WER WEM",
            "QUI À QUI",
            "CHI A CHI",
            "KUKA KENELLE",
            "КТО КОМУ",
            "ХТО КОМУ",
        ];
        for (language, title) in ReceiptLanguage::ALL.into_iter().zip(titles) {
            let text = render_receipt(log, language, 0);
            assert!(text.contains(title), "missing title for {language:?}");
            if language != ReceiptLanguage::English {
                assert!(!text.contains("I gave (You received)"));
            }
        }
    }

    #[test]
    fn language_codes_resolve_and_unknown_falls_back_to_english() {
        assert_eq!(
            ReceiptLanguage::from_code("ru_RU"),
            ReceiptLanguage::Russian
        );
        assert_eq!(
            ReceiptLanguage::from_code("uk-UA"),
            ReceiptLanguage::Ukrainian
        );
        assert_eq!(ReceiptLanguage::from_code("de"), ReceiptLanguage::German);
        assert_eq!(ReceiptLanguage::from_code("fr_FR"), ReceiptLanguage::French);
        assert_eq!(
            ReceiptLanguage::from_code("it_IT"),
            ReceiptLanguage::Italian
        );
        assert_eq!(
            ReceiptLanguage::from_code("fi_FI"),
            ReceiptLanguage::Finnish
        );
        assert_eq!(
            ReceiptLanguage::from_code("es_ES"),
            ReceiptLanguage::English
        );
        assert_eq!(ReceiptLanguage::from_code(""), ReceiptLanguage::English);
    }

    #[test]
    fn timezone_offset_shifts_dates_and_times() {
        assert_eq!(format_datetime(T1, 0), "01.12.2026 09:15");
        assert_eq!(format_datetime(T1, 180), "01.12.2026 12:15");
        assert_eq!(format_datetime(T1, -300), "01.12.2026 04:15");
        assert_eq!(format_datetime(0, 0), "01.01.1970 00:00");
        assert_eq!(format_datetime(0, 180), "01.01.1970 03:00");
        assert_eq!(format_date(0, -60), "31.12.1969");
    }

    #[test]
    fn amounts_are_grouped_and_notes_are_optional() {
        let mut store = Store::default();
        let log_id = store.create_log("Anna", "CHF", 100).unwrap();
        store
            .add_event(log_id, EventKind::IGave, 150_050, "", T1, None)
            .unwrap();
        let log = store.get(log_id).unwrap();
        let receipt = render_receipt(log, ReceiptLanguage::English, 0);
        assert!(receipt.contains("I gave (You received) 1 500,50 CHF"));
        assert!(receipt.contains("Label:"));
        assert!(!receipt.contains("Note:"));
    }
}
