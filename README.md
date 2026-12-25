<p align="center">
  <img src="icons/172x172/harbour-whowhom.png" width="128" alt="harbour-whowhom icon">
</p>

<h1 align="center">Who Whom for Sailfish OS</h1>

<p align="center"><strong>Simple offline person-to-person debt log.</strong></p>

**Who Whom** (`harbour-whowhom`) keeps track of who owes whom in your everyday interactions. Each person or shared story gets an independent log with its own entries, optional label (`₽`, `$`, `€`, `tickets`, …), and a clear running balance. No internet connection, accounts, or special permissions are needed — all data stays locally on your phone.

## What you can do

- **Keep separate logs per person.** Create a dedicated log with a unique name and an optional label for currency, units, or a short note.
- **Record entries in plain language.** Choose from four actions: *I gave*, *I received*, *Other person gave*, or *Other person received*, and add an optional note (for example, “For a laundry”).
- **See the balance at a glance.** Every log shows the running total in its bottom bar (*Owed to me*, *I owe*, or *Settled*), and the main list summarizes every log.
- **Protect shared logs with two PINs.** Enable two-PIN protection so both participants enter their own numeric PIN. Neither person can add, edit, or delete entries without both PINs.
- **Avoid accidental deletions.** Removing an entry, a log, or all logs uses Sailfish remorse timers so you can undo before it becomes permanent.
- **Share a receipt.** Open a log, choose **Share** from the pull-down menu, preview the plain-text receipt (history with dates, amounts, notes and running balance), choose the receipt language, and send it through any Sailfish app that supports sharing.

## How to use

1. **Create a log:** Pull down on the main page and tap **Create new log**. Enter a name (for example, a person's name), an optional label (`$`, `€`, `tickets`, etc.), and optionally enable **Protect with PINs** to have each participant set their own numeric PIN.
2. **Add an entry:** Open a log, pull down, and tap **Add entry**. Select what happened (*I gave*, *I received*, *Other person gave*, or *Other person received*), enter a positive amount, and optionally add a note. The timestamp is recorded automatically.
3. **Check the balance:** The bottom bar of the log always shows the current state (*Owed to me*, *I owe*, or *Settled*) and total amount.
4. **Edit or manage:**
   - Tap or long-press an entry to edit or delete it.
   - Long-press a log on the main list (or use the pull-down menu inside the log) to rename it, edit its label, protect/change/remove PINs, or delete it.
   - **Share the log:** Pull down in a log and tap **Share**. Pick the receipt language, check the preview, and tap **Share** to send the receipt via the system share sheet.
- Use **Delete all logs** from the main pull-down menu if you want to clear everything (8-second undo timer).

## Languages

The UI is localized into:

- English (`en`)
- German (`de`)
- French (`fr`)
- Italian (`it`)
- Finnish (`fi`)
- Russian (`ru`)
- Ukrainian (`uk`)

Shared receipts can be generated in any of these languages, independently of the UI language.

## Compatibility

Currently distributed as **harbour-whowhom** for **aarch64** devices running **Sailfish OS 5.1**. The build script can also produce an **armv7hl** (32-bit ARM) RPM with `./mbuild.sh --release --armv7hl`.

## For developers

Architecture notes, PIN hashing details, host tests, translation checks, and RPM build instructions are in [DEVELOPMENT.md](DEVELOPMENT.md).

## License

MIT. See [LICENSE](LICENSE).
