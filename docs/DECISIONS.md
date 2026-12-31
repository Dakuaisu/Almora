# Decisions
## DEC-001 Single deployed baseline
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The owner uses one laptop and one deployed version today; the port is for expansion to more staff.
Options: Verify and freeze the single deployed copy, or assume multiple counter variants.
Decision: Confirm the laptop copy matches the supplied HTML and freeze it with its dependencies.
Why: The deployed version defines parity without inventing variants.

## DEC-002 Existing record sources
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The owner reports that records are in Supabase and Google Sheets, and that JSON is exported regularly.
Options: Pick one source now, or compare all sources by record type.
Decision: Inventory and snapshot all three; establish precedence and resolve conflicts from evidence before migration. Verify whether Sheets is a live integration, a copy, or both.
Why: An export or hosted table cannot be assumed to include the complete history.

## DEC-003 Recover the live schema
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The owner has Supabase credentials but no longer has the SQL schema.
Options: Recover deployed metadata through authorized read-only discovery, or reconstruct the schema from the HTML.
Decision: Recover deployed metadata without changing production; use HTML observations to cross-check it.
Why: Client code does not establish deployed constraints, policies, functions, or triggers.

## DEC-004 Single business
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The owner says this is a single entity with no formal counters.
Options: Introduce a counter or multi-entity model, or serve one business across devices.
Decision: Serve one business across devices. Preserve verified GST, invoice series, stock, and location boundaries rather than deriving them from device count.
Why: More staff does not imply new accounting or inventory boundaries.

## DEC-005 Laptops and tablets
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The owner uses laptops and tablets for billing, not dedicated counter hardware.
Options: Target dedicated terminals, or verify the required apps on representative laptops and Android tablets.
Decision: Target Windows and macOS laptops and Android tablets with full ERP parity. Confirm actual devices, OS versions, and WhatsApp handoff in discovery.
Why: Packaging, touch behavior, and sharing must match the equipment staff will use.

## DEC-006 Rust core and shared authority
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The port must not retain JavaScript business logic or require a shop server.
Options: Wrap the legacy app, add a shop server, or share a Rust core with hosted Supabase authority and local SQLite.
Decision: Use a shared Rust domain core, Supabase for authoritative shared operations, and SQLite per device. Select the presentation stack after discovery demonstrates a route to full parity on all targets.
Why: It preserves the ERP while keeping shared transactional rules out of JavaScript and device caches.

## DEC-007 Account permissions
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: Individual accounts are required; exact manager and cashier permissions were not supplied.
Options: Copy legacy access or enforce an explicit matrix.
Decision: Enforce least privilege in Supabase, default deny for unapproved actions, and no owner-only data delivery to staff devices. The detailed matrix awaits owner approval.
Why: UI hiding cannot protect data already sent to a device.

## DEC-008 Draft and confirmation
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: Offline staff may draft orders but may not transact; the owner has not specified who handles changed terms.
Options: Replay on reconnect or retain drafts for authorized online review.
Decision: Use durable SQLite drafts, show changed terms and require fresh explicit confirmation online, then post atomically and idempotently. Who may resolve which conflicts awaits owner approval.
Why: Reconnect and retries must not cause unauthorized, duplicate, or stale sales.

## DEC-009 Isolated implementation and acceptance
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: The existing hosted project is required in production, but test access was not confirmed.
Options: Test on production or use a separate hosted project.
Decision: Require a separate hosted test project for implementation and rehearsals; production discovery remains read-only.
Why: Testing permission rules, failure handling, and concurrent posting must not affect live billing.

## DEC-010 Separate migration and cutover gates
- Decided by: planner
- Status: APPROVED by the owner 2026-11-19

Context: Only discovery is approved. The owner has not confirmed downtime or rollback arrangements.
Options: Keep both systems writable or use a reconciled switch with one writable path.
Decision: Require separate implementation and production approvals, rehearse migration and rollback, and hold the switch until the write pause and sign-off are arranged.
Why: A controlled handover prevents split invoice history, duplicates, and loss of post-switch sales.

## DEC-011 Plan approved by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge approve)

Recorded by agent-bridge at 2026-11-19T01:56:05+05:30.

- docs/PRD.md: sha256 7b7bdb41a005321019d2c5098f673f5c6b30235ab2dc15a1206065edeec9ccca
- CLAUDE.md: sha256 407bbc6e4b6d788c713f6ea4f7ef693e659a36687e0750d88fcc36411af0acb1
- bridge.toml: sha256 3886f7e9ba67ffba1fa0e6ba8eb2b5f572281c8fe8c04187d4a98274b04c5803

## DEC-012 Deployed baseline and dependencies (OPEN-001)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Options: Treat the supplied HTML as deployed, or keep it as an unchanged candidate pending the laptop copy or an independently computed digest and deployment details.
Decision: Keep deployed-copy confirmation and dependency capture OWNER-BLOCKED. Use the candidate only for static discovery and a verified isolated walkthrough.
Why: The repository digest fingerprints only the supplied bytes. It cannot attest to the laptop file, origin, dependency versions, or runtime configuration.

## DEC-013 Read-only data access (OPEN-002)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Options: Treat client calls as the deployed schema or probe configured services, or continue static mapping and request protected metadata or authorized least-privilege read-only access plus approved Sheets and recurring JSON samples.
Decision: Keep discovery access OWNER-BLOCKED. Continue the source map and checklist without contacting any live endpoint or assigning source precedence.
Why: Client code cannot establish deployed schema, grants, RPC behavior, retention, or overlaps. Synthetic payloads cannot replace authorized source evidence.

## DEC-014 Platform and sharing evidence (OPEN-005)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Options: Substitute local previews, simulated sharing or emulator output for acceptance, or keep actual handoff blocked pending confirmed devices and approved test accounts or recipients.
Decision: Keep platform and actual WhatsApp handoff OWNER-BLOCKED. Prepare the matrix; local image, print, PDF and simulated share checks are development evidence only.
Why: Neither a local image nor an intercepted share call shows that WhatsApp receives the image on a supported target. The blank owner review provides no approval.

## DEC-015 Defer permission and offline conflict approval (OPEN-004)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Options: Treat the draft role, device and conflict rules as approved, or retain them as proposals and deny unapproved actions pending explicit owner approval.
Decision: Defer approval. The proposed role/data matrix, device rules and price, tax, stock and credit conflict authority grant no access or override. Implementation still requires separate explicit owner approval (OPEN-006).
Why: The proposals describe defaults and alternatives, not the owner's delegation of access or authority over stale terms. Assuming approval could expose restricted data or let someone confirm terms they are not authorized to accept.

## DEC-016 Defer rollback authority and cutover approval (OPEN-007)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Options: Treat the rollback proposal as delegated authority to pause, recover or reopen billing, or retain it as a proposal pending named authority, rehearsal and explicit owner decisions.
Decision: Defer approval. Keep rollback authority, write pause, accounting sign-off and post-switch reconciliation unapproved. Implementation and production cutover require separate explicit owner approvals; neither this deferral nor a rehearsal grants either.
Why: A documented procedure does not identify who can order a switch or prove that committed post-switch records can be retained before reopening legacy billing.

## DEC-017 PC-001 Provision a contained browser for the Phase 1 walkthrough
- Decided by: planner (re-plan requested by the supervisor at exchange 123)
- Status: APPLIED (non-material)
- Change: PC-001 (.bridge/plan/changes/PC-001.diff)

Reason: docs/RESULTS.md records that Docker's local daemon was unavailable, the macOS sandbox smoke check did not demonstrate browser network confinement, and the Playwright MCP session showed only about:blank. No qualifying probe or application walkthrough ran. docs/PHASE1_DISCOVERY.md already defines the required inert gate. The missing prerequisite is an environment that can enforce and demonstrate that gate, not a different acceptance criterion.

Context: The current macOS run has no verified containment for the browser that would execute the legacy HTML. Options: retry the unchanged setup, rely on browser-context isolation, or provision a disposable Linux guest with OS-level egress controls and a controlled marker listener. Decision: record OPEN-008 and use the Linux guest route once provisioned; keep the existing inert gate and PRD exit criteria unchanged. Why: this provides a way to verify containment in the actual walkthrough browser without contacting live services or treating source findings as runtime evidence.

## DEC-018 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: supervisor: opencode openai/gpt-6.2-sol -> opencode openai/gpt-6.2-astra.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 7b7bdb41a005321019d2c5098f673f5c6b30235ab2dc15a1206065edeec9ccca
- CLAUDE.md: sha256 407bbc6e4b6d788c713f6ea4f7ef693e659a36687e0750d88fcc36411af0acb1
- bridge.toml: sha256 42a70f0acb70c91f5a20010723e7bd5a6f38f389bb10fa56b90ad1543742f13c

## DEC-019 Local synthetic Phase 2 slice
- Decided by: owner
- Status: APPROVED (local synthetic implementation only)

The owner authorized a small Rust slice for provisional sales drafts and Owner/Manager access. Owner can use all operations in the slice; Manager must not receive total profit. This does not close Phase 1 checks, approve the full production permission matrix, authorize hosted or production access, or authorize Phase 3.

## DEC-020 Contract re-approved by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge approve)

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 7b7bdb41a005321019d2c5098f673f5c6b30235ab2dc15a1206065edeec9ccca
- CLAUDE.md: sha256 407bbc6e4b6d788c713f6ea4f7ef693e659a36687e0750d88fcc36411af0acb1
- bridge.toml: sha256 fb25e99c09fc1485b0ea0ec2927cf21c6ddb0b05c8882ca54800e8d65b862f04

## DEC-021 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: planner: opencode openai/gpt-6.2-sol -> opencode openai/gpt-6.2-astra.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 7b7bdb41a005321019d2c5098f673f5c6b30235ab2dc15a1206065edeec9ccca
- CLAUDE.md: sha256 407bbc6e4b6d788c713f6ea4f7ef693e659a36687e0750d88fcc36411af0acb1
- bridge.toml: sha256 b5008eafdde5cb2c0da40e9b3198c418938f0061043282b8bedcb8a6de802d70

## DEC-022 PC-002 Authorize parallel local development and deliver the next billing workflow as a runnable batch
- Decided by: planner (the owner's decisions in docs/OWNER_DELIVERY_REPLAN.md)
- Status: OWNER DECISION (docs/OWNER_DELIVERY_REPLAN.md)
- Change: PC-002 (.bridge/plan/changes/PC-002.diff)

Reason: docs/RESULTS.md records DEV-DRAFT-DEMO at 3292b20: the synthetic Manager can save a provisional draft, quit, reopen it in a second process, and review it without posting. It does not record owner acceptance. The Phase 1 stop in docs/PRD.md, the corresponding rule in CLAUDE.md, and the wording of OPEN-006 would still stop the builder before extending that workflow. D1–D3 in docs/OWNER_DELIVERY_REPLAN.md grant that local authority now while reserving access, business-rule decisions, and acceptance for the owner.

Context: DEC-019 and the recorded demo result document earlier narrow local approvals. The owner's `docs/OWNER_DELIVERY_REPLAN.md` now expands local delivery authority. Preserve those historical entries and results. Options: continue requesting approval per slice; remove all gates; or preauthorize reversible local work and retain access and acceptance gates. Owner decisions: D1 selects standing local authorization, optional demo feedback, and continued independent work. D2 selects integrated runnable milestones, beginning with the existing draft-to-bill workflow, with case-level evidence and milestone-level review. D3 retains separate access, real-data, material-departure, migration and cutover decisions, plus actual device/parity and accounting sign-offs. Why: the owner can try useful workflows sooner without confusing a synthetic demonstration with a verified release. No owner replay, acceptance, phase completion, or new access is recorded.

## DEC-023 Use the standard Rust JSON serializer for local recovery
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Pin `serde` with `derive` to `1.0.229` and `serde_json` to `1.0.154`, the versions already tested in `phase2-local/Cargo.lock`. Retain the locked offline build. Serde derives decode the versioned archive into typed Rust records; the JSON library handles grammar, escaping, and malformed input without a parallel hand-written parser to maintain. This decision covers the local JSON workflow only; it grants no hosted access and does not approve a legacy migration format or change posting authority.

## DEC-024 Contract re-approved by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge approve)

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 c282440c309b210614d485bfb9ee238ab4e77b9b92dff988083b7c3a7581178b
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 41d6a4d1c5c5142172ca08ad8d17468331523f89a73846b0e87a714f1cbb16e8

## DEC-025 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: planner: opencode openai/gpt-6.2-sol -> opencode openai/gpt-6.2-astra; builder: opencode openai/gpt-6.2-sol -> opencode openai/gpt-6.2-astra.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 c282440c309b210614d485bfb9ee238ab4e77b9b92dff988083b7c3a7581178b
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 e2a53f33d79e120f6676d6db11e8df95d6fb7d24407149bc4070d47850625b4b

## DEC-026 PC-003 Deliver remaining local work in three connected workflow batches
- Decided by: planner (the owner's decisions in docs/OWNER_BATCH_WORKFLOWS.md)
- Status: OWNER DECISION (docs/OWNER_BATCH_WORKFLOWS.md)
- Change: PC-003 (.bridge/plan/changes/PC-003.diff)

Reason: The local delivery table in docs/PRD.md still starts by assigning the draft preview and separates billing from its accounting effects. The repository is past that checkpoint: the draft demo, Owner simulation, purchasing replay, account replay, and structured recovery replay already exist. docs/RESULTS.md also records archive-backed estimate rounding at 250e083: the restored estimate was regenerated from typed records and checked against independent expected values. The next useful deliverable is to make related workflows runnable against the same records, not to rebuild those controls or review another isolated rounding case.

Context: The former A–D milestones produced reusable code and scoped development evidence, including archive-backed rounding. Options: continue case-by-case handoffs, restart the earlier milestones, or batch the remaining work by shared transaction, inventory, and recovered records. D1 — OWNER DECISION: use the three dependency-based batches in the PRD, with focused regressions and coherent commits inside each batch and one consolidated evidence handoff and Supervisor review at its boundary. Preserve completed results and use them as controls. D2 — OWNER DECISION: change cadence only. Keep permissions, local synthetic authorization, case traceability, phase exits, and all owner gates. No changes to models, effort, or Bridge configuration.

## DEC-027 Defer repeated-product crate valuation (L10-01)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Decision: Defer the release valuation and report-rounding rule to [OPEN-010](OPEN.md#open-010-repeated-product-crate-valuation-l10-01). Neither reproducing the source-derived saved cost nor reporting the cost of depleted lots is approved. Preserve the parity MISS and both expectations; do not change the baseline or acceptance criteria to clear the case.

Reason: The [development result recorded in `d6ac8d9`](RESULTS.md#pc-003-batch-2-addendum-crate-fifo-and-dead-stock-valuation) compared `[3,2]` and `[3,1]`: source-derived saved report costs 626/500 paise (display ₹6/₹5), versus Rust depleted-lot/report costs 925/650 paise. That difference involves allocation and rounding; the source calculation is not a frozen-runtime observation. Dead Stock action-created Rust results, private seeded-history checks, and source-derived name-only helper results remain distinct and do not validate either crate cost rule.

Resolution: After [OPEN-008 verified containment](OPEN.md#open-008-contained-browser-for-phase-1-walkthrough), run L01 first and collect frozen L10-01 runtime evidence. The owner, with the accounting reviewer, must then record the release rule for allocation and report rounding in writing, including approval for any material departure. This deferral is not owner acceptance and does not block independent GST or backup write-failure work.

## DEC-028 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: supervisor: effort max -> xhigh; builder: opencode openai/gpt-6.2-astra -> opencode openai/gpt-6.2-sol, effort max -> xhigh.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 721457621301cd3994f4409ea03788b3f82a4de889f0442a070268c65547121a
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 eea693e1c694dbbd0e3e93a7a57afaf365ebae990741c42ff4f7efdb9b3ecf40

## DEC-029 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: builder: opencode openai/gpt-6.2-sol -> opencode claude/sonnet-5.5, effort xhigh -> default.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 721457621301cd3994f4409ea03788b3f82a4de889f0442a070268c65547121a
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 36e94f19969862cfac0a965926ccc20c1c1c195285534713b543cd5d10a2ee0e

## DEC-030 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: builder: opencode claude/sonnet-5.5 -> opencode Anthropic/sonnet-5.5.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 721457621301cd3994f4409ea03788b3f82a4de889f0442a070268c65547121a
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 7a3f87d146a557cab5c3a2fdf5666ae246e11c32ee9bab3dd214fb2695170bdf

## DEC-031 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: builder: opencode Anthropic/sonnet-5.5 -> opencode anthropic/claude-sonnet-5-5.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 721457621301cd3994f4409ea03788b3f82a4de889f0442a070268c65547121a
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 4071fc4b2e2ee011e2977b2bdc94b5694dc841f4c5b90e7919d2c1e8cf7d7121

## DEC-032 Engines changed by the owner
- Decided by: owner
- Status: OWNER DECISION (agent-bridge engines)

Engines: supervisor: opencode openai/gpt-6.2-astra -> opencode anthropic/claude-opus-5-5, effort xhigh -> default; builder: effort default -> xhigh.

Changed since the last approval: bridge.toml.

- docs/PRD.md: sha256 721457621301cd3994f4409ea03788b3f82a4de889f0442a070268c65547121a
- CLAUDE.md: sha256 fd8248df5c3fafaf5cb4221c92f7a78709b7d5b811c6bdcc183a7b3cbdf97083
- bridge.toml: sha256 760fecbf36bfb597e96e9243244bfba0dacd46dda0524e303194501cb1350a2b

## DEC-033 Defer PO paste invalid-calendar-date behavior (OPEN-009)
- Decided by: supervisor
- Status: AUTONOMOUS DECISION - owner to review

Options considered: (a) adopt the frozen parser's calendar-invalid date string; (b) adopt the Rust fixture's retention of the prior valid draft date; (c) defer.

Choice: (c). Neither (a) nor (b) is approved for release. `BillDate` validation and both mismatch thresholds stay unchanged. Legacy runtime behavior stays NOT RUN until [OPEN-008](OPEN.md#open-008-contained-browser-for-phase-1-walkthrough) passes. Any permanent departure requires written owner approval.

Reason: This is the most conservative option and mirrors [DEC-027](#dec-027-defer-repeated-product-crate-valuation-l10-01). See [OPEN-009](OPEN.md#open-009-po-paste-calendar-date-discrepancy-l07-04).

## DEC-034 Owner and Manager permission matrix (OPEN-004)
- Decided by: owner (2026-11-27), technical defaults proposed by the reviewer and accepted with the matrix
- Status: OWNER DECISION

Two roles only: **Owner** and **Manager** (no Cashier). Anything not listed as allowed stays denied. Enforce every rule on the server (SQL role checks and role-filtered pulls), not only in the app.

**Manager may:**
- Make bills and **finish (post) them when online**: payment, final invoice number and stock effects are applied by the server after it re-checks current prices, stock and terms. Drafts made offline still wait until the device is online; reconnecting never posts by itself. This replaces "Manager provisional-only".
- Add crate rows to bills and see crate and item **selling** rates. Manager drafts get the shop's default loading charge.
- **Edit and cancel posted bills.** Every edit and cancel is recorded in the activity log with the account that did it.
- See customer **balances (udhaar)**, mobile and address, add customers and edit their contact details, and **record customer payments** (cash or online). Opening balances stay Owner-only.
- **Cash Book:** enter today's figures and expenses and close today. Earlier days, edits to closed days and month totals stay Owner-only.
- **Stock work without costs:** receive goods against existing purchase orders (quantities only), adjust stock counts, update the manual godown list, create and edit crate templates, view stock quantities and the reorder list (quantities only). View and share the Rate List (selling rates).
- Use the **Counter** screen (today's bills, no profit), share bill images and print bills and estimates.
- Check the status of, and retry, its own confirmations whose outcome is unknown (same account only, never after switching to another account).

**Owner only:**
- Buying costs, buy rates, supplier prices, FIFO lots and stock value, margins and profit, anywhere: screens, pulls, device files, exports, backups, bill or report output, error text.
- Products and price changes, suppliers and supplier prices, the Order Planner, creating purchase orders, closing remainders.
- Dashboard, Reports, GST bills, Settings (shop-wide), Backup & Restore, exports, legacy import and quarantine resolution, the activity log, Clear All, opening balances, Cash Book history.

**Technical defaults (accepted):**
- A role downgrade or revocation ends the session immediately and deletes that account's stored token; projections and queued output are purged as today; local drafts stay locked to that account.
- A refresh token may stay on a shared device until sign-out, downgrade or revocation; a memory-only session (no credential store) is acceptable.
- Real accounts are created by the Owner through a reviewed admin flow (Supabase dashboard or an Owner-only admin command), never with a client-side service-role key; the CI service-role token is test-only.
- Activity log entries name the account by its login identity (email), Owner-only to read.
- Manager refusals read "Only the owner can do this." (or the HTML's own wording where it has one).
- Change history kept for 10,000 revisions; 64-bit row hashes accepted; device IDs drawn per install until devices are provisioned (OPEN-005); drafts from before the shop-wide ID keep working as this device's drafts.
- The server should parse a raw legacy file itself before trusting a mapped plan (to implement); quarantined records are resolved by the Owner with the accounting reviewer (OPEN-003).

Supersedes the "Manager stays provisional-only" rule used in local development and DEC-015's unapproved proposal for the two roles it covers.

## DEC-035 Fractional packets: round money to the paisa per bill (OPEN-014)
- Decided by: owner (2026-11-28: "use rounding"); stock representation and pack-size rule proposed by the reviewer and recorded with it
- Status: OWNER DECISION

- **Money:** a bill's loading charge (packets × loading rate) and its total are rounded to the paisa **on that bill**, half up, and stored as exact paise. Balances add the stored paise. This departs from the HTML's floating-point totals; the documented example (three unpaid "1 pc" bills of a 3-piece pack at ₹1.49/pkt loading) shows ₹152 where the HTML shows ₹151. Accepted.
- **Stock:** crate components may hold loose pieces. Stock, FIFO lots and movements are kept exactly in pieces (whole numbers); packets are derived for display. Screens show stock as the HTML does ("9 + 3pc", and packet figures rounded for display as the HTML's `fmtN`), never a raw float.
- **Pack-size changes:** a sale keeps the pack size it was made with; changing a product's pack size later does not recompute earlier bills or stock (the HTML's retroactive recompute is not carried over).

## DEC-036 Physical stock count: full packets and loose pieces (F-002)
- Decided by: owner (2026-12-01: "stock-count form use those two fields"); the blank-field, stale-review and validation rules were proposed by the reviewer and are recorded with it
- Status: OWNER DECISION

- **Form:** for a product whose pack holds more than one piece, the Stock Adjust (physical count) dialog takes **Full packets** and **Loose pieces**. Full packets is prefilled with the whole packets on hand; Loose pieces starts blank. A one-piece pack keeps the single count field. The fridge figure stays a whole-packet display count.
- **Count:** the counted stock is full packets × pack size + loose pieces, kept exactly in pieces (DEC-035). Loose pieces may be 0; a figure of a full pack or more is added as pieces, not refused.
- **Blank means "not counted":** with Full packets unchanged and Loose pieces blank, stock, lots, movements and the movement epoch stay as they are, and the fridge figure can still change. With Full packets changed, the count is refused until Loose pieces is filled in (0 if none). A blank never removes loose stock.
- **Stale review:** the count is checked against the exact on-hand pieces and the pack size the dialog showed; any change in between is a stale review and nothing is saved.
- **Everywhere:** the same rules hold in the core, `LocalAuthority` and the SQL authority (`count_stock`), for every role DEC-034 lets count stock. This departs from the HTML's `adjustStock`, which takes a single, possibly fractional, packet figure.

## DEC-037 Owner backups leave the device with the session (F-008)
- Decided by: owner (2026-12-02: "Remove from device"; "Share + restore from file"); the handling of older shared backups, the other ways a session ends and the queued-actions note were proposed by the reviewer and recorded with it
- Status: OWNER DECISION

- **Removal:** when an account's session ends on a device (sign-out, downgrade from Owner, revocation, the sign-in service ending the session, or a change of authority connection), the app removes that account's backups, every restored copy, every copy of a chosen backup file and any other device file holding Owner-only figures (costs, buy rates, FIFO values, margins, profit; DEC-034). Copies already shared or saved outside the app are not affected.
- **Older backups:** backups in the shared `backups` folder from before backups were kept per account have no recorded maker. They are listed for no one and are removed at the first session end on that device.
- **Listing:** an on-device backup is listed and restorable only for the account that made it.
- **Keeping a copy:** as with the HTML's "⬇ Full Backup (.json)" and "⬆ Restore Backup", an Owner can share or save a copy of any listed backup (desktop: the native Save dialog, so the copy lands in a folder the Owner chooses; Android: the share sheet), and can restore a backup file chosen from outside the app through the existing file picker. A chosen file is checked at a fresh place first, exactly like an on-device backup, so a bad file changes nothing. Only an Owner can do either.
- **Messages:** the downgrade, revocation and sign-out messages say this account's backups were removed from this device. The Backup section says backups stay on the device only until sign-out, and to share or save a copy to keep one. No message claims a removal that did not happen; a failed step is reported as incomplete cleanup.
- **Not a device copy:** the built-in simulation's own authority ledger (`simulated-authority/`) stands in for the server's records and is not removed; it exists only in the offline trial, never with a real authority.
- **Unchanged:** a normal sign-out still keeps the account's unsent queued actions for its next sign-in, and a downgrade or revocation still discards them. Queued actions are outside this decision.

## DEC-038 Screen departures from the HTML (OPEN-013)
- Decided by: owner (2026-12-23, written in `docs/OPEN.md`, then "go"). The owner's words are quoted in each item.
- Status: OWNER DECISION

- **Deleting a product that is on a posted bill** ("this is good"): the app keeps refusing. The HTML deletes it.
- **Clear All, Cloud Sync, Google Sheets and Connect Backup Folder** ("remove them"): the inactive controls are removed, along with log wording used only by them. The app's own server connection, backups, exports and activity log stay.
- **Bill image** ("just need to send to whatsapp in png (or anything just need it to look good for the customer) rest doesnt matter"): the app's own PNG stays; the HTML's page-to-image route is not needed. A shop detail that is not set, such as the mobile number, leaves no empty label.
- **Walk-in bills** ("yeah good"): "Local - Neighbor (Cash)" stays items only, paid in full, with no editing. Other names not in the customer list stay refused.
- **Restoring a backup** (the owner asked what the difference is, was told, and said "go"): stays settings only, with posted data reloaded from the authority. A backup file therefore cannot bring back posted records if the server's data is lost, so automatic server backups are required before going live.

## DEC-039 Product details, loose pieces and rates on New Bill
- Decided by: owner (2026-12-23: "go and save all 3 pack size, unit and MRP stored"). The New Bill rules were proposed by the reviewer and accepted with "go". The owner was asked whether Managers may change a rate and did not answer separately; the reviewer's recommendation applies until the owner says otherwise.
- Status: OWNER DECISION

- **Stored:** Pack Size (text), Unit (text) and MRP are stored with the product by the authority, entered on Products, and used wherever the HTML uses them. None is a cost, so a Manager may see them (DEC-034). They are separate from Pcs/Packet, which alone drives piece accounting.
- **Loose pieces:** a New Bill line is sold by Packet or by Piece, as in the HTML. A piece line's rate starts at the MRP. With no MRP the rate must be typed; it is never silently zero. Stock stays exact in pieces and loading is charged per packet, rounded per bill (DEC-035).
- **Typed rate:** the Owner and a Manager may type a different rate on a line while billing. A typed rate is what posts; an untouched rate still follows the authority's current price and its stale-price check. A refusal never reveals a cost to a Manager.
- **Past bills:** a posted bill keeps the pack, unit, MRP and rate it was made with. Later product changes do not alter it.

## DEC-040 Payment on a bill, and walk-ins paying online
- Decided by: owner (2026-12-25: walk-ins may pay online, chosen as "Allow online"). The other rules follow the HTML and are recorded by the reviewer.
- Status: OWNER DECISION

- **Walk-in bills:** "Local - Neighbor" may be paid in cash or online, still in full. This changes DEC-038 on that point only; items only, no editing and no other unlisted names stay as they were.
- **Payment mode:** every bill carries how it was paid, as in the HTML, so online money is not counted as cash in the Cash Book. Bills recorded before this are cash.
- **Paid above the bill:** as in the HTML, a listed customer may pay more than the bill. The extra clears the old balance or becomes an advance. A walk-in may not.

## DEC-041 Selling more than the recorded stock
- Decided by: owner (2026-12-25, asked whether a bill may post when the recorded stock is too low: "always allow it")
- Status: OWNER DECISION

- **Never blocked:** a sale, an edit or a restored bill is never refused for lack of stock, for the Owner or a Manager, as in the HTML. Stock goes below zero until the goods are received or counted.
- **No extra step:** there is no confirmation or warning to press through. Stock below zero is shown as the HTML shows it.
- **Cost:** pieces sold beyond the lots are costed as the HTML costs them, and a bill keeps the cost it was sold at.

## DEC-042 Customers, stock found by a count, and purchase orders
- Decided by: reviewer (2026-12-27), so that the work listed in [OPEN-013](OPEN.md#open-013-app-screen-departures-from-the-html) can go on. The owner was told of them on 2026-12-27 and has not replied yet.
- Status: REVIEWER DEFAULT, open to the owner's change

- **Customers:** renaming a customer, their GSTIN, their opening balance and deleting them are the Owner's. A Manager adds customers and edits their mobile and address, which is all DEC-034 lists.
- **Stock found by a count:** it costs what the HTML charges for stock that no lot covers: the last buy price, else the newest lot's rate, else 0. Stock Value and Profit are then always figures.
- **Purchase order numbers:** an order gets its number when it is saved, keeps it, and the number is not used again after a delete. In the HTML, deleting the newest order frees its number.
- **Deleting a purchase order:** the Owner may delete one even after goods were received, as in the HTML. Stock goes back down, below zero if the goods were sold (DEC-041). Past bills keep their cost and profit.
- **Blank rate when receiving goods:** it counts as 0, as in the HTML, so the order's rate, the buy price and the supplier's price stay as they were.

## DEC-043 How long a device shows its data without the server
- Decided by: reviewer (2026-12-29), so that the app can open without a connection ([OPEN-017](OPEN.md#open-017-opening-the-app-without-a-connection)).
- Status: the limit is replaced by the owner's 7 days ([DEC-044](#dec-044-the-owners-answers-of-2026-12-31)); the rest is a REVIEWER DEFAULT, open to the owner's change

- **72 hours:** a device shows its copy and keeps drafts for 72 hours after the server's last answer. Then it shows only "Connection needed" and opens by itself when the server answers. Nothing on the device is deleted.
- **Why a limit:** a staff member who has left must lose access (DEC-034), and a device without a connection cannot be told. A shorter time shuts them out sooner; a longer one helps through a long outage.
- **Clock:** a clock set back by more than 10 minutes locks the page too. Small steps back are not noticed.
- **Saving still needs the server:** nothing is posted by itself when the connection returns.

## DEC-044 The owner's answers of 2026-12-31
- Decided by: owner (2026-12-31, asked six questions). The lines marked "default" were added by the reviewer to make an answer buildable, and are open to the owner's change.
- Status: OWNER DECISION

- **One press saves and posts a bill when online:** for the Owner and a Manager, with payment and balances on the form, as in the HTML. Without a connection the bill is kept as a draft, and a reconnect never posts it by itself (DEC-034).
- **Half crates and part packets are sold.** Default: stock stays in whole pieces (DEC-035), so a part quantity must come to whole pieces for every product in it; anything else is refused in plain words, never rounded.
- **Negative amounts are needed for returns and corrections.** Default: whoever may make an entry under DEC-034 may make it negative; nothing new opens to a Manager, and each one is in the activity log.
- **Default, the cost of a return:** returned goods go back into stock at what they cost, and the return takes that cost off the bill. The HTML gives a return no cost, so its profit falls by the whole sale: of 10 packets bought at ₹480 and sold at ₹500, 4 returned take ₹80 off the profit here and ₹2,000 there.
- **A bill has only items from Products.** The HTML bills a typed name with no product; the app does not.
- **The server chooses GST invoice numbers.** They cannot be typed.
- **A device shows its data for 7 days without the server,** instead of 72 hours (DEC-043). A staff member who has left can read what is on an offline device for up to 7 days.

## DEC-045 The app updates itself
- Decided by: owner (2026-12-31: "when i add changes to github the app on the device would update itself"; the same day "yes" to releases only and to GitHub for the tablet). The lines marked "default" were added by the reviewer and are open to the owner's change.
- Status: OWNER DECISION. Built ([result](RESULTS.md#the-app-updates-itself-2026-12-31)); no release has been made yet. Needed in the first version installed in the shop, because a version without it cannot update itself.

- **Source:** new versions come from this repository's GitHub releases.
- **Releases only:** a device takes a published release, not every push. A release is published after its checks pass, and after the server has the migrations it needs.
- **Default, when:** the app looks for a version when it opens and once a day. It downloads in the background and installs when the app is next closed or opened, or on "Update now", never while a bill is open or a request has no answer yet.
- **Default, server first:** the server keeps accepting the version before, so a device that was offline can still post.
- **Signed:** a device installs only files signed with the shop's update key. The private key is never in the repository; without it no installed app can be updated again.
- **Android:** the Tauri updater's setup is for desktop only. The tablet takes a signed APK from the same GitHub release, not from Google Play; Android may ask the user to confirm each one. The shop's tablet has Android 14 (owner, 2026-12-31), where an app may update itself without a question once installs from it are allowed; to be tried on the tablet.

## DEC-046 An automatic full backup on the computer
- Decided by: owner (2026-12-31: "I want automatic full backup on local"). It replaces "Connect Backup Folder" in the list of removed controls in [DEC-038](#dec-038-screen-departures-from-the-html-open-013). The lines marked "default" were added by the reviewer and are open to the owner's change.
- Status: OWNER DECISION. The folder backup is built ([result](RESULTS.md#an-automatic-full-backup-on-the-computer-2026-12-31)); filling an empty server from a file is not.

- **Default, where:** the Owner chooses a folder once, on Windows or macOS, as in the HTML (L853-945). A folder on a synced drive or a USB disk also survives the loss of the computer. A tablet has no such folder in the first version; the Owner shares a backup from it as today.
- **The backup computer** is the shop's Windows PC (owner, 2026-12-31).
- **Default, when:** after changes have reached the device, one current file is written again, and one dated file each day; the last 30 dated files are kept. The app must be open with the Owner signed in. Settings shows when the last one was written, and a failure is said, not hidden.
- **Default, whole files only:** a file is written beside the old one and then takes its place, so a power cut never leaves half a backup.
- **What is in it:** everything the Owner's device holds, with costs and profit. The folder is outside the app, so the files stay after sign-out (DEC-037) and whoever opens the folder can read them.
- **Not a server backup:** restoring one in the app brings back settings only (DEC-038). To be of use after a loss of the server, a file must also be able to fill an empty server; that step is to be built and tried with it. The server's own backups are still required.
