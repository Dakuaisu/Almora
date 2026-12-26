# alm-app (Tauri development trial)

Rust renders every screen's HTML from `alm-core` results; `ui/glue.js` only sends the
clicked action and form fields and shows the returned HTML. The default authority is a seeded
synthetic simulation (`alm-core` feature `demo-fixture`); screens read the device's projection of
that authority or an explicitly configured REST authority. For offline fixture and installer
preparation, see the [pre-test handoff](../../rehearsal/PRETEST.md).

Development commands for a separate run, from `phase2-local` for desktop and from this crate
for Android:

```sh
cargo run --locked --offline -p alm-app
cargo tauri android build --debug --apk --target aarch64 -- --locked --offline
```

## Generic glue

`ui/glue.js` has no screen code. Rust markup drives four generic behaviours:
`<template id="screen-modal">` opens the overlay (its × carries the closing command);
`form[data-live]` sends its fields plus `_changed` after typing and replaces the
`data-target` fragment; `input[data-search]` lists Rust options whose `data-fill` query
string fills the form (`data-submit` submits an intent); `button[data-copy]` writes the
command's text to the clipboard. The [UI check script](../../scripts/ui_checks.sh) selects the
browser-free Node tests. `tablet-parity.test.cjs` and `esc-parity.test.cjs` need a separately
configured Chrome run.

## DEC-035 packet display

`src/quantity_display.rs` formats exact nonnegative packet ratios with Indian digit grouping
and the HTML `fmtN` display precision (two decimal places, rounded, without trailing zeroes).
It formats exact stock piece counts using the current nonzero pack size, for example 93 pieces
in a pack of 10 as `9 + 3pc`; exact multiples remain whole packets. Display rounding never
changes stored quantities. The existing integer grouping helper is shared with GST printing.

Stock, Reorder, Order, Products and dead-stock labels use the current ledger's exact piece
count and current pack. Dashboard and Sales add the exact packet ratios from each sale's frozen
pack snapshots before formatting. Stock quantities come from the same checkpoint's Owner book
or cost-free Manager book; no whole-packet `on_hand` field is reinterpreted as pieces. Manager
views continue to exclude buy rates, FIFO lots, stock value and profit (DEC-034).

Owner **Reports** includes **Daily Movement**, **Monthly Movement**, and **Movement Register**
with date or period selectors. They use the core's exact piece ledger and frozen receipt, sale
and count snapshots; totals are summed before formatting with the display pack. Missing historical
snapshots show as unavailable. The older whole-packet movement API remains for compatibility.
See the [source views](src/views/report_movement.rs), the [DEC-035 rule](../../../docs/DECISIONS.md#dec-035-fractional-packets-round-money-to-the-paisa-per-bill-open-014)
and the [saved development evidence](../../../docs/RESULTS.md#release-gate-and-hosted-test-project).
Frozen HTML references for packet display: `ALM_Business_Manager.html` lines 394–398, 1033–1062,
1150–1157, 2760–2799 and 6110–6129.

## Platform notes

- **Android safe area.** The system-bar and display-cutout padding is applied natively in
  `gen/android/app/src/main/java/in/alm/trial/MainActivity.kt` (a
  `setOnApplyWindowInsetsListener` on the content view that pads it by the system bars, cutout
  and on-screen keyboard (IME), so the WebView ends at the keyboard and search lists stay visible). `tauri android init` regenerates `gen/android`
  and overwrites this file: reapply the listener after any regeneration and re-check that the
  header clears the status bar and the footer clears the navigation bar.
- **Android printing and sharing** go through the same `MainActivity.kt` (`AlmAndroid.print`
  via `PrintManager`, `AlmAndroid.share` via `ACTION_SEND`); they are lost on regeneration too.
- **Android Back key.** `MainActivity.kt` asks the page (`window.almBack` in `ui/glue.js`): it
  closes a dialog as Esc does or goes back a screen, and on the first screen the app moves to the
  background. Reapply the callback after any regeneration.
- **macOS printing.** WKWebView ignores `window.print()`, so the page calls the
  `print_page` command (`WebviewWindow::print()`).
- **Device date.** The page sends the device's local calendar date once at start (`start`
  command). The authority separately checks its shop day for the Manager's Cash Book. A
  [fixed-date rehearsal](../../rehearsal/WALKTHROUGH.md#offline-gui-fixture-gate) needs both.
