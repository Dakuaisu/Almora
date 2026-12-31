# Open items

## Consolidated owner checklist

Use this checklist for one combined owner request when needed. The numbered entries below retain the evidence, scope, and status of each item. Do not ask again for the deployed HTML identity or for routine local implementation approval. Owner replay of the demo is optional and is not on this checklist.

For the current source-only reconciliation, offline prep and later check sequence, see the [local pre-test handoff](../phase2-local/rehearsal/PRETEST.md). The statuses below remain the authority for owner gates.

- [ ] **Discovery prerequisites — OPEN-001, OPEN-008:** Supply the remaining deployment details and dependencies, and provide the contained browser environment. Provisioning it is not a passing isolation probe or a completed walkthrough.
- [ ] **Protected evidence and access — OPEN-002, OPEN-006:** Separately authorize each required environment and real-record use. Specify the permitted read-only metadata or protected copies for discovery and, separately, the isolated hosted test project and accounts for integration tests. Neither permits production writes. Do not put credentials or raw records in the repository.
- [ ] **Business and permission decisions — OPEN-003, OPEN-009 (OPEN-004 decided in DEC-034):** Decide source conflicts and precedence with accounting; approve the production role/data matrix and stale-term authority. Require a written decision before any material departure from the HTML. In particular, do not change `BillDate` or either paste-mismatch threshold to clear an unverified case.
- [ ] **Device prerequisites and parity sign-off — OPEN-005:** Confirm targets, provide access to actual devices and approved share recipients, and resolve disputed parity results against the original. Keep installed workflows, image handoff, print and PDF subject to their existing checks.
- [ ] **Migration, accounting, and cutover — OPEN-002, OPEN-003, OPEN-007:** Authorize migration rehearsal with protected copies separately. Obtain owner and accounting sign-off on reconciliation and invoice continuity, agree the write pause and rollback authority, and obtain a distinct production cutover authorization before switching. Approval to rehearse is not approval to switch.
- [ ] **Repeated-product crate valuation — [OPEN-010](#open-010-repeated-product-crate-valuation-l10-01):** After verified OPEN-008 containment and frozen-runtime evidence, decide the L10-01 release costing and report-rounding rule with the accounting reviewer. Neither candidate is approved.
- [ ] **Unattributed working-tree files — [OPEN-011](#open-011-unattributed-working-tree-files):** Decide for each listed file whether to commit, ignore or delete it. None is used as evidence.
- [ ] **App screen departures — [OPEN-013](#open-013-app-screen-departures-from-the-html):** Approve, reject or schedule a fix for each listed departure in the ported screens.
- [x] **Fractional packets — [OPEN-014](#open-014-fractional-packets-in-crates):** Decided in DEC-035 (round to the paisa per bill).

## OPEN-001 Deployed baseline and dependencies
- Status: OWNER-BLOCKED
The owner confirmed the repository HTML is the deployed copy; its local SHA-256 matches the pinned digest ([DISC-DEPLOY](RESULTS.md#phase-1-discovery)). Preserve it unchanged. Deployment origin, browser/OS, assets and integration configuration evidence without secrets remain outstanding; the confirmation does not establish complete dependency capture (DEC-012).
## OPEN-002 Live metadata and record access
- Status: OWNER-BLOCKED
The owner must provide protected Supabase metadata or explicitly authorize least-privilege read-only discovery access, plus approved Sheets and recurring JSON samples and a way to obtain protected snapshots. Do not contact live endpoints, infer deployed schema from client code, or assign source precedence (DEC-013).
## OPEN-003 Source precedence and invoice rules
- Status: OPEN
Continue the [static record crosswalk](PHASE1_DISCOVERY.md#per-record-source-crosswalk). Actual overlap, invoice series and periods, historical GST treatment, payment reconciliation, stock and godown boundaries, and source precedence are blocked pending protected evidence under OPEN-001/002. Keep OPEN-003 open; bring discrepancies and proposed precedence to the owner and accounting reviewer before migration.
## OPEN-004 Permission and draft conflict decisions
- Status: DECIDED and implemented for the local/synthetic authority (DEC-034, 2026-11-27; [results](RESULTS.md#dec-034-owner-and-manager-permission-matrix-synthetic-development-data)). Production gates and unresolved items below are separate.

The owner approved the Owner/Manager matrix in [DEC-034](DECISIONS.md#dec-034-owner-and-manager-permission-matrix-open-004); use it for the current permissions and session rules. The dated notes below record the earlier questions and behavior. Backup retention on a device is decided in [DEC-037](DECISIONS.md#dec-037-owner-backups-leave-the-device-with-the-session-f-008) and the physical-count units in [DEC-036](DECISIONS.md#dec-036-physical-stock-count-full-packets-and-loose-pieces-f-002). Provisioning and other choices not decided by DEC-034 remain open. Authority-side re-parsing of raw legacy files, called for by DEC-034, is implemented for the local/synthetic authority: a new import must be `legacy-map-2`, and the SQL authority derives the canonical plan from the raw source (`20261209070000`–`20261209090000`); see the [first local gate](RESULTS.md#first-local-gate).

The earlier role proposals below are historical and do not supersede DEC-034. Provisioned device rules and anything not decided by DEC-034 remain open; unapproved operations remain denied.

Screen-access questions from the app ports (recorded at `66dfcfe`; then undecided). At that point the core denied the Manager on each:

- Counter: the HTML shows it to everyone, with no amounts.
- Customers balances and ledger.
- Cash Book.
- Dashboard.
- Reorder: the HTML shows it to everyone, costs included.
- Stock quantities without values.
- The manual Godown list.
- Sales and Receive Payment: unchanged, still Owner-only.

Added at `bc657e5` (batch 2 and Reports ports):

- GST Sales.
- Products: the HTML shows buy rates and margins to everyone.
- Supplier names without their rates.
- Order Planner.
- Purchase Orders and receiving goods.
- Crates.
- Rate List, which shows sell rates only.
- Reports.

Added at `e23a8aa` (Settings, backup, bill image ports):

- Settings, including this device's appearance.
- Backup & Restore.
- Sharing the bill image.
- The estimate and purchase-order print views.

Added at `9411965` (device data layer):

- What a Manager's device projection may hold (currently only the product list).
- Who may check or retry a confirmation whose outcome is unknown.
- Whether that check or retry may happen after an account switch.

Added at `f777be0`:

- Manager drafts start with a 0 loading charge because Settings (and its loading default) is Owner-only in core. Should the Manager receive the loading default?

Added at `d69804a` (unknown outcomes, revocation, REST); implemented conservatively, not decided:

- On downgrade or revocation, must Manager drafts, the account's device GST tables, shop settings and full backups also be purged? (Kept now.)
- May a downgraded Owner's queued or unknown confirmations be dropped (purged now) or handed to another Owner device?
- Who may resolve an unknown confirmation after the device switches authority?
- May a Manager look up the status of its own requests? (Owner only now.)
- May a Manager see the authority's per-screen rows beyond the product catalog?

Added at `2a6ff3e` (Owner book rows, crate sales, activity log); implemented conservatively, not decided:

- Who may read the activity log (Owner only now), and should entries name the account by its login identity?
- May a Manager sell crates? (Denied.)
- May a Manager see customer mobile and address? (Manager rows hold none.)
- May a Manager change the default reorder level? (Denied.)

Added at `dce16b0` (request identity, crate bills, legacy import rehearsal); implemented conservatively, not decided:

- May a Manager add a crate row on New Bill? (Denied, as crate sales.)
- Who may run a legacy import and see its manifest and quarantine? (Owner only; the rows include buy rates and costs.)
- Should the server parse the raw legacy file itself instead of trusting the device's mapped plan? (SQL checks only the plan's shape.)
- Who resolves quarantined legacy records, and on what evidence? (Ties to OPEN-003.)
- Should a device ID be bound to a provisioned device rather than drawn by the install?

Added at `e478478` (draft identity, stored logins, incremental pull); implemented conservatively, not decided:

- May a refresh token stay on a shared device at all? (Kept until sign-out, revocation or downgrade.)
- Should a downgrade end the session instead of continuing as Manager in memory? (It continues; the stored token is deleted.)
- How long does the server keep change history for incremental sync? (10,000 revisions; older checkpoints get a full pull.)
- Should drafts saved before this build keep a bare number? (They become this device's drafts.)
- Is a 64-bit content hash per row acceptable? (A collision would leave a stale row on a device until its next full pull.)

Added at `d896e69` (CI and smokes); not decided:

- May the CI job's short-lived service-role token stand for how Owner accounts are provisioned, or must accounts come from a reviewed admin flow?
- Should a Manager ever see the Owner-priced total on New Bill once crate rows are involved?
- (Added at `d12669e`) May a Manager's New Bill show crate rates? How should a Manager's refusals be worded?
- (Added at `4ad3aaa`) May a Manager hold customer names, and see due amounts or mobiles in the picker? (Names only now.) Is an unremembered (memory-only) session acceptable on a shared device? Who may see this device's sync entries in the activity log? What should Clear All erase?
## OPEN-005 Targets and output handoff
- Status: OWNER-BLOCKED
The owner must confirm Windows and macOS laptop and Android tablet models and OS versions, and approve WhatsApp test accounts or recipients. Local image, print, PDF and simulated share are development only; they do not establish actual handoff or platform acceptance (DEC-014).
## OPEN-006 Hosted test project and access authorization
- Status: PROVIDED (2026-11-28)
The owner created a separate hosted Supabase **test** project and put its URL and keys in the untracked, git-excluded `.env` at the repository root. Authorization covers that test project only, with synthetic data; it is not production and does not authorize real records. Never commit `.env` or print its values.
The owner must authorize the isolated hosted project and test access before any hosted integration work. D1 supplies the implementation approval for reversible local work with synthetic data; OPEN-006 does not block it. Do not use production as a substitute.
## OPEN-007 Cutover and rollback authority
- Status: OWNER-BLOCKED
The owner must confirm the production write pause, identify the accounting signer and rollback authority, and separately authorize production cutover after rehearsal and parity sign-off. The rollback proposal remains unapproved under DEC-016. Confirm how post-switch sales will be retained and reconciled before any rollback.

## OPEN-008 Contained browser for Phase 1 walkthrough
- Status: OWNER-BLOCKED
The owner or a designated administrator must provide a disposable Linux VM with a supported Playwright/Chromium pair and permission to configure guest-only networking. Preinstall tooling before transferring the candidate. During the run, use a private lab network with no production routes, internet uplink, host-network sharing, or proxy. Run the walkthrough browser and its network subprocesses inside a dedicated Linux network namespace under an OS-level IPv4/IPv6 default-deny egress policy that permits only the required loopback fixture traffic. Use a temporary profile with no accounts, secrets, or production records. No changes to the Mac's firewall or production systems are needed.

On the private lab network, place an inert non-loopback marker listener outside the walkthrough namespace. Use a separate disposable browser with the same build that can reach the marker as the positive control. Then run the existing [inert browser gate](PHASE1_DISCOVERY.md#inert-browser-gate-not-run) in the actual contained browser: record the expected loopback response and matching listener receipt, plus an OS-level deny record for the direct non-loopback attempt and no matching receipt at the external listener. Preserve evidence of the effective policy and browser process placement. Do not substitute request interception, a timeout, or an unreachable control target for enforcement evidence.

Keep the candidate unserved until the full gate passes. If the VM is unavailable or containment cannot be demonstrated, keep OPEN-008 blocked and the candidate runtime cases NOT RUN. Preserve the original DISC-ISO failure and log any new attempt separately in `docs/RESULTS.md`. After a pass, keep the same verified containment in place and run synthetic L01 first as development evidence. That run does not resolve deployed-baseline verification under OPEN-001.

## OPEN-009 PO paste calendar date discrepancy (L07-04)
- Status: OWNER-BLOCKED
The [frozen parser](../ALM_Business_Manager.html#L6405) can produce a calendar-invalid date string. The Rust fixture instead retains the prior valid draft date when the paste has no valid date ([L07-04 development result](RESULTS.md#purchase-order-paste-formats-and-mismatch-boundaries)). Legacy runtime behavior is NOT RUN and remains unverified. Any permanent departure requires written owner approval. Recorded as [DEC-033](DECISIONS.md#dec-033-defer-po-paste-invalid-calendar-date-behavior-open-009). Keep `BillDate` validation and both mismatch thresholds unchanged.

## OPEN-010 Repeated-product crate valuation (L10-01)
- Status: OWNER-BLOCKED

The [development result recorded in `d6ac8d9`](RESULTS.md#pc-003-batch-2-addendum-crate-fifo-and-dead-stock-valuation) records a parity MISS. For component demands `[3,2]` and `[3,1]`, respectively, the source-derived saved report costs are 626 and 500 paise (displayed ₹6 and ₹5); Rust reports the depleted-lot costs of 925 and 650 paise. Neither the source-derived saved cost nor the cost of depleted lots is approved for release. The action-created Rust Dead Stock checks, private seeded history, and source-derived name-only helper are separate evidence; none settles crate costing.

Under [DEC-027](DECISIONS.md#dec-027-defer-repeated-product-crate-valuation-l10-01), first pass the [OPEN-008 frozen-browser prerequisite](#open-008-contained-browser-for-phase-1-walkthrough), run L01 first, then capture the frozen L10-01 allocation, saved cost and report display. The owner must resolve the costing and rounding rule in writing with the accounting reviewer after reviewing that evidence. Independent GST and backup write-failure work can continue.

## OPEN-011 Unattributed working-tree files
- Status: OWNER-BLOCKED

These paths are untracked or unattributed in the working tree. No builder session claims them. They were not opened or read (where listed as protected), are not used as evidence, and are not committed, ignored, moved or deleted. The owner decides whether to commit, ignore or delete each one. Anything that holds deployed schema, real records or configuration needs OPEN-002 authorization before use, and raw records must stay out of Git.

| Path | Type |
| --- | --- |
| `ALM_Business_Manager.html` | Untracked deployed baseline (SHA-256 re-verified as the pinned digest, DISC-DEPLOY-RECHECK); versioning it is the owner's call |
| `alm-shop-schema.sql` | Untracked SQL file, protected, not read |
| `Supabase Snippet Untitled query.csv` | Untracked CSV export, protected, not read |
| `supabase/config.toml`, `supabase/.gitignore` | Untracked Supabase CLI configuration. The owner claimed it on 2026-11-23 and approved its use for the local stack; it was read (default local settings, no secrets) and left uncommitted. The new `supabase/migrations/` and `supabase/tests/` are committed separately |
| `docs/OWNER_REVIEW.md` | Untracked document, not read |
| `package.json`, `package-lock.json`, `node_modules/` | Untracked Node tooling files and installed packages |
| `.kiro/agents/default-eed8665b.json` | Untracked agent-tool configuration |
| `.gitignore` | Untracked root ignore file |
| `.DS_Store`, `phase2-local/.DS_Store` | Untracked macOS metadata |
| `phase2-local/crates/alm-store/tests/milestone_d_replay/outputs/.verify.DawLfe/` | Untracked replay run artifacts (SVG, PNG, HTML, text); moved here from `phase2-local/tests/` with their directory in the D2 split (`2ca90b0`), committed by mistake in `7fbba84` and untracked again; the files stay in that commit's history |
| `phase2-local/crates/alm-store/tests/milestone_d_replay/recovery/harness.rs` | Untracked Rust test source, not compiled by any target; same move, mistaken commit and untracking as the row above |

## OPEN-012 HSN code assignment is weak in the legacy HTML
- Status: DEFERRED BY OWNER

Owner note: the HTML's HSN handling is known to be flimsy. The owner chose not to fix it in the HTML and will schedule a proper fix in the Rust core later. Until then, Rust mirrors the HTML's HSN behavior for parity. Do not redesign HSN handling, add HSN validation or change default HSN or rate mappings without a written owner decision. Known weak points in [`gstInfo`](../ALM_Business_Manager.html#L4872):

- HSN and rate come from case-insensitive substring keyword matching on the item name, checked in a fixed order. Short keywords (`sure`, `real`, `hell`, `slice`, `fc `, `ind-`, `milk`, `water`) can match unrelated product names. Anything that matches no keyword falls back to `22029090` at 40%.
- Plain soda (18%) and packaged water (5%) share HSN `22011010`.
- The product-level `hsn`, `gstRate` and `cess` overrides are found by exact item name (`prodByItem`), not product ID, so renaming a product can lose its override.
- On standalone GST bills, the line HSN is free text with no format check (4, 6 or 8 digits), and the invoice falls back to the keyword guess when it is blank.

## OPEN-013 App screen departures from the HTML
- Status: OPEN. The items decided in [DEC-038](DECISIONS.md#dec-038-screen-departures-from-the-html-open-013) and [DEC-039](DECISIONS.md#dec-039-product-details-loose-pieces-and-rates-on-new-bill) are built ([record](RESULTS.md#product-details-loose-pieces-and-typed-rates)), and so are the features the first [audit](RESULTS.md#open-013-audit) missed ([record](RESULTS.md#features-the-first-audit-missed)). The current list is the [second comparison](RESULTS.md#html-comparison-second-pass) of 2026-12-26, which read every screen and dialog on both sides: 254 rows. After [round 1](RESULTS.md#html-comparison-round-1) of 2026-12-27 and the [typing fix](RESULTS.md#typing-that-was-lost-or-saved-wrong) of 2026-12-28, 89 are fixed (34 only in part), 74 is kept as it is on purpose, 2 need nothing and 162 remain.

**Largest gaps still to build (the numbers are rows of that table).** None is a recorded decision; each is to be built to match the HTML.

- **Products:** supplier prices in the form, and Compare Suppliers (149 to 151).
- **Dashboard and Sales:** the Profit Breakdown and the Collected list (16, 19, 89, 90).
- **Reports:** Sales vs Profit, Top Customers, Top Products, Outstanding Customers and Supplier-wise Purchases (192 to 196).
- **Godown:** remove and edit a row (235, 236).
- **Counter:** the shop's name and greeting, Rate List, the four tiles, and flags that open their screen (1 to 4, 7, 8).
- **Lists:** searches that filter as you type, and names in the HTML's order (91, 92, 139, 142, 155, 240).

**Questions for the owner.** 31 rows ask the owner. These need an answer:

1. Saving a bill is one press in the HTML. The app saves a draft and then posts it: a Manager in two presses, the Owner in four through Owner review (36, 37, 43). Should one press do it when the device is online?
2. Does the shop bill, receive, order or count half crates or part packets? The app takes whole numbers only (53, 76, 112, 208, 231, 238).
3. Are returns billed as negative lines, or a wrong payment or cash entry corrected with a negative one? The app refuses both (53, 76, 105, 186).
4. Does the shop bill items that are not in Products? The app refuses them (49).
5. Who chooses a GST invoice's number: the owner, as in the HTML, or the server, as in the app (75)?

The reviewer's plan for the rest is to follow the HTML, except where the app is safer: a number it cannot read is refused, not saved as 0 (164), and a product on a pending purchase order or in a crate cannot be deleted (165). Movement stays the Owner's (245, [DEC-034](DECISIONS.md#dec-034-owner-and-manager-permission-matrix-open-004)).

Built in round 1, and gone from the list above: GST invoices with the buyer's and shop's state and Round Off, a bill's Note and the full estimate, the purchase order form, View, Delete and picture, a customer's rename, GSTIN and delete, notes on payments, and the cost of stock found by a count ([record](RESULTS.md#html-comparison-round-1)). [DEC-042](DECISIONS.md#dec-042-customers-stock-found-by-a-count-and-purchase-orders) holds the reviewer's defaults it follows. None of it has been tried on a tablet ([checks 48 to 58](ANDROID_PENDING.md#html-comparison-round-1)).

Built since the first audit: payment on a bill ([DEC-040](DECISIONS.md#dec-040-payment-on-a-bill-and-walk-ins-paying-online), [record](RESULTS.md#payment-on-a-bill)), cancelling, restoring and editing any bill ([record](RESULTS.md#cancelling-and-editing-any-bill)), and selling more than the recorded stock ([DEC-041](DECISIONS.md#dec-041-selling-more-than-the-recorded-stock), [record](RESULTS.md#selling-more-than-the-recorded-stock)).

Not from the HTML: Android's Back key left the app from any screen and lost an unsaved order cart. It now closes a dialog or goes back a screen ([record](RESULTS.md#features-the-first-audit-missed)), not yet tried on a device ([checks 35 to 38](ANDROID_PENDING.md#features-the-first-audit-missed)).

The dated entries below are history and may describe departures that are now closed.

Recorded at `66dfcfe` from the batch 1 and partial batch 2 screen ports in `phase2-local/crates/alm-app`. The dated entries below preserve that history; see the [current source status](../phase2-local/rehearsal/PRETEST.md#current-work-and-its-next-gate) for implementations that landed later. Any remaining material departure still needs a written owner decision to keep, or a fix to match the HTML. Earlier unported sub-actions are listed per screen in the commits and in [RESULTS.md](RESULTS.md#review-fixes-batch-1-book-screens-batch-1-integrated-check-and-partial-batch-2).

- Modals (customer ledger, Cash Book entry, stock lots) are shown inline on the page.
- Dates show as ISO (2026-11-23), not the HTML's display format.
- The Cash Book difference updates when you press Check, not as you type.
- Customers "Only Due" uses the Counter's rule (balance due after rounding to whole rupees), not the HTML's raw balance > 0.
- Negative opening balances (advances) can't be entered, because the parser takes only non-negative amounts.
- Reorder Copy List shows the text in a box to copy by hand instead of writing to the clipboard.
- Dashboard deltas, charts, percentages and top products/customers are not ported.

Added at `bc657e5`:

- Editing a posted bill adds a line; the core can't change an existing line's quantity.
- On Products, a typed sell rate wins over the HTML's live "buy keeps margin" recalculation.
- Reports shows Misc and Salary as separate columns instead of a summed "Other Expenses".
- Autocompletes are replaced by native pickers or a "Fill from items" button.
- Rate List print/PDF and opening WhatsApp are not ported; the message text is shown instead.
- Purchase Orders "Close remaining" is covered by a Rust test only; it was not pressed in the macOS smoke.

Status at `e23a8aa`: closed (now match the HTML): posted bill edit in place, Reports "Other Expenses" column, Products "buy keeps margin", display dates, modals, live Cash Book difference, autocompletes, Reorder/Rate List/godown clipboard, Rate List print/PDF and WhatsApp. Still open or added:

- The bill image follows the HTML's canvas layout; the full-invoice HTML-to-PNG path isn't ported.
- Pack, MRP savings and customer contact are blank on the bill image; bold/italic are imitated from the one bundled font.
- Restore opens the backup read-only; it doesn't replace today's in-memory billing.
- Settings has only GSTIN, FSSAI, the show-on-bill switches and the reorder default.
- On the Android tablet, New Bill item suggestions open under the keyboard until it is dismissed.
- Carried over: "Only Due" rule, negative opening balances, Dashboard charts and deltas, GST customer autocomplete, "Close remaining" never pressed in a smoke.

Status at `f777be0`: closed since `e23a8aa`: Only Due rule, negative opening balances, full Settings, bill image pack/MRP/contact with real bold font, Dashboard charts and deltas, GST customer autocomplete, Android keyboard suggestions, "Close remaining" pressed on Android, default loading charge on New Bill. Added:

- Deleting a product that appears on a posted bill is refused; the HTML deletes it anyway.
- The server SQL rules are simplified and checked only by the conformance suite, not against the core's fixtures.

Status at `d69804a`: SQL now matches the core in a differential suite (16 differences fixed); crate sales are not yet an authority command and not compared. Still open: Owner screens outside the projected ones read the simulation's internal state, so with the REST switch they are empty and posting through REST from the app isn't possible yet; Customers list without mobile/address; crate picker lists directory products only; stock count form sits in the lots modal; hosted sync, activity log and Clear All are inert.

Status at `2a6ff3e`: closed: Owner screens read server rows (REST works end to end), crate sales through the authority, customer mobile/address, crate picker, stock Adjust dialog, reorder default through the authority, activity log. Still open:

- Crate sales are made from a Sell form on Crates, not as a crate row on New Bill.
- With a crate bill, Sales shows the "unsupported" notice, and crate bills can't be edited, cancelled or imaged.
- Activity times show in UTC (`dd-Mon-yyyy hh:mm`); the HTML uses device-local en-IN time.
- The HTML's restore, clear and sync log entries are not recorded.
- Manager New Bill drafting still reads the simulation's catalog, also with REST.
- Bill image canvas layout and slanted italic; Latest-balance-only archive regeneration; product delete refused on posted bills; Clear All and hosted sync / Google Sheets / folder cards inert.
- Status at `dce16b0`: closed: crate bills listed, viewed, edited, cancelled and restored in Sales; crate row on New Bill; activity times in local en-IN; restore log entry; Manager New Bill from its pulled catalog. Still open, added: a Manager's customer picker still comes from the device directory (Manager rows hold no customers); a legacy file must be placed in the app's `legacy-import` folder (no file picker).
- Added at `d12669e`: a bill with several crates and no item line is refused by core and SQL though the app sends it to Owner review; pieces that don't make whole packets are refused (the HTML allows fractional packets); the header says "Manager · local only" while signed in to REST as the Owner. (Fixed in this round: the crate-row total mismatch, Piece-unit crates, raw error text, URL field capitalisation.)
- Added at `d896e69` (seen in smokes, to be fixed): with a crate row on New Bill the total uses Owner rates while rows show provisional rates (₹583 vs rows summing to ₹577); a crate holding a Piece-unit item saves on Crates but can't be priced on New Bill ("InvalidDraft"); "+ Add Item" on an empty row shows a raw error; on Android the REST URL field capitalises "Http://". (The "Product 1" label is fixed in `ede761b`.)
- Added at `e478478`: Owner review names an item line "Product 1" in REST mode (Sales and the bill show the product name).
- (Found at `fe5db4e`) A crate bill can hold only its crate. The HTML's New Bill mixes crate rows and ordinary lines on one bill (`draft.items` rendered as `crateRow` or `lineRow`, HTML L3640).

## OPEN-014 Fractional packets in crates
- Status: DECIDED and implemented for the local/synthetic authority (DEC-035, 2026-11-28; [results](RESULTS.md#dec-035-loose-piece-billing-and-hosted-test-readiness)).

When recorded at `71cf2ac`, the Rust app refused fractional crates pending the owner's choice. DEC-035 now governs the local implementation. The historical alternatives below and their [source comparison](RESULTS.md#crate-only-bills-session-header-ci-robustness-full-invoice-image-archive-regeneration-and-fractional-packets-held-for-an-owner-decision) are retained for traceability.

- **Money:** the HTML stores loading as packets × rate in floating point, so bills can hold fractions of a paisa. Three unpaid "1 pc" bills (pack 3) at ₹1.49/pkt loading show a balance of ₹151 in the HTML but ₹152 if each bill's loading is rounded to the paisa. Choose: round per bill to the paisa, or keep exact fractions end to end.
- **Stock:** the HTML shows fractional on-hand ("9 + 3pc", "0.33 pkt", raw floats on New Bill). Exact support needs opened-packet state across stock, FIFO, cancel/edit, counts and every packet report.
- **Pack-size changes:** the HTML recomputes old bills when a product's pack size changes (on-hand 9.5 becomes 9.75); the Rust app freezes pack sizes per sale. Choose which applies.

## OPEN-015 Pull time grows with the number of bills
- Status: FIXED for the sizes measured, in `79b6757`, `e4d96ee`, `8fbc208` and `282600e`. Not measured on a tablet. Found on 2026-12-27; on `main` before round 1 as well.

Until `e4d96ee` a pull built every row again and compared it with what the device holds, so its time grew with the bills on file. Measured then on the hosted test project with synthetic one-line bills, everything rolled back, on migrations up to `20270103010000`:

| Pull | 1,000 bills | 3,000 bills | 5,000 bills | 8,000 bills |
| --- | --- | --- | --- | --- |
| Owner, first pull | 1.1 s | 4.2 to 6.4 s | 11.5 s | 25 s |
| Owner, after one more bill | not measured | not measured | 12.7 s | not measured |
| Manager, nothing changed | not measured | 4.4 s, 1.8 MB | not measured | not measured |

- The Owner's pull with nothing changed took 12 ms. A Manager's was a full pull every time.
- Since `79b6757` only a saved action waits for a pull; opening a screen does not ([record](RESULTS.md#changes-arrive-in-the-background)).
- Every open device now asks once a minute. For a Manager each of those is a full pull: 1.8 MB at 3,000 bills, 6 MB at 10,000.
- Measured again on 2026-12-28 at 65 migrations, the Owner after one more bill: 4.8 s at 3,000 bills, 37 to 52 s at 10,000.
- A signed-in user's statement is cancelled there after 8 seconds (`statement_timeout`), so a shop with some thousands of bills could no longer pull. Since `e4d96ee` a pull alone may take 120 seconds.
- Not measured: a paid project's computer, and tables after maintenance.

Done:
1. No press waits for a pull except a saved action: the page is drawn first and asks for changes in the background (`79b6757`).
2. The server builds only the bills that changed (`e4d96ee`): after one more bill 0.5 s at 3,000 bills and 1.2 to 2.1 s at 10,000 ([times](RESULTS.md#the-server-builds-only-the-bills-that-changed)).
3. A Manager's device sends the time of its last answer, so a check with nothing new is no full pull (`8fbc208`).

4. An answer carries only what changed, and the device writes only that (`282600e`): 4 KB after one more bill, was 184 KB at 3,000 bills and 574 KB at 10,000 ([sizes and times](RESULTS.md#an-answer-carries-only-what-changed)).

Left, with no work planned: the server still names every bill on each pull, 1 to 2 s at 10,000 bills. The first pull after a migration that changes a private function builds every bill once, about 40 s at 10,000. A tablet and a paid project's computer were not measured.

## OPEN-016 Typing that is lost or saved wrong
- Status: FIXED in `4fb6ac1` and `7d0bd41` on 2026-12-28 ([record](RESULTS.md#typing-that-was-lost-or-saved-wrong)). Not tried on a tablet yet ([checks 59 to 62](ANDROID_PENDING.md#typing-that-was-lost-or-saved-wrong)). Found on 2026-12-27 by typing into the running app in Chrome; older builds have it.

What went wrong: a rate typed just before a quantity was lost; Tab and a digit made 1 into 31; a refused quantity such as 2.5 was saved as the earlier one without a word; a crate row's quantity typed without Set was dropped; letters typed while an update was on its way were lost; and in portrait the GST form's Item box lay under its Browse button.

## OPEN-017 Opening the app without a connection
- Status: FIXED in `8fbc208` on 2026-12-29 ([record](RESULTS.md#the-app-opens-without-a-connection)). Not tried on a tablet yet ([checks 68 to 72](ANDROID_PENDING.md#without-a-connection)). Found on 2026-12-27; older builds have it.

After it was closed and opened again without a connection, the app showed only the sign-in page, although the bills, customers and drafts were on the device. It opens from its own files now, for up to 72 hours without an answer from the server.

Left for the owner: whether 72 hours is right ([DEC-043](DECISIONS.md#dec-043-how-long-a-device-shows-its-data-without-the-server)).

## OPEN-018 A double tap can save twice
- Status: FIXED in `545ff24` on 2026-12-29 ([record](RESULTS.md#group-1-double-taps-counter-and-dashboard)). Not tried on a tablet yet. Found on 2026-12-29 by reading the code; older builds have it.

In a few forms a second tap sent a second request. Cash Book could store a second day, and Receive Goods could receive what remained.

## OPEN-019 After the server is restored from an older backup
- Status: CLOSED 2027-01-01: `restart_changes_above` and the steps in [SERVER_RESTORE.md](SERVER_RESTORE.md).

Devices hold a newer state than a restored server. A device takes a full copy when the server's number is behind its own. If new work has brought the server past that number before the device asks, it is not noticed, and the device could show rows that no longer exist. The restore must therefore raise the server's revision above every device's and clear the change history.

## OPEN-020 The shop's details are saved on each device
- Status: CLOSED 2026-12-31: the Owner saves them on the server and every device prints them ([result](RESULTS.md#the-shops-details-come-from-the-server-2026-12-31)). Known before; it shows since `a555484` (2026-12-29), when the synthetic shop's name stopped being printed.

Name, address, mobile, GSTIN and FSSAI are typed in Settings and stay on that device. A new device prints and sends bills without them, and a Manager cannot open Settings to fill them in. They must be saved on the server by the Owner and reach every device. Until then, each device needs the Owner to type them in.
