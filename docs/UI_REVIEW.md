# UI Review — ALM Business Manager (`alm-app` on Windows)

Audited and improved on **Windows** against the real running Tauri WebView2 app (`Edg/159.0.4402.78`, `TAURI_CONFIG` identifier `in.alm.uicheck`, isolated from installed `ALM Trial`) and the frozen legacy HTML (`C:\ALM-private\ALM_Business_Manager.html`, opened via an isolated copy in an empty Chrome profile with all external egress aborted). Made-up synthetic data only. Screenshots are kept outside the repository in `C:\ALM-private\shots\`.

## 1. Baseline vs. Final Test Results

| Check | Baseline | Final | Notes |
| --- | --- | --- | --- |
| `cargo fmt --all -- --check` | **PASS** (exit 0) | **PASS** (exit 0) | Clean. |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | **PASS** (exit 0) | **PASS** (exit 0) | Clean. |
| `cargo test --workspace --locked --no-fail-fast` (`ALM_SKIP_PERF=1`, `ALM_FROZEN_HTML=C:\ALM-private\ALM_Business_Manager.html`) | **PASS** (1,741 passed, 0 failed, 242 ignored) | **PASS** (1,741 passed, 0 failed, 242 ignored) | Ignored tests require Postgres/PostgREST. Updated 14 exact markup assertions whose look was changed on purpose (dark-mode PO/GST badges and per-figure Reports `.priv`). |
| `node --test tests/glue-*.test.cjs` (5 files) | **PASS** (118 passed, 0 failed) | **PASS** (118 passed, 0 failed) | All passed untouched. |
| `node --test tests/*-parity.test.cjs` (6 files, `ALM_TEST_CHROME=chrome.exe`) | **PARTIAL** (16 passed, 10 failed) | **PARTIAL** (20 passed, 6 failed) | All 6 remaining failures are pre-existing Windows harness issues in `tablet-parity.test.cjs`: `--window-size=800,1280` / `1280,800` on Windows includes the 16px frame, yielding `innerWidth` `784` / `1264` instead of `800` / `1280`. (Earlier baseline `rmSync` `EPERM` cleanups in `print`/`sync`/`typing` passed cleanly in the final run.) |

### Intentionally Updated Test Assertions
- **Dark-mode PO & GST status badges (Group 3):** `src/batch2.rs:331` (`po-completed`), `src/screen_tests.rs:580` (`out gst-cancelled`), `src/screen_tests.rs:919` (`po-pending`), `src/screen_tests.rs:959` (`po-partial`), `src/screen_tests.rs:991` (`po-completed`).
- **Reports per-figure privacy mode (Group 5):** `src/screen_tests.rs` (7 assertions: `num priv`, `num pos priv`, `num neg priv`, `neg priv`) and `src/views/dec035_report_tests.rs:161,182` (`num priv`, `num pos priv`).

## 2. Manager Secrecy DOM Audit (Final)

Checked full `innerHTML` (stripping `style="..."` attributes so CSS `margin:` never triggers false matches) and visible text on all 19 sidebar screens and all 7 Manager-accessible modals (`po_receive`, `po_view`, `stock_adjust`, `customer_edit`, `receipt_open`, `sale_edit_open`, `crate_new`).

- **Result: PASS (0 leaks).** The sole regex hit for `\bbuy\b` is the Suppliers screen header subtitle `"Where you buy stock from"` on the denied card. No costs, buy rates, margins, or profits appear in visible or hidden HTML for a Manager.

## 3. Final Viewport Overflow, Console, Keyboard & Tablet Touch Audit

Measured via WebView2 CDP on the final build (`C:\ALM-private\shots\final\new\report.json`) across `1920x1080`, `1366x768`, `1280x800`, `800x1280`, and `390x844`:

| Metric | Baseline | Final |
| --- | --- | --- |
| WebView2 CSP / console errors | Multiple CSP inline-style violations | **0** (`CONSOLE: []`) |
| Document horizontal overflows (all 5 viewports × 19 screens) | `390x844`: `2069 / 390` on all 19 screens | **0** (`390/390`, `800/800`, `1280/1280`, `1366/1366`, `1920/1920`) |
| Modal / dialog overflows (`800x1280` & `390x844`) | `price-compare` `918px`, `sale-edit` `497px`, `receive-payment` shifted right | **0** (all 11 responsive dialogs fit cleanly) |
| Clipped buttons | Several wrapped/tight | **0** |
| Tablet `800x1280` touch targets `< 48px` | 0 | **0** |
| Keyboard checks (`Esc`, discard guard, `Esc` keeps editing, `Alt+N`) | All true | **All true** |
| Error toast checks (bad receipt, empty product, blank loose count) | Clear messages | **Clear messages** (`Pick a customer`, `Enter item name`, `Enter loose pieces (0 if none).`) |
| All 4 print pages (`estimate`, `gst`, `poprint`, `rateprint`) | Unstyled Times New Roman | **Styled Arial print layouts on pure white paper** (incl. `rateprint` opened via `glue.js` `paper()`) |

## 4. Full Review Table

| Screen | What is wrong or missing | How the old app does it | UI or NOT UI | Severity | Status |
| --- | --- | --- | --- | --- | --- |
| **ALL screens & ALL printed pages** | **Tauri v2 CSP nonce blocks ALL inline `style="..."` attributes and inline `<style>` tags** because `ui/index.html` contained inline `<style id="paper">` and `<style id="paper-plain">`. | No Tauri CSP nonce; inline styles render on screen and print windows. | UI (`ui/index.html`, `ui/glue.js`, `ui/app.css`) | **Critical** | **Fixed** (`0c9910e`; `CONSOLE: []`, all styles active) |
| **ALL screens (390×844 phone)** | `document.documentElement.scrollWidth` was **`2069px`** on every screen because `#nav` had `flex: none` inside `#side`. | Keeps `#nav` constrained inside `390px`. | UI (`ui/app.css`) | **Critical** | **Fixed** (`0c9910e`; `390/390` on all 19 screens + Sign-in, plus horizontal bottom active-tab rail in `8cccb42`) |
| **Print: Estimate (`estimate`), GST Tax Invoice (`gst`), Purchase Order (`poprint`), Rate List (`rateprint`)** | All four print/PDF pages rendered as unstyled Times New Roman due to the CSP nonce. | Crisp Arial print windows with bordered tables, coloured header rule, right-aligned numbers, and clean totals boxes. | UI (fixed by `index.html` / `glue.js` `paperSheet()` + verified via real `glue.js` `paper()`) | **Critical** | **Fixed** (`0c9910e`; all 4 verified in screen & print media) |
| **Supplier Price Comparison (`compare`)** | Modal overflowed horizontally at `800×1280` (`918px`) and `390×844` (`918px`), clipping edges off-screen. | Scrolls table inside modal body without overflowing viewport. | UI (`ui/app.css`) | **High** | **Fixed** (`0c9910e`; `758px` at `800×1280`, `372px` at `390×844`) |
| **New Bill (`bill`) — phone 390×844 & tablet 800×1280** | On `390×844`, `.bill-line` clipped `Qty`/`Amount`. On `800×1280`, 3-column header truncated `"Ravi Gener"`. On desktop, `Add Crate` row button wrapped to 2 lines and `Set customer and date` sat awkwardly. | Clean horizontal line items on desktop. | UI (`ui/app.css`) | **High** | **Fixed** (`8cccb42`; full-width Customer on tablet, 3-col card rows on `<=640px`, single-line `Add Crate`, aligned `Set customer and date`) |
| **Edit Bill (`sale_edit`) — phone 390×844** | Modal overflowed to `497px` wide on `390×844`. | Must stay inside viewport. | UI (`ui/app.css`) | **High** | **Fixed** (`8cccb42`; `361px` inside `390×844`) |
| **Receive Goods (`po_receive`)** | Inline 6-column grid was blocked by CSP, stacking vertically with no mobile layout. | Crisp horizontal grid with right-aligned columns. | UI (`ui/app.css`, `src/views/purchases.rs`) | **High** | **Fixed** (`fedcef7` + mobile `Ord`/`Recvd`/`Left` labels in `536ffb5`) |
| **Purchase Orders (`purchases`) — New/Edit PO (`po_form`) & status badges** | (1) `po_form` inline 4-column grid was blocked by CSP and lacked mobile layout. (2) Status badges used hardcoded light-mode hex (`#fef3c7`, `#dbeafe`, `#dcfce7`, `#fde8e8`). | Clean horizontal grid and coloured status pills. | UI (`ui/app.css`, `src/views/purchases.rs`, `src/views/po_form.rs`, `src/screen_tests.rs`, `src/batch2.rs`) | **High** | **Fixed** (`fedcef7`; theme-aware `.tag.po-*` classes, responsive `.po-form-grid`, `tbl-dates`) |
| **GST Sales (`gstsales`)** | `CANCELLED` badge used hardcoded light-mode hex (`#fde8e8`/`#b91c1c`); `opacity:.5` and `max-width:1050px` blocked by CSP; `gst_form` needed phone layout. | Dimmed cancelled row with red `CANCELLED` badge; centred `1050px` container. | UI (`ui/app.css`, `src/views/gst_sales.rs`, `src/screen_tests.rs`) | **High** | **Fixed** (`fedcef7`; `.tag.out.gst-cancelled`, `<=640px` `.gst-line` cards, `tbl-dates`) |
| **Godown (`godown`)** | Add/update form inline 4-column grid blocked by CSP; lacked tablet/phone breakpoints. | Single compact horizontal form row on desktop. | UI (`ui/app.css`, `src/views/godown.rs`) | **High** | **Fixed** (`536ffb5`; 4-col desktop, 2-col `<=900px`, 1-col `<=640px`) |
| **Order Planner (`order`)** | Inline styles blocked by CSP caused huge Qty inputs and stacked Cart header. | Compact inline Qty input beside `➕` and single-row Cart summary bar. | UI (restored by CSP fix `0c9910e`; visually verified at `1366` and `390×844`) | **High** | **Fixed** (`0c9910e`) |
| **Rate List (`ratelist`)** | Inline styles blocked by CSP broke picker height, sticky brand bars, green ticked rows, and right-aligned columns. | Scrollable picker with sticky brand bars, green ticked rows, right-aligned columns. | UI (`0c9910e` CSP fix + `536ffb5` mobile picker wrapping) | **High** | **Fixed** (`0c9910e`, `536ffb5`) |
| **Crate Builder (`crate_builder`)** | Inline 4-column row grid blocked by CSP; lacked mobile layout. | Horizontal row grid. | UI (`ui/app.css`, `src/views/crate_builder.rs`) | **High** | **Fixed** (`536ffb5`; responsive `.crate-row-grid`) |
| **Sidebar (`nav`)** | 10+ sidebar items showed hollow circles `○` instead of distinct SVG icons; Owner-only `#top-actions` rendered on Manager denied screens. | Distinct monochrome SVG stroke icons for every nav item. (No roles in old app.) | UI (`src/views/icons.rs`, `src/views/nav.rs`) | **Medium** | **Fixed** (`0c9910e`; all sidebar icons added, Owner-only `#top-actions` gated with `&& owner`) |
| **Sales (`sales`)** | Action buttons, dates, and details wrapped onto 2 lines; `Owner review` button sat flush against filter card. | Single-line actions and dates. | UI (`ui/app.css`, `src/views/sales.rs`) | **Medium** | **Fixed** (`0c9910e`, `8cccb42`; nowrap actions/dates/bill/details, inline filter labels, spaced `Owner review` row) |
| **Customers (`customers`) & Ledger** | (1–3) Action buttons and `₹12,000 adv` wrapped onto 2 lines; ledger header alignment broken by CSP. (4) **Advance opening balance shows `Debit: ₹-12,000`** instead of Credit. | Single-line balance and ledger layout. | (1–3) UI (`0c9910e`, `536ffb5`); (4) **NOT UI** (core ledger entry polarity in `alm-core`) | **Medium** | **(1–3) Fixed / (4) Not UI — do not fix** |
| **Products (`products`)** | Sub-lines rendered at full size, `⚖`/`✎` stacked vertically, `5 + 4pc low` wrapped, narrow search input, `Opening Stock Cost` orphaned in 3-col row. | Small muted brand & avg-cost sub-lines, side-by-side actions, full-width search. | UI (`0c9910e`, `536ffb5`) | **Medium** | **Fixed** (`0c9910e`, `536ffb5`) |
| **Stock (`stock`) & Stock Adjust / Lots** | `Lots`/`Adjust` stacked vertically, narrow search input, `Cancel`/`Save` left-aligned in `stock_adjust`. | Side-by-side actions, full-width search, right-aligned footer. | UI (`0c9910e`, `536ffb5`) | **Medium** | **Fixed** (`0c9910e`, `536ffb5`; `tbl-dates` on lots/log too) |
| **Reports (`reports`)** | (1) Privacy mode blurred entire cards/tables instead of money values only. (2) `Monthly Sales vs Profit (6 months)` bar chart absent (`docs/RESULTS.md` row 192). (3) `.split` 2-col grid didn't stack on tablet. (4) `Movement Register` `Date` label sat above input, misaligned from `Prev`/`Next`/`Today`. | Blurs amounts cleanly without hiding table structure; includes 6-month Sales vs Profit chart. | (1, 3, 4) UI (`src/views/reports.rs`, `ui/app.css`, `src/screen_tests.rs`, `src/views/dec035_report_tests.rs`); (2) **NOT UI / Owner decision** (`RESULTS.md` row 192) | **Medium** | **(1, 3, 4) Fixed / (2) Not UI — owner decision** |
| **Movement Register (`reports` -> Register)** | Dispatched half-packet displays as **`-250 + 6pc`** instead of `-(250 + 6pc)`. | Matches old HTML's `stockLabel`. | **NOT UI** (intentional parity formatter tested in `quantity_display.rs`, DEC-035/041) | Low | **Not UI — do not fix** |
| **Cash Book (`expenses`)** | (1) Manager saw `＋ Add Day Entry` in top bar even when today was closed. (2) `#cash-system` used hardcoded `#c5d6fb`. (3) Entry modal footer spacing/alignment. | `--line-hi` border; no roles in old app. | UI (`src/views/nav.rs`, `src/views/cashbook.rs`) | **Medium** | **Fixed** (`0c9910e`, `fedcef7`; `var(--line-hi)`, right-aligned footer, Manager top action hidden, `tbl-dates`) |
| **Reorder (`reorder`)** | Manager subtitle said `"Items running low + cheapest supplier"` despite DEC-034 hiding supplier info. | No roles in old app. | UI (`src/views/nav.rs`) | **Low** | **Fixed** (`0c9910e`; `"Items running low"` for Manager) |
| **Owner review (`review`)** | Review items table lacked `.tbl-wrap`. | Full-width bordered table. | UI (`src/views/drafts.rs`) | **Low** | **Fixed** (`8cccb42`) |
| **Counter (`counter`)** | Recent bills `Cash`/`Credit` tag sat next to customer name instead of right edge. | Tags pinned to right edge. | UI (`0c9910e` CSP fix + `.rbill .rnm` ellipsis) | **Medium** | **Fixed** (`0c9910e`) |
| **Settings (`settings`)** | (1) Duplicate `"This device only —"` text in Appearance help. (2) Cards flush with zero gap (CSP). (3) Top-bar `#privbtn` privacy toggle absent (privacy toggle lives in Settings). | Single help sentence; spaced cards; top-bar privacy button. | (1, 2) UI (`0c9910e`, Group 5 `src/views/settings.rs`); (3) **NOT UI / `src/render.rs`** (top-bar button lives outside allowed views if wired per-session; Privacy toggle works inside Settings) | **Low** | **(1, 2) Fixed / (3) Not changed (low priority)** |
| **Sign-in (`login_screen`)** | (1) Card stretched full-width (CSP). (2) `390×844` had `2069px` overflow. (3) Header still shows `"Settings"` and sidebar shows all 19 nav tabs while signed out. | Not in old app. | (1, 2) UI (`0c9910e`, `ui/app.css`); (3) Out of allowed scope (`src/render.rs` / `src/dev_authority.rs`) | **Medium** | **Partially fixed** (card `420px`, `form[data-action="rest_login"]` spacing, and `390×844` zero overflow verified on CDP `9223`; header/sidebar live in `src/render.rs` — untouched) |
| **Connection needed (`locked_screen`)** | Could not be reached live without a real authenticated REST session whose server subsequently fails >7 days or clock moves back >10 min. Inline `max-width:440px;margin:24px auto` now renders properly after CSP fix. | Not in old app. | UI (CSP fix applies automatically; runtime state unreachable) | **Low** | **CSP fixed (runtime unreachable — could not test live)** |
| **Dashboard (`dashboard`)** | Card spacing and `.split` 2-col grids blocked by CSP; bottom-half `.split` stayed 2-col on `800×1280` tablet portrait. | Spaced cards; 1-col stack on narrow screens. | UI (`0c9910e`, Group 5 `src/views/dashboard.rs`) | **Medium** | **Fixed** (1-col tablet stacking verified in `dashboard-800x1280-light.png`) |
| **All modals** | Footers, spacing, and viewport containment across `1366`, `800×1280`, and `390×844`. | Consistent `.foot` bar and responsive padding. | UI (`ui/app.css`, `src/views/cashbook.rs`, `src/views/stock.rs`) | **Medium** | **Fixed** (`0c9910e`–`536ffb5`; 0 modal overflows, 0 `<48px` tablet targets) |
| **Legacy sidebar counts (nav badges)** | Old app shows red pill count badges on `Stock`, `Reorder`, and `Order Planner`. | Red numeric pill badges. | **NOT UI** (requires feeding counts into every render in `src/render.rs`) | Low | **Not UI — do not fix** |
| **Hardcoded emoji icons in buttons / headers** | Buttons, modal titles, and section headings still mix colour OS emojis alongside monochrome SVG icons. | Uses monochrome SVG stroke icons (`bi`). | UI (cosmetic consistency; deferred to avoid risking markup/test churn in `dialog-parity`/`typing-parity`/`screen_tests`) | **Low** | **Deferred (cosmetic only)** |

## 5. Deliberate Departures Kept (per `docs/DECISIONS.md`)

Preserved intact without modification:
- No `Cloud Sync`, `Google Sheets`, or `Clear All` controls (DEC-038).
- Managers never see buying costs, buy rates, FIFO lots, stock value, margins, profit, Reports, GST Sales, Products, Suppliers, Order Planner, or Cash Book history (DEC-034).
- Bills accept only items from Products (DEC-044).
- GST invoice numbers are allocated by the server and read-only (DEC-044).
- Physical stock count uses `Full packets` + `Loose pieces` (DEC-036).
- One-press `Save Bill` posts when online and drafts offline (DEC-044).
- Local automatic folder backup in Settings (DEC-046) and signed app updates (DEC-045).
- Deleting a product that is on a posted bill stays refused (DEC-038).

## 6. After the review (2027-01-01)

Checked again on the development Mac under the app's own content security policy, then changed before the merge:

- **Reports, privacy mode:** whole cards are blurred again, names and counts too, as in the HTML (L8727: "the whole screen is money"). The per-figure blur of group 5 and its test changes were taken back.
- **Phone width:** every box of a bill, GST invoice, order and receipt line names itself ("Rate ₹", "Qty"), since the column headings are hidden there.
- **Tablet width:** customer, supplier and product names keep a few words on a line, and the table scrolls sideways.
- **Phone menu:** it moves to the open screen.
- **A test** now fails if `index.html` gets a style element again.

Two notes on the table above: the rate list prints in the browser's own font, as the HTML's print window does; and an advance opening balance as a negative Debit is what the HTML shows too (L7369-7375).
