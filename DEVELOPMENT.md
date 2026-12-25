# harbour-whowhom — Development & Architecture

> Packaged and distributed as **harbour-whowhom**.

Offline person-to-person debt log for **Sailfish OS**, built with a Rust core (`whowhom-core`), a `qmetaobject-sfos-rs` / `sailors` QML bridge, and a Sailfish Silica UI.

## Data model (`whowhom-core`)

All business logic, arithmetic, validation, JSON serialization, and PIN verification live in `core/` (`whowhom-core`), which has no Qt or filesystem dependencies and can be tested directly on the host.

### Log

- `id` — internal monotonically increasing identifier (never reused);
- `name` — required unique name (case- and whitespace-insensitive comparison);
- `label` — optional free-form string (currency, unit, or note);
- `created_at` — creation timestamp (Unix seconds);
- `pin_owner`, `pin_other` — optional hashed PIN structs (`salt`, `hash`, `iterations`);
- `events` — list of entries in the log.

### Event

- `id` — internal monotonically increasing identifier;
- `kind` — one of four actions:
  - `i_gave` — "I gave"
  - `i_received` — "I received"
  - `other_gave` — "Other person gave"
  - `other_received` — "Other person received"
- `amount` — positive integer amount in hundredths (`150000` = `1500.00`);
- `note` — optional free-form note (for example, “For a laundry”); omitted from JSON when empty and defaults to empty for older files;
- `created_at` — entry creation timestamp (Unix seconds).

`i_gave` and `other_received` increase the balance in the same direction; `i_received` and `other_gave` move it in the opposite direction.

## Balance

```text
balance = Σ(I gave) + Σ(Other person received)
        − Σ(I received) − Σ(Other person gave)
```

- `balance > 0` → `owed` ("Owed to me")
- `balance < 0` → `owe` ("I owe")
- `balance == 0` → `settled` ("Settled")

Amounts are stored as integer hundredths (`i64`) to avoid floating-point rounding issues.

## Two-PIN protection

A log is created unprotected by default. When **Protect with PINs** is enabled (either during creation or later), each participant sets a numeric PIN (1–32 digits).

- Both PINs are required to add, edit, or delete entries, as well as to change PINs or remove protection.
- PIN verification and all event mutations live inside `Log` (`Log::check_access`, `Log::add_event`, `Log::update_event`, `Log::delete_event`, `Log::restore_event`, `Log::set_pins`, `Log::change_pins`, `Log::remove_protection`). `pin_owner` and `pin_other` are private fields.
- There is no separate `protected` boolean stored in JSON: a log is protected if and only if both `pin_owner` and `pin_other` are present. If a file is corrupted and only one hash is present, access remains locked.
- Plaintext PINs are never saved. Each PIN is hashed with a random salt and 120,000 rounds of SHA-256, and verified with constant-time comparison.
- Renaming a log, editing its label, or deleting a log/all logs (with Silica remorse undo) does not require PINs.

## Shared receipt (`whowhom-core::receipt`)

- `render_receipt(&Log, ReceiptLanguage, utc_offset_minutes)` generates the plain-text receipt shared from the log page. It contains the log name and label, period, entries oldest-first with date/time, action wording, optional note, running balance, final balance, and all seven receipt languages.
- The receipt is addressed to the other participant as **You**: `I gave (You received)`, `I received (You gave)`, `You gave`, `You received`; running balance uses `You owe me …`, `I owe you …` or `Settled`.
- Times are rendered with `dd.MM.yyyy HH:mm`; the QML page supplies the device's UTC offset in minutes.
- `qml/pages/SharePage.qml` lets the user choose one of the seven languages (defaulting to the app/system language), previews the receipt, and triggers `Sailfish.Share.ShareAction` with `text/plain` content.

## Storage & QML bridge

- `src/storage.rs` persists `data.json` atomically inside the application data directory.
- `src/bridge/app.rs` exposes `AppBridge` to QML, returning stable keys (`i_gave`, `owed`, `wrong_pin`, etc.) that `qml/components/Labels.qml` translates via `qsTr()`.
- `src/main.rs` loads the matching `translations/harbour-whowhom-<locale>.qm` catalog via `install_default_translator()`.

## Checks & Tests

```sh
# Unit tests for the core crate
cargo test -p whowhom-core

# Linter
cargo clippy -p whowhom-core --all-targets

# QML linter (requires Qt qmllint)
find qml -name '*.qml' -exec qmllint {} +

# Verify all .ts/.qm translation catalogs are complete and compiled
./tools/check_translations.sh --strict
```

## Icons

Icons (`86x86`, `108x108`, `128x128`, `172x172`) are generated from `tools/gen-icon.py`:

```sh
python3 tools/gen-icon.py
```

## Building RPM (Sailfish OS 5.1, aarch64)

RPMs are built via `mb2` inside the `sailo-rs` Docker image (`registry.gitlab.com/whisperfish/sailo-rs/rust-aarch64-5.1.0.11:sfos-5-1`):

```sh
./mbuild.sh                              # debug aarch64 build
./mbuild.sh --release                    # release aarch64 build
./mbuild.sh --release --armv7hl          # release 32-bit ARM (armv7hl) build
./mbuild.sh --release --both             # build both arches with one Release
```

`mbuild.sh` runs `tools/check_translations.sh --strict`, automatically bumps `Release` in `rpm/harbour-whowhom.spec` once per invocation, and selects the matching `sailo-rs` Docker image and Sailfish target for each architecture. The spec derives the Rust target triple, cross-compiler prefix and qmake path from `%{_target_cpu}` / `%{_libdir}`, so it works for both `aarch64` and `armv7hl`.
