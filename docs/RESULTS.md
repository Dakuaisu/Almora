# Results

## Phase 1 discovery

These are development checks and dispositions, not acceptance or production outcomes. **FAIL** means the preflight check did not meet its criterion; **BLOCKED** means prerequisite evidence or setup is missing; **NOT RUN** means the check was not attempted. No app-level pass or failure was observed. Build reference: contract `e0500b3`; the uncommitted repository HTML is owner-confirmed as the deployed file, with deployment dependencies still unverified.

| Result ID / case | Kind | Environment / fixture | Expected | Observed / value | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| DISC-HASH / R-1 | development | Local source file; no runtime fixture | Candidate digest matches the previously pinned digest | SHA-256 `cd2887712e8a5a7e2fb9d45299d9034614cb4f9ec640a08ab1670acc42dd0043`, matching the prior candidate fingerprint only | PASS | `shasum -a 256 /Users/apple/ALM/ALM_Business_Manager.html`; [baseline record](PHASE1_DISCOVERY.md#baseline-and-evidence-status) |
| DISC-ISO / R-1 | development | Local macOS shell; Playwright MCP; no ALM data or navigation | Actual disposable browser runs under verified deny-by-default egress, with an inert loopback-positive/outbound-negative probe before app load | Docker CLI could not connect to its local daemon; `sandbox-exec` ran inert `true` but that command did not test networking or establish inheritance by the Playwright browser. MCP tab listing showed `about:blank` only. No qualifying containment probe ran. | FAIL (preflight gate only) | `docker image ls`, `sandbox-exec` inert smoke check, Playwright `browser_tabs` list; [isolation checklist](PHASE1_DISCOVERY.md#isolated-walkthrough-checklist) |
| DISC-START / L01-01 through L01-13 | development | Synthetic cases planned; no profile loaded the candidate. L01-02/L01-03 revision pairs are synthetic inputs (localStorage / IndexedDB): 2 / 1, 3 / 3, and 1 / 2. | Observe startup, arbitration, corrupt data/recovery, restore, shortcut and one-time schema upgrade per case. Source-derived winner markers for the three pairs: `L01-FIXTURE-LS`, `L01-FIXTURE-LS`, and `L01-FIXTURE-IDB`, respectively. | No runtime outcomes observed. Static fixture check output: `true` (`jq -e` verified the fixture shape, revision pairs, markers, and NOT RUN labels). Static development evidence only. | NOT RUN | [Synthetic arbitration fixture](phase1-storage-arbitration.json), [fixture case notes](PHASE1_CASES.md#fixed-revision-arbitration-fixtures-not-run), [startup cases](PHASE1_CASES.md#startup-and-recovery-run-first-after-isolation-passes), [schema upgrade cases](PHASE1_CASES.md#one-time-schema-upgrade-not-run) |
| DISC-INLINE / L01-14 | development | Planned synthetic startup on an isolated loopback origin; candidate not loaded | Compare the candidate's inline resource declarations with browser rendering, script execution and observed requests | No rendering, script execution or request evidence was collected. Deployed dependency verification remains OWNER-BLOCKED under OPEN-001. | NOT RUN | [Inline-resource case](PHASE1_CASES.md#inline-page-resources-not-run), case commit `0c0f1a7`; existing DISC-ISO failure unchanged |
| DISC-MIRROR / L01-15 | development | Planned synthetic storage fixtures in an isolated disposable browser; candidate not loaded | Compare write attempts around the localStorage mirror cutoff, then distinguish the save warning, durable readback and reload selection after IndexedDB completion or abort at the cutoff | No write, readback, or reload outcome was observed. | NOT RUN | [Mirror cutoff and reload case](PHASE1_CASES.md#localstorage-mirror-cutoff-not-run); case commits `8c95600` and `ab47dcf`; existing DISC-ISO failure unchanged |
| DISC-ACTIONS / L02 through L20 | development | Synthetic cases planned | Compare documented source branches to isolated observations | Static expectations only; no observed values, artifacts or mock share run | NOT RUN | [Action cases](PHASE1_CASES.md) |
| DISC-DEPLOY / OPEN-001 | development | Owner confirmation and local repository hash; no laptop session | Identify the deployed HTML and capture dependency evidence | Owner confirmed `ALM_Business_Manager.html` is the deployed copy. A fresh `shasum -a 256` returned `cd2887712e8a5a7e2fb9d45299d9034614cb4f9ec640a08ab1670acc42dd0043`, matching the pinned digest. Deployment dependencies were not verified. | BLOCKED (dependency evidence only) | Owner message, [baseline record](PHASE1_DISCOVERY.md#baseline-and-evidence-status), DEC-012 |
| DISC-DATA / OPEN-002 | development | No authorized live discovery channel or approved samples | Capture live metadata and compare protected Supabase/Sheets/JSON evidence | No live connection or capture; no precedence assigned | BLOCKED | [Data checklist](PHASE1_DISCOVERY.md#read-only-data-discovery-checklist), DEC-013 |
| DISC-DEVICE / OPEN-005 | development | Windows/macOS laptops and Android tablets not confirmed | Record results on each approved target, including actual receipt of WhatsApp image and separate print/PDF output | No approved targets/test accounts or recipients; no handoff attempted | BLOCKED | [Device matrix](PHASE1_DISCOVERY.md#device-and-sharing-matrix), DEC-014 |
| DISC-REPORT / L16-02 through L16-06 | development | Static trace of candidate HTML; synthetic fixtures specified only | Verify cutoff, cancellation, valuation, product identity and chart behavior in isolation | Source expectations added; candidate not opened and no later containment preflight run | NOT RUN | [Action cases](PHASE1_CASES.md), original DISC-ISO failure above |
| DISC-ISO-FOLLOWUP / R-1 | development | Local macOS tool availability only; no browser probe | Launch a disposable browser with process-scoped deny-by-default network controls and verify allowed loopback and denied egress with inert local controls before opening the candidate | Docker CLI still could not reach its local daemon; no local browser or Playwright launcher was found on PATH for a process-scoped sandbox. A disposable MCP context alone does not establish OS-level egress containment. No host-wide changes, network probe or candidate navigation. | NOT RUN | Local `command -v` and `docker image ls`; original DISC-ISO failure is unchanged. Synthetic L01 and all candidate runtime cases remain NOT RUN. |
| DISC-VM / R-1, OPEN-008 | development | Owner-provided Lima VM `alm-walkthrough`; guest-only setup authorized | Establish a supported, pinned Playwright/Chromium pair and verify private-lab containment before transferring the HTML | Guest shell reached; `lsb_release` and `uname` reported Ubuntu 26.10 on `aarch64`. This release is outside Playwright's documented support matrix. No Playwright, Chromium, or container runtime was found on the guest's `PATH`. Mount inspection found no Lima shared filesystem, and the repository HTML path was not readable in the guest. No tooling was installed or HTML transferred. | BLOCKED (supported browser environment) | `limactl shell`, `lsb_release`, `uname`, `findmnt`, `command -v`, `test -r`; [Playwright system requirements](https://playwright.dev/docs/intro#system-requirements); [OPEN-008](OPEN.md#open-008-contained-browser-for-phase-1-walkthrough), DEC-017 |
| DISC-VM-GATE / R-1, OPEN-008 | development | Prospective contained guest browser; tooling prerequisite blocked at DISC-VM | Record matched reachability control, loopback receipt, browser-attributed OS denial, no matching non-loopback receipt, and effective default-deny policy | No browser launched and no containment evidence collected. The candidate was not transferred, served or opened; synthetic L01 remains NOT RUN. | NOT RUN | [Inert browser gate](PHASE1_DISCOVERY.md#inert-browser-gate-not-run); original `DISC-ISO` failure unchanged |

## Phase 2 local synthetic slice

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-LOCAL / R-5, R-6 | development | Local Rust crate, inline synthetic roles and drafts, in-memory store | Owner and Manager can save, reopen and edit provisional drafts; Owner receives synthetic total profit and Manager receives a denial without a value | `cargo test --offline`: 4 passed, 0 failed. Formatting and offline Clippy passed. LSP diagnostics timed out. | PASS (local slice only) | [Public API tests](../phase2-local/tests/phase2_local.rs), [Cargo manifest](../phase2-local/Cargo.toml), DEC-019; tested in the working tree before commit `ca02c32cbf7be19a9da8da008e932784be92b8b1`. |
| P2-SQLITE / R-5, R-6 | development | Local Rust crate, installed `sqlite3` CLI, synthetic database under the ignored Cargo build directory | A fresh process reopens committed drafts without posting; a failed edit preserves the prior draft; only Owner receives total profit | `cargo test --offline`: 7 passed, 0 failed; 1 worker excluded from direct discovery and invoked by the restart test. An edited draft and an empty draft reopened intact in a fresh process; the schema contained only draft tables. The injected line-insert failure rolled back the edit. Owner received the synthetic total and Manager received a denial. Formatting and offline Clippy passed; LSP diagnostics timed out. | PASS (local synthetic slice only) | [Restart and rollback tests](../phase2-local/tests/sqlite_restart.rs), [SQLite adapter](../phase2-local/src/sqlite.rs); working-tree run, uncommitted |

| P2-CONFIRM / R-6, R-7 | development | Single-product in-memory posting fixture; no SQLite posting or network | Explicit Owner confirmation applies fixture stock, receipt, and ledger effects once; stale terms, Manager or conflicting requests, and failed validation do not post | 7 confirmation tests passed. An identical retry after a price change returned the original receipt. Competing reviewed drafts did not oversell in sequential execution; checked arithmetic failures left posting state unchanged. | PASS (local fixture only) | [Confirmation implementation](../phase2-local/src/confirmation.rs), [confirmation tests](../phase2-local/src/confirmation/tests.rs); uncommitted working-tree run |
| P2-RECONNECT / R-5, R-6, R-7 | development | Synthetic SQLite draft, separate writer and reader processes, in-memory confirmation fixture | Reconnect reviews but does not post; a changed price requires a fresh Owner review and explicit confirmation; Manager cannot confirm or read total profit | Reconnect, stale review and Manager denial left receipt count, stock and ledger unchanged. Owner saw the new price and explicitly confirmed; the fixture posted once. Independent readback confirmed the draft was unchanged and SQLite still held only provisional tables. | PASS (local fixture only) | [Reconnect regression](../phase2-local/tests/sqlite_restart/reconnect.rs); `cargo test --offline --manifest-path phase2-local/Cargo.toml` |
| P3-DRAFT-ENTRY / L03-04 | development | Pure Rust draft-entry transitions, synthetic inputs | Preserve Cancel/Discard/Continue for guarded New Bill entry, and immediate fresh-draft outcomes for direct Fresh Bill and Clear | 7 transition tests passed. No screen, browser, storage mutation or target device was exercised. | PASS (local domain logic only) | [Draft-entry implementation and tests](../phase2-local/src/draft_entry.rs); uncommitted working-tree run |
| P3-DRAFT-ENTRY-REV / L03-04 | development | Clean `phase2-local` crate at `911c87c74367f602d5371d5598519b1b44336fe4`; local `sqlite3` on `PATH` | Reproduce the draft-entry transitions and adjacent local Rust regressions from committed source | 22 passed, 0 failed, including all 7 draft-entry tests. The 1 ignored restart worker ran through its integration tests. | PASS (committed local run only) | `cargo test --offline --manifest-path phase2-local/Cargo.toml`; recorded post-commit run at `911c87c` |
| P3-DRAFT-WORK / L03-04 | development | Synthetic typed active-form facts; working tree based on `911c87c74367f602d5371d5598519b1b44336fe4`, with the classifier and tests changed | Derive the New Bill prompt from the frozen HTML's `draftHasWork` (L3369-3370); preserve direct Fresh Bill and Clear without prompting or posting | 30 passed, 0 failed, including 15 draft-entry tests. Blank forms and qualifying work without finalized lines were distinguished. Both direct actions bypassed the prompt; the pure transition API has no posting path. The ignored restart worker ran through its integration tests. Formatting and offline Clippy passed; editor diagnostics timed out. | PASS (local domain logic only) | `cargo test --offline --manifest-path phase2-local/Cargo.toml`; [classifier](../phase2-local/src/draft_entry.rs) SHA-256 `ff9923cd11503bed62f4a36a97939a651baf7e563ee9f3e67d616074cacbc3e7`; [tests](../phase2-local/src/draft_entry/tests.rs) SHA-256 `a510d679ca04ce3681d4b6fdac9def14e26d0acb54a822ad6d1c13ccf12601cc`; not a committed-revision run |
| P3-DRAFT-WORK-REV / L03-04 | development | Clean crate at `1fc14a4147113c66a2d16a2c54c43308f9f84bea`; `sqlite3` on `PATH` | Reproduce the draft-work classifier suite from committed source | 30 passed, 0 failed, including 15 draft-entry tests. The restart worker was invoked by its integration tests. | PASS (committed local run only) | `cargo test --offline --manifest-path phase2-local/Cargo.toml`; previously reported post-commit rerun, separate from P3-DRAFT-WORK |
| P3-CUSTOMER-PREFILL / L03-04 | development | Clean crate at `ff90fe7c204f1ac1d870a0d3053a8b6cfc08b0be`; distinct synthetic customers | Match `openNewBill(cust)` (HTML L3373-3425): fresh and Discard set the requested ID and name; Cancel and Continue keep the existing customer; no-customer entry stays unassigned | 36 passed, 0 failed. Tests also preserved typed customer names without a selected ID. New forms contain empty provisional drafts; no posting or final invoice path is involved. Formatting and offline Clippy passed before commit; editor diagnostics timed out. | PASS (local draft logic only) | `cargo test --offline --manifest-path phase2-local/Cargo.toml`; [draft entry](../phase2-local/src/draft_entry.rs), [tests](../phase2-local/src/draft_entry/tests.rs); post-commit run |
| P2-CUSTOMER-SQLITE / R-5, R-6, L03-04 | development | Clean local crate at `c2e1cdd7be3ba491d42afc4fb573685e94e7c6f1`; `/usr/bin/sqlite3` on `PATH`; disposable SQLite database and synthetic fixtures only | Save and reopen the selected ID and name, typed name with no ID, and unassigned draft exactly; isolate a customer edit; keep save and reopen provisional and deny Manager total profit | 40 passed, 0 failed. The restart test used separate writer, reopen/edit, and final readback processes; all three states matched exactly, and only the edited draft changed. SQLite contained only provisional tables, with no sale or final invoice created by save or reopen; Manager received `AccessDenied` without a profit value. Older drafts reopened unassigned without losing lines, and a forced line-insert failure rolled back both customer and lines. The restart worker was excluded from direct discovery and invoked by its parent tests. Formatting and offline Clippy passed; editor diagnostics timed out. | PASS (local development only) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [restart and rollback tests](../phase2-local/tests/sqlite_restart/customer.rs); post-commit run |
| P2-CLIENT-RETRY / R-6, R-7 | development | Synthetic Owner clients in separate local processes; same in-memory posting fixture throughout; SQLite held the draft only, and a test-only file held the pending request, not a receipt | Drop the first response after posting; draft reopen sends nothing; an explicit retry repeats the exact identity and review and returns the original receipt; changed contents under the same identity conflict without further effects | The first client received EOF after posting. Reopen sent zero requests. Request `71` with the changed review returned `RequestConflict`; explicit retry sent the original identity and full review and the fixture returned the original receipt (draft `17`, invoice `1`, quantity `2`, total `250` minor units). There was one receipt, stock went from `5` to `3` and stayed there, ledger went from `0` to `250` minor units and stayed there, and next invoice stayed at `2` after posting. Offline suite: 41 passed, 0 failed; two workers excluded from direct discovery were invoked by their parent tests. Formatting, offline Clippy, and build passed; editor diagnostics timed out. | PASS (local client restart only; no authority restart, hosted concurrency, or acceptance evidence) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [restart test](../phase2-local/src/confirmation/tests/restart.rs); tested working-tree revision below |

P2-CLIENT-RETRY tested revision: working tree based on `790bb7ae0243cd4665f8c7f20ea23c3a8ef7f36e` with the following crate source changes (SHA-256, paths relative to `phase2-local/src/confirmation/`):

- `tests.rs`: `63e8880a439098c57bcd80eb0388bdc781b3eb3476446dfa73e9bd23a292aa5d`
- `tests/restart.rs`: `9311886bb352cc394f05ceb6039f819c53739db463ed70b9459cee236169712b`
- `tests/restart/codec.rs`: `ce665c8fc8a0e20415122b3c6f237938a1cceb5bad2944beb37dd4d6a10ec0db`
- `tests/restart/transport.rs`: `bc92345aaca37a962117ddc38c8f5045235b6a31d4bf29a7d6cfcdd7324899e7`

### Client restart: committed run

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-CLIENT-RETRY-REV / R-6, R-7 | development | Clean `phase2-local` crate at `dd841c18f56b97487349f3896d134965c220d4ad`; `/usr/bin/sqlite3` on `PATH`. A test-only file preserved the pending request, and the same in-memory posting fixture stayed alive across client restarts. | Reopen sends no request; explicit retry sends the original identity and unchanged review and gets the original receipt; a changed review under the same identity conflicts without additional effects | 41 passed, 0 failed. Both subprocess workers were invoked by their parent tests, not counted as standalone passes. The client-restart regression confirmed zero requests on reopen, the original receipt on retry, and `RequestConflict` for changed contents. The fixture still had one posted sale, stock of 3, and a ledger of 250 minor units. | PASS (synthetic client retry only; not evidence of durable application request storage, server-restart recovery, hosted concurrency, or acceptance) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [client-restart regression](../phase2-local/src/confirmation/tests/restart.rs); separate post-commit run |

| P2-SQLITE-PENDING / R-6, R-7 | development | Clean local crate at `ae214e2c552bc6e9018385918345b0b82b8f3b47`; `/usr/bin/sqlite3` on `PATH`; fresh synthetic client processes, no pending sidecar file. SQLite holds the request only; the same in-memory fixture owns the sale and receipt. | Commit the exact Owner approval before sending; send nothing on failed save, draft reopen, or Manager retry; explicitly retry the stored ID and contents after response loss and a price change | 46 passed, 0 failed; subprocess workers ran through their parent tests. An independent connection read the committed approval before the fixture posted. A forced SQLite abort sent nothing, and a duplicate ID did not replace the original approval. Reopen and Manager retry sent nothing. After the response was dropped and the fixture price and local draft changed, the explicit Owner retry sent the original ID and review and got the original receipt. Receipt count stayed at one, stock at 5 (from 8), and ledger at 579 minor units. Formatting, offline Clippy, and build passed; editor diagnostics timed out. | PASS (local synthetic only; no hosted authorization, server-restart recovery, concurrency, or phase acceptance) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [SQLite pending restart tests](../phase2-local/src/confirmation/tests/restart/sqlite_pending.rs); post-commit run |

### Competing local confirmations

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-COMPETING / R-6, R-7 | development | Clean crate at `60d659a7e96837a13a15a2d24fe2894758a49dd7`; `/usr/bin/sqlite3` on `PATH`; two synthetic Owner subprocesses with separate SQLite stores per case. The parent observed both sends and independently read both exact committed approvals before it called the same in-memory fixture's `confirm` serially. | Identical ID and review replay the same receipt; different IDs for one draft do not post twice; different drafts cannot both consume the last stock. Rejected requests have no partial posting effects. | Identical requests returned the same full receipt to both clients. The same-draft loser received `DraftAlreadyPosted`; the last-stock loser received `InsufficientStock` in both delivery orders. Each run recorded one sale and one receipt, issued invoice `1` only (next invoice `2`), allocated 2 units once, and left the ledger at 386 minor units. Stock went from 5 to 3 in the same-draft cases and from 2 to 0 in the last-stock case. No loser was recorded as posted. Save-before-send, reopen without automatic posting, explicit Owner retry, and Manager denial stayed covered. Focused: 7 passed, 0 failed; full: 49 passed, 0 failed. Worker entry points were invoked by their parent tests. Formatting, offline Clippy, and build passed; editor diagnostics timed out. | PASS (overlapping local clients; not Supabase transaction isolation or acceptance) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::restart`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [competing confirmation tests](../phase2-local/src/confirmation/tests/restart/competing.rs); post-commit runs |

### Atomic multi-line local confirmation

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-MULTILINE / R-6, R-7 | development | Clean crate at `0759ac26cd8ac8ffb069231fcdfd33a312d8aa25`; `/usr/bin/sqlite3` on `PATH`; synthetic products A and B priced at 125 and 210 minor units. SQLite held only drafts and pending approvals; the in-memory fixture owned the sale and receipt. | An explicit Owner confirmation posts all reviewed lines together. Later or cumulative stock shortages leave every posting effect unchanged. A lost-response retry replays the original receipt; changed contents conflict. Manager is denied. | The A, B, A sale posted quantities 2, 3, 1 as one receipt and one invoice (`1`; next invoice `2`). A stock fell from 8 to 5, B from 5 to 2, and the ledger rose from 0 to 1,005 minor units. A later B shortage and cumulative A shortage each left both balances, ledger, next invoice and posting records unchanged. After response loss, a fresh SQLite client resent the exact request despite a fixture price change and received the original receipt without new effects; changed contents returned `RequestConflict`, reopen sent nothing, and Manager retry was denied. Focused: 26 passed, 0 failed; full: 58 passed, 0 failed. Workers ran through parent tests. Formatting, offline Clippy, and build passed; editor diagnostics timed out. | PASS (local synthetic only; legacy numbering, FIFO valuation, hosted transactions, and acceptance not verified) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [atomic posting tests](../phase2-local/src/confirmation/tests/multiline.rs), [SQLite restart tests](../phase2-local/src/confirmation/tests/restart/sqlite_pending.rs); post-commit runs |

### Synthetic FIFO allocation

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-FIFO / R-5, R-6, R-7; L11-01, L03-02 | development | Local Rust working tree based on `8d970e80740f35ea5a0070f864eedbd41d666aae` (source fingerprints below); `sqlite3` on `PATH`; one synthetic product with oldest-first lots of 3 units at 80 and 4 at 20 minor units; sale price 125 minor units | Repeated lines share staged lot balances; a late shortage or cost overflow leaves every posting effect unchanged; an identical retry returns the original receipt without a second allocation; no cost appears in the client draft or SQLite | The first line took 2 from the oldest lot; the next took 1 from the oldest and 2 from the newer lot. Balances went from `[3, 4]` to `[0, 2]`; allocated cost was 280 minor units, separate from the 625 minor-unit sales ledger. Late shortage left `[3, 4]` and all posting state intact; cost overflow also rolled back. A fresh SQLite client retried after losing the first response and received the original receipt without changing the balances, cost, ledger, or posting records. The Manager-facing draft and independently queried SQLite schema and rows contained no lot costs. Focused: 5 passed, 0 failed; full: 63 passed, 0 failed. Formatting, offline Clippy, and build passed; editor diagnostics timed out. | PASS (local synthetic only; not historical costing, location, production numbering, hosted, device, or parity evidence) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib fifo`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [allocation and rollback](../phase2-local/src/confirmation/tests/fifo.rs), [restart and client inspection](../phase2-local/src/confirmation/tests/restart/fifo.rs) |

Source trace: the frozen HTML sorts purchase lots by ascending date (line 1220), consumes them in order (1273–1289), and carries prior lines' consumption forward through `_extra` (4042–4073). See [inventory case L11-01](PHASE1_CASES.md#stock-lots-dialog-assertions-not-run) and L03-02. This test uses preordered lots and whole units at integer costs. It does not implement the HTML's shortage-cost fallback, derive order from historical records, or infer location boundaries. The inventory cases remain NOT RUN.

P2-FIFO tested source fingerprints (SHA-256; paths relative to `phase2-local/src/`):

- `confirmation.rs`: `efee3618fb84db145451fd7eed0746f5d324db4c8b55709aca7e5af95f75edab`
- `confirmation/catalog.rs`: `877af081382da8246568b132293401c2f288c4d88cc83fc9c27f748f9bc02d14`
- `confirmation/tests.rs`: `4693a56cbaa4be87634d814fe439056966a63a388b55375ac04fbe4e8d046100`
- `confirmation/tests/fifo.rs`: `240eb4447743b099cd116e4762fbc94018b2e084eca1545ebe01445b74fa89af`
- `confirmation/tests/restart.rs`: `deb1d991aa664971066506ee2cb1e024e667fa4d6ac75e531f942bf414229efc`
- `confirmation/tests/restart/fifo.rs`: `36d8044ff9069ed2d37677da78c83a327df37b7c983261744000c38b0eba2d60`

**P2-FIFO committed run (development):** Clean crate at `08542cea1875574d0975ce0a3698d0bd964d1917`, with `/usr/bin/sqlite3` on `PATH`. `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib fifo` passed **8 tests, 0 failed**; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed **66 tests, 0 failed**. The full suite dispatched both restart workers from their parent tests. Quantity-only lots posted and replayed without supplying an allocation or sale valuation; explicitly seeded zero-cost lots recorded a known zero with the same receipt and posting effects. Mixed known and unknown allocations retained their individual costs without claiming a known sale cost. The priced case again took 3 units from the oldest lot and 2 from the newer lot, leaving `[0, 2]` from `[3, 4]`. Allocated cost was 280 minor units, separate from the sales ledger of 625 minor units. Late shortage and cost overflow left posting state unchanged, replay did not consume either lot again, and the Manager-facing draft and raw SQLite records showed no lot costs. Historical costs, shortage pricing, and location rules were not inferred. Hosted, device, parity, and acceptance gates remain open.

### Named unpaid and part-paid sales

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-NAMED-PAYMENT / R-5, R-6, R-7; L03-02 | development | Clean local crate at `ec3e2cf39daa01e3fa815fb0d76fdb99c1d7d7c8`; `/usr/bin/sqlite3` on `PATH`; synthetic named customers and one live in-memory fixture across client restart | Draft save and reopen do not post. Explicit Owner confirmation posts sale, received amount, due, invoice, and stock together. Rejection has no effects; an identical retry returns the original outcome; Manager is denied. | An unpaid sale recorded a total of 125, received 0, and due of 125 minor units; its customer's balance rose from 0 to 125. A same-name customer with a different ID kept a separate balance. In the part-paid restart case, saving and reopening left received and balance at 0; confirmation posted a total of 250, received 100, and due of 150, moving the balance from 0 to 150 minor units and stock from 3 to 1. Stock shortage and balance overflow left posting state unchanged. After response loss, retry returned the original receipt without another payment, balance increase, invoice, or allocation. Changed payment under the same request ID conflicted, and Manager was denied. Focused: 6 passed, 0 failed; full: 72 passed, 0 failed. Subprocess workers ran through their parent tests. Formatting, Clippy, and build passed; editor diagnostics timed out. | PASS (local synthetic only; hosted, device, production, parity, and acceptance gates remain open) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib named_payment`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [posting tests](../phase2-local/src/confirmation/tests/named_payment.rs), [client restart test](../phase2-local/src/confirmation/tests/restart/named_payment.rs); post-commit runs |

Source trace: [L03-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs). The frozen HTML stores the named customer ID, `total`, and `paid` on the bill (lines 4075-4124), and `custBalance` adds `total - paid` for active sales keyed by customer ID (lines 1158-1173). This milestone tests only that bill-level relationship in integer minor units. SQLite is not the posting authority. Historical payment allocation, credit policy, and legacy rounding were not inferred; L03-02 parity was not run.

### Exact Piece/Case conversion and loading

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-CHECKOUT / R-5, R-6, R-7; L03-02 | development | Clean crate at `d1b0ae513b4bd33e30db7129e952e60596704d7f`; `/usr/bin/sqlite3` on `PATH`; 12 Pieces at 17 and 2 Cases at 150, 6 Pieces per packet, loading rate 13 per packet, proposed received 100 (money in minor units) | Owner review: 4 packets, merchandise subtotal 504, loading 52, total 556. After confirmation: due 456, FIFO cost 260, lot balances `[3, 4]` to `[0, 3]`. With only 3 packets available, reject without posting. | Review and posting matched those amounts and balances. The shortage left stock, allocations, invoice, payment, balance, and posting records unchanged. After a lost response and a change in the current loading rate, a fresh client loaded the original SQLite approval and received the original receipt with no additional posting. Manager was denied; altered approvals did not post. Focused: 10 passed, 0 failed; full: 82 passed, 0 failed. Formatting, Clippy, and offline build passed; editor diagnostics timed out. | PASS (local synthetic whole-packet slice only; crates and unverified rounding excluded; L03-02 parity and acceptance gates remain open) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib checkout`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [checkout tests](../phase2-local/src/confirmation/tests/restart/checkout.rs), [approval checks](../phase2-local/src/confirmation/tests/checkout_guard.rs) |

Source trace: [L03-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs). The frozen HTML divides Piece quantity by pack size and passes Case/Packet quantity through (1033-1062). It multiplies entered quantity by the entered-unit rate for merchandise and adds converted packet count times loading rate (3988-4041); save-time FIFO uses the converted quantity (4042-4073). The two-Case row contributes two packets, not one for the whole row; the fixture does not infer a physical case-to-packet multiplier. Fractional conversions are outside this exact synthetic slice. SQLite stores pending approvals, not posting effects.

### Distinct-product crate checkout

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-CRATE-CHECKOUT / R-5, R-6, R-7; L03-02, L10-01 | development | Clean crate at `b24f21928d784fd2d43ef3b1adf7b91d5eb25faa`; `/usr/bin/sqlite3` on `PATH`; one crate row, count 2, rate 450, with 9 Pieces of product 2 (pack size 6) and 2 Cases of product 1 per crate; loading rate 13 per packet, proposed payment 100. Monetary values are in minor units. | One bill row; deduct 3 and 4 packets respectively only on confirmation. Subtotal 900, loading 91, total 991, and due 891. Reject a shortage in the second component atomically; replay the original receipt. | Save and fresh-process reopen left lot balances and posting state unchanged. Review matched the expected row price, deductions and amounts. Owner confirmation moved product 2 lots from `[2, 4]` to `[0, 3]` and product 1 from `[3, 4]` to `[0, 3]`, with authority-only FIFO cost 310. Issued invoice 1 (next invoice 2); sales ledger, money received and customer due moved from zero to 991, 100 and 891 respectively. With only 3 packets of product 1, both products and all posting state remained unchanged. After response loss and a rate change, retry returned the original receipt without new effects. Manager was denied confirmation and retry; the raw populated SQLite draft and approval contained no lot costs. Focused: 17 passed, 0 failed; full: 89 passed, 0 failed. Formatting, Clippy and offline build passed; editor diagnostics timed out. | PASS (synthetic distinct products only; not legacy or hosted parity) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib checkout`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml`; [crate checkout regressions](../phase2-local/src/confirmation/tests/restart/crate_checkout.rs) |

Source trace: the frozen HTML keeps the crate as one priced line (10301-10348), multiplies each component quantity by crate count before packet conversion (1040-1053), and calculates loading from total packets (4003-4041). The fixture uses an explicit per-crate price, not the rounded suggestion. Repeated components round-trip in the draft without deduplication but are declined at review. The [source-derived repeated-product case](PHASE1_CASES.md#fifo-across-bill-rows-and-repeated-crate-components-not-run) distinguishes frozen cost from physical depletion because `_extra` advances only after the whole crate row (4042-4073). That legacy walkthrough remains NOT RUN; this result does not select a valuation for repeated components. Fractional rounding, hosted, device, production and acceptance gates remain open.

### Incomplete draft posting guard

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-BILL-GUARD / R-5, R-6, R-7; L03-03 | development | Synthetic local Rust and SQLite; `/usr/bin/sqlite3` on `PATH`; working tree based on `62cf209751ec3981792d86116d8bcade05732aa7`, fingerprint below | Save/reopen incomplete drafts without posting. At checkout, reject missing billable items, customer name, and bill date in that order. Only explicit Owner confirmation can post the corrected draft. | Each field missing alone returned its typed reason; all three missing returned `MissingBillableItems`. With items present but name and date absent, `MissingCustomerName` came first. No rejected request produced a receipt or changed invoice numbering, stock, FIFO, received amounts, customer balance, or ledger. The incomplete draft reopened and was corrected under the same ID without posting. Explicit Owner confirmation posted once; exact replay returned the same receipt. The control issued invoice 1, moved stock from 5 to 3, and posted total 250, received 40, and due 210 in minor units. Manager was denied. Focused: 9 passed, 0 failed; full: 98 passed, 0 failed. Worker entry points ran through parent tests. Formatting, Clippy, and offline build passed; editor diagnostics timed out. | PASS (local domain validation only; rendered warnings and legacy UI parity NOT RUN) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l03_03`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [guard and SQLite control](../phase2-local/src/confirmation/tests/bill_guard.rs), [direct confirmation checks](../phase2-local/src/confirmation/tests/checkout_guard.rs) |

Source trace: [L03-03](PHASE1_CASES.md#counter-checkout-edit-and-outputs) and frozen `saveBill` (HTML lines 4022-4038). Dates are optional while drafting and are not defaulted. Repeated crate components remain intact in drafts; declining them at checkout is a fixture limitation, not an approved change to legacy valuation. Acceptance gates remain open.

P2-BILL-GUARD tested working-tree fingerprint: `e21c2f028d64c210a64bb5d9224ec4466c1a82bbbc6238ed38aff2f657961225` (SHA-256 of the ordered `shasum -a 256` output for modified and untracked, non-ignored `phase2-local` files, sorted by repository-relative path with `LC_ALL=C` and hashed by absolute path).

**P2-BILL-GUARD committed run (development):** Clean `phase2-local` crate at `ee1633770f96ea60323946f00646e813dcbf485b`, with `/usr/bin/sqlite3` on `PATH`. `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l03_03` passed **9 tests, 0 failed**. `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` passed **98 tests, 0 failed**; the two ignored worker entry points were exercised by their parent tests. The focused run reproduced the ordered rejection reasons, unchanged posting state, and SQLite correction control: only explicit Owner confirmation posted, exact retry returned the original receipt, and Manager was denied. This is local domain evidence only. Rendered warnings and legacy UI parity remain NOT RUN; no acceptance gate changed.

### Dated walk-in cash sale and receipt acknowledgement

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-WALK-IN / R-5, R-6, R-7; L03-01 | development | Clean crate at `d3f777e722c6d9234e4f09247d57e4181488477b`; `/usr/bin/sqlite3` on `PATH`; synthetic dated `Local - Neighbor` bill, fresh client processes and one live fixture | Owner posts full cash with no named debt; rejection and loss retain the active draft; reopen is inert; exact retry restores the receipt without reposting; matching acknowledgement alone clears the active entry and selects the receipt for preview | One sale and receipt, fixture invoice 1, 2 units sold for 250 minor units received in full, zero due and no named balance. Stock went from 5 to 3 and FIFO lots from `[1, 4]` to `[0, 3]`; sales and received ledgers each went from zero to 250. Rejection left the draft editable. Reopen sent nothing after the lost response. Explicit retry returned the same receipt without further effects; acknowledgement cleared only the matching active snapshot and selected the receipt. An edited snapshot and an unrelated saved draft were preserved; Manager was denied. Focused: 5 passed, 0 failed. Full: 103 passed, 0 failed; the two worker entry points ran through parent tests. Formatting, Clippy and offline build passed; editor diagnostics timed out. | PASS (local synthetic domain and client state only; rendered preview and legacy parity NOT RUN) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib walk_in`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [walk-in tests](../phase2-local/src/confirmation/tests/walk_in.rs), [client restart](../phase2-local/src/confirmation/tests/restart/walk_in.rs) |

Source trace: [L03-01](PHASE1_CASES.md#counter-checkout-edit-and-outputs). The frozen HTML offers `Local - Neighbor (Cash)` in the customer picker (3479-3503), provides `Paid Full` (3854-3883), and stores payment mode, total and paid on the sale (4075-4124). The successful-save callback clears the active form and selects the saved sale for preview (3978-3983, 4124-4131). The local client models the acknowledgement and preview selection in memory, retaining saved drafts and pending approvals in SQLite. It does not establish durable authority state, production numbering, or rendered-preview behavior. Acceptance gates remain open.

### Edit a posted sale with New Bill pending

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-SALE-EDIT / R-5, R-6, R-7; L04-01 | development | Clean crate at `c7680905b35b377ebf820d71d1c21a4b9a59dc72`; `/usr/bin/sqlite3` on `PATH`; named, part-paid sale in the synthetic in-memory fixture and a separate New Bill draft in SQLite | Reprice 2 retained units from 125 to 150 and add 3 units of a different product at 90 (minor units). Keep the original invoice, payment, and retained FIFO allocation. Cancel, shortage, and Manager denial must not post an edit. | The same sale and invoice 1 remained; the next invoice stayed at 2. Sales total and ledger moved from 250 to 570, money received stayed at 100, and customer due moved from 150 to 470 minor units. Retained stock stayed at 1, with frozen allocation cost 80. Added-product stock moved from 5 to 2; the new line cost 110, bringing sale FIFO cost from 80 to 190. Cancel and shortage left the original posting unchanged; Manager was denied. Save selected the edited receipt for preview and preserved the active and SQLite New Bill draft. Replaying the original posting returned its original receipt, and re-saving the stale edit was rejected. Focused: 6 passed, 0 failed. Full: 109 passed, 0 failed. Formatting, Clippy, and offline build passed; editor diagnostics timed out. | PASS (local synthetic domain and client state only; rendered, hosted, device and legacy parity not tested) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::edit`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [edit regressions](../phase2-local/src/confirmation/tests/edit.rs), [New Bill isolation](../phase2-local/src/confirmation/tests/edit/isolation.rs) |

Source trace: [L04-01](PHASE1_CASES.md#counter-checkout-edit-and-outputs). The frozen HTML copies the sale identity and retained `costAtSale` into a separate edit form (4137-4179), computes cost for new lines (4042-4074), replaces the sale in place (4118-4124), and previews the replacement only on successful save; Cancel closes the edit copy (4180-4201). This fixture covers repricing an unchanged retained line and appending a different product. It does not infer historical recalculation rules, durable edit retries, or production authorization. SQLite remains non-authoritative and acceptance gates remain open.

### Cancel and restore a posted sale

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-SALE-CANCEL / R-5, R-7; L04-02 | development | Clean crate at `76fdb9131a98e28fb3a9e368b1d2822428d31ea7`; `/usr/bin/sqlite3` on `PATH`; dated, named part-paid sale in the synthetic in-memory authority, no intervening stock movements | Keep the original sale and invoice; cancellation removes the active stock, due and profit effects but retains the CSV row; undo restores those effects once. Deny Manager mutations and profit access. | Active / cancelled / restored: stock `2 / 4 / 2`; FIFO lot balances `[0, 2] / [1, 3] / [0, 2]`; active sales `250 / 0 / 250`; active received `100 / 0 / 100`; customer due `150 / 0 / 150`; Owner gross profit contribution `150 / 0 / 150` (money in minor units). The frozen FIFO cost of 100 was retained. The actual serialized Sales CSV row kept invoice `1`, bill total `250` and paid `100`, with status blank / `CANCELLED` / blank; the row contained no cost or profit fields. The original sale ID and request record survived, and next invoice stayed `2`. Repeated cancel/undo and original request replay did not apply another stock or financial effect. Manager attempts left state unchanged and returned no profit or CSV. Focused: 8 passed, 0 failed; full: 117 passed, 0 failed. Formatting, offline Clippy, and build passed; editor diagnostics timed out. | PASS (synthetic local authority and scoped CSV only; no parity or acceptance claim) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::cancellation`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [cancellation and CSV regressions](../phase2-local/src/confirmation/tests/cancellation.rs) |

Source trace: [L04-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs). The frozen HTML retains the sale and number when toggling cancellation (6190-6238), excludes cancelled sales from active stock, customer balance and P&L calculations (1077-1173, 8756-8777), and serializes cancelled rows with their status and original paid amount (10060-10070). This fixture reverses the saved quantities against the same lots and conservatively rejects intervening stock movements. Active received totals are a fixture projection, not a refund. Historical FIFO recalculation, full legacy export parity, hosted, device, production, and acceptance gates remain open.

### Saved bill balance modes

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-PREVIEW-BALANCE / L05-01 | development | Clean crate at `3a7c3d798d8b2fb863cb6421013d947b73bf8b42`; `/usr/bin/sqlite3` on `PATH`; in-memory named bill dated `2024-02-29`, total 250 and paid 100, with a separate receipt of 60 dated `2024-03-01` created later. Amounts are in whole rupees. | As on bill date / Latest due: initially `150 / 150`; after the later receipt `150 / 90`; cancelled `150 / -60`; restored `150 / 90`. Fully paid walk-in: zero due, no toggle. | All balance pairs matched. The cancelled marker appeared in the projection while saved lines, total and paid remained intact. The walk-in total and paid were both 250; both mode requests returned zero due with no toggle. Switching modes left fixture state, the separate receipt, and bill content unchanged. The projection contains no FIFO cost or profit fields, and Manager access was denied. Focused: 5 passed, 0 failed; full: 122 passed, 0 failed. Formatting, Clippy, and build passed; editor diagnostics timed out. | PASS (local synthetic projection only; no rendered-preview, device, or legacy parity claim) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l05_01`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [preview tests](../phase2-local/src/confirmation/tests/l05_01.rs) |

Source trace: [L05-01](PHASE1_CASES.md#counter-checkout-edit-and-outputs). The frozen HTML uses earlier-created events for the previous balance (4322-4334), the active customer balance for Latest due (1158-1173, 4221-4233), and a cancellation marker without zeroing saved bill fields (4287-4309). The whole-rupee fixture avoids legacy rounding differences; historical payment allocation and rounding parity were not inferred. Acceptance gates remain open.

### Inert Print and Save as PDF outputs

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-ESTIMATE-OUTPUT / L05-02 | development | Clean crate at `bad5cc4fb65a2d5b2e65aafe0d02186e23d03231`; `/usr/bin/sqlite3` on `PATH`; L05-01 bill dated `2024-02-29`, with a later ₹60 receipt dated `2024-03-01`; in-memory popup sink and explicit synthetic current date `2024-03-15` | Each action emits its own document with `Estimate-1-<customer>` title, 2 units at ₹125, total ₹250, paid ₹100, and the selected balance: ₹150 on bill date or ₹90 latest. No posting, payment, or cost disclosure. | Both handlers emitted one complete script-free HTML document per call with the same escaped title and ordered line content. The `Fixture Cola & <case>` row showed quantity 2, rate ₹125.00 and amount ₹250.00. Items Total and Bill Amount were ₹250.00 and Loading/Delivery was ₹0.00. Each route showed Paid ₹100.00 and Balance Due ₹150.00 in bill-date mode, versus Paid on this bill ₹100.00 and Total Due (as on 15-Mar-2024) ₹90.00 in latest mode. Print recorded `_print` and an on-load intent; Save as PDF recorded `_pdf` and a 350 ms after-load intent. Neither executed the intent. Changing private FIFO costs left both captures identical; neither emitted cost or profit, and fixture state was unchanged. Focused: 15 passed, 0 failed; full: 137 passed, 0 failed. Formatting, Clippy and offline build passed; editor diagnostics timed out. | PASS (scoped inert document content only; no pagination, saved PDF appearance, or device evidence) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l05_02`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [captured document tests](../phase2-local/src/confirmation/tests/l05_02.rs), [privacy control](../phase2-local/src/confirmation/tests/l05_02_privacy.rs) |

Source trace: [L05-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs). Frozen HTML lines 4436-4457 use distinct popup targets and print timing with the same estimate title and shared invoice body. That body reads the current balance mode (4221-4233, 4268-4309); the adjacent `waText` handler starting at 4459 is not part of these actions. The local output covers the tested fields for a regular synthetic estimate, not the full legacy layout or nonzero-loading checkout and crate outputs. The frozen HTML was not launched, and no printer, system dialog, saved PDF, browser rendering, or hosted service was used. All acceptance gates remain open.

Combined offline working-tree run, including pending draft-entry tests: 22 passed, 0 failed; the 1 ignored restart worker was invoked by its parent tests. Formatting and offline Clippy passed; editor diagnostics timed out. The SQLite result covers a clean draft restart only. Confirmation effects and replay records are not durable; hosted authorization, server transactions, multi-device concurrency, and legacy or device parity remain unverified. No Phase 1 disposition or deployment gate changed.

### Inert estimate PNG handoff

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-ESTIMATE-IMAGE-HANDOFF / L05-03 | development | Local offline Rust crate at `caadf905fa3ac33b3dfba648913a4930e1d33e24`; in-memory sinks, posted invoice `1` from draft `41`, separate synthetic receipt, and a complete 68-byte 1×1 RGBA PNG standing in for renderer output. | Select native sharing or fallback after checking the exact file. Native rejection is terminal; fallback downloads before optional chat. Deny Manager before callbacks; leave bill and payment state unchanged. | Every file-bearing capture matched the input bytes, `image/png`, and `Estimate-1.png`. Supported: probe → one share with `Estimate #1` and `Synthetic business — Estimate #1`, whether accepted or rejected. Unsupported: probe → one download → chat intent `910000000000` only for the resolved synthetic mobile; no chat for absent, unmatched, or short mobile. Manager returned `AccessDenied` with no callbacks. Whole-fixture equality held in all cases. Focused: 4 passed, 0 failed. Full: 141 passed, 0 failed, 2 reported ignored by the top-level harness. Formatting, offline Clippy and build passed; editor diagnostics timed out. | PASS (local handoff decision only, not acceptance) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l05_03`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [ordered sink captures](../phase2-local/src/confirmation/tests/l05_03.rs) |

Source trace: [L05-03](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [`waInvoice`](../ALM_Business_Manager.html#L4768) at lines 4768–4805, and [`cleanPhone`](../ALM_Business_Manager.html#L4819) for phone resolution. The frozen HTML was inspected, not executed. No URLs were opened, no recipient was contacted, and no file was actually shared or downloaded. Image rendering, visual comparison, actual WhatsApp handoff, and all acceptance gates remain open.

### Inert estimate canvas and text fallback

| Result ID / requirement | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| P2-ESTIMATE-FALLBACK / L05-04 | development | Offline Rust crate at `3d6f6b38d37b27d82618383b4dfa8c6e6f35cf82`; synthetic posted regular packet estimate with prior balance and later receipt; stub render outcomes and in-memory sinks. | An HTML PNG bypasses canvas. After an HTML miss, canvas PNG uses L05-03 once; if canvas also misses, emit only encoded `waText` to the phone-specific or empty-phone destination. Manager invokes no callbacks; bill and payment state are unchanged. | HTML hit: HTML → file probe → download → chat intent. Canvas hit: HTML → canvas → file probe → download → chat intent, with exact PNG bytes, `image/png`, and `Estimate-2.png` at probe and download; neither image path emitted text. Both miss: HTML → canvas → one `_blank` text intent, no file callbacks. Its destination was `https://wa.me/910000000000?text=…` for a matching mobile and `https://wa.me/?text=…` for absent, unmatched, or short mobile. The query escaped `&` as `%26` and decoded to the independently specified source text, including reserved characters, Unicode, and the selected bill-date or latest balance. Manager: `AccessDenied`, zero callbacks. Whole fixture unchanged in every run. Focused: 5 passed, 0 failed; full: 146 passed, 0 failed, 2 reported ignored by the top-level harness. Formatting, offline Clippy and build passed; editor diagnostics timed out. | PASS (local fallback only) | `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l05_04`; `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`; [ordered sink captures](../phase2-local/src/confirmation/tests/l05_04.rs) |

Source trace: [L05-04](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [`waInvoice`](../ALM_Business_Manager.html#L4795) at lines 4795–4817 and [`waText`](../ALM_Business_Manager.html#L4459) at lines 4459–4476. The text check covers the regular synthetic packet fixture, not crate, loading-rate, or MRP variants. The frozen HTML was not executed, no URL was opened and no recipient was contacted. Canvas rendering, image legibility, actual WhatsApp handoff, and all acceptance gates remain open.

### Read-only ordinary-sale GST breakdown

**P2-GST-ORDINARY / L06-01 (development, PASS):** Offline Rust crate at `a8e99ddf2cbe28351a26ef7f122765b2b994c4bf`. Both jurisdiction requests used the same posted synthetic invoice `1`, dated `2024-02-29`, with ₹100 paid. Only the pre-resolved jurisdiction changed. The input prices were inclusive; the expected taxable unit price was independently calculated as ₹100 on each line.

| Saved line and tax inputs | Expected effective HSN, GST + cess | Expected taxable / combined tax | Observed emitted fields |
| --- | --- | --- | --- |
| Water, 2 × ₹105; no override | `22011010`, 5% + 0% | ₹200 / ₹10 | `22011010`, 5% + 0%; ₹100 taxable per unit, ₹200 taxable / ₹10 tax |
| Product, 1 × ₹120; product override 18%, cess 2%, HSN `22029920` | `22029920`, 18% + 2% | ₹100 / ₹20 | `22029920`, 18% + 2%; ₹100 taxable per unit, ₹100 taxable / ₹20 tax |
| Override, 1 × ₹112; product 18%, cess 5%, HSN `22029090`; saved line 12%, HSN `21069099` | `21069099`, 12% + 0% | ₹100 / ₹12 | `21069099`, 12% + 0%; ₹100 taxable per unit, ₹100 taxable / ₹12 tax |

| Output | Expected CGST / SGST / IGST | Observed CGST / SGST / IGST |
| --- | --- | --- |
| Intrastate invoice | ₹21 / ₹21 / ₹0 | ₹21 / ₹21 / ₹0 |
| Intrastate HSN groups, in line order | ₹5 / ₹5 / ₹0; ₹10 / ₹10 / ₹0; ₹6 / ₹6 / ₹0 | ₹5 / ₹5 / ₹0; ₹10 / ₹10 / ₹0; ₹6 / ₹6 / ₹0 |
| Interstate invoice | ₹0 / ₹0 / ₹42 | ₹0 / ₹0 / ₹42 |
| Interstate HSN groups, in line order | ₹0 / ₹0 / ₹10; ₹0 / ₹0 / ₹20; ₹0 / ₹0 / ₹12 | ₹0 / ₹0 / ₹10; ₹0 / ₹0 / ₹20; ₹0 / ₹0 / ₹12 |

Expected and observed in both outputs: ₹400 taxable, ₹42 combined tax, ₹442 grand total. Cess is included in the split, not added to the grand total again. The whole fixture was unchanged: saved sale intact, remaining stock `3 / 4 / 4`, paid ₹100, and customer balance ₹342. The allowlisted invoice exposed no cost or profit and was identical across different private FIFO costs. Manager access was denied before emission. Inexact arithmetic was rejected without emitting rather than rounded.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l06_01` → 6 passed, 0 failed.
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` → 152 passed, 0 failed, 2 reported ignored by the top-level harness. Formatting, offline Clippy and build passed; editor diagnostics timed out.

Source trace: [L06-01](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [`gstInfo`](../ALM_Business_Manager.html#L4872), [`gstInvoiceHTML`](../ALM_Business_Manager.html#L4989) and [ordinary Sales actions](../ALM_Business_Manager.html#L6140). Evidence: [captured invoices](../phase2-local/src/confirmation/tests/l06_01.rs) and [HSN splits](../phase2-local/src/confirmation/tests/l06_01_hsn.rs). No operator action was added. Crates, fractional-line rounding, deployed tax treatment, operator reachability, and all acceptance gates remain open.

### Standalone GST bill lifecycle

**P2-GST-STANDALONE / L06-02 (development, PASS):** Offline Rust fixture at `061b19a77157817768b02f80d4ea92fea4d03e95`. Saved synthetic standalone record ID `1`, invoice number `700`, with 2 Cola at ₹140 inclusive (40% GST), 1 Water at ₹105 inclusive (5% GST), and an explicit interstate jurisdiction. The initial form also had an unnamed row at ₹105 (5%), which contributed to form totals but was not saved. Editing changed Cola quantity to 3, replacing the same record. Cancellation kept that record, number, and line data, and the emitted invoice carried the cancelled flag. A subsequent edit of the cancelled record did not write or emit.

| Check | Expected taxable / CGST / SGST / IGST / total | Observed taxable / CGST / SGST / IGST / total |
| --- | --- | --- |
| Initial draft form | ₹400 / ₹45 / ₹45 / ₹0 / ₹490 | ₹400 / ₹45 / ₹45 / ₹0 / ₹490 |
| Saved interstate invoice | ₹300 / ₹0 / ₹0 / ₹85 / ₹385 | ₹300 / ₹0 / ₹0 / ₹85 / ₹385 |
| Edited draft form | ₹400 / ₹62.50 / ₹62.50 / ₹0 / ₹525 | ₹400 / ₹62.50 / ₹62.50 / ₹0 / ₹525 |
| Edited and then cancelled interstate invoice | ₹400 / ₹0 / ₹0 / ₹125 / ₹525 | ₹400 / ₹0 / ₹0 / ₹125 / ₹525 |
| Intrastate control, initial named lines | ₹300 / ₹42.50 / ₹42.50 / ₹0 / ₹385 | ₹300 / ₹42.50 / ₹42.50 / ₹0 / ₹385 |

Missing items, customer, and date respectively returned `Add at least one item with quantity`, `Enter the customer name`, and `Pick the invoice date`. Malformed optional fields returned `GSTIN must be exactly 15 characters` and `E-Way Bill number must be 12 digits`. Rejected writes emitted nothing and preserved the saved record. Manager access was denied for form, save, view, and cancel. Fixture snapshots showed no changes to ordinary sales, stock, payments, or customer balances. A fractional-rupee total was rejected rather than rounded.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l06_02` → 5 passed, 0 failed.
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` → 157 passed, 0 failed, 2 reported ignored by the top-level harness. Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L06-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [standalone edit and cancellation](../ALM_Business_Manager.html#L5260), [form totals](../ALM_Business_Manager.html#L5735), [save and warning guards](../ALM_Business_Manager.html#L5770), and [saved invoice calculation](../ALM_Business_Manager.html#L4989). Evidence: [lifecycle captures](../phase2-local/src/confirmation/tests/l06_02.rs) and [exactness controls](../phase2-local/src/confirmation/tests/l06_02_edges.rs). The frozen HTML was not executed. Rounding parity, deployed tax rules, production numbering, hosted and device checks, and acceptance gates remain open.

### Purchase order Parse & Fill and explicit Save

**P2-PO-PARSE-SAVE / L07-01 and L07-02 (development, PASS):** Offline synthetic Rust fixture at `5a9539c6124037c73407c88d9a4ae7bd804979cb`. Initial draft: `Original Supplier`, `2024-02-29`, `Keep this note`, and `Prior item` (12 at ₹5.30). The headered tab-separated paste contained an unnamed North row on `2025-02-03` (2 at ₹1.23), followed by South rows for `fixture lime` (3 at ₹2.30, pasted total ₹6.90) and `Fixture Unknown` (4 at ₹1.05, pasted total ₹9.20).

| Check | Expected | Observed |
| --- | --- | --- |
| Draft after Parse & Fill | First party/date even though the first row is skipped; note stays; usable lines replace old lines. | `Synthetic North`, no supplier link, `2025-02-03`, `Keep this note`. `Fixture Lime` linked to product `81`, 3 at ₹2.30; `Fixture Unknown` unlinked, 4 at ₹1.05. The old item was replaced, not appended. |
| Warnings before Save | Unknown product remains in draft; mixed parties stay in one order; flag mismatched total and skipped row. | The unmatched notice named `Fixture Unknown`; the mixed-party notice said `Paste had 2 parties — all rows went into this one PO`. The mismatch also named `Fixture Unknown`; 1 row was skipped. No supplier or order existed after filling. A paste with no usable rows did not change the existing draft. |
| Explicit Owner Save | Store one new supplier and one linked order with both lines and no receipt. | Stored `Synthetic North` and one linked order with the parsed date, note, product links, rates, and ordered quantities. Both received counts were 0; both dated receipt lists were empty. |
| Save with independently omitted fields | Warn and write neither record. | Missing supplier: `Enter supplier`. Missing usable item/quantity: `Add at least one item with an order quantity`. Missing date: `Pick the order date`. Each left suppliers, orders and stock unchanged. |

Stock stayed at 17 in the main fixture. In a separate control, the full inventory catalog (25 on hand) and the prior order's received count and dated receipt (1 on `2025-01-06` at ₹3.30) were unchanged after both Parse & Fill and Save. Manager attempts were denied before parsing or saving.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l07_` → 9 passed, 0 failed.
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` → 166 passed, 0 failed, 2 reported ignored by the top-level harness. Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L07-01/L07-02](PHASE1_CASES.md#po-parse--fill-not-run), [paste parser](../ALM_Business_Manager.html#L6390), [fill and warnings](../ALM_Business_Manager.html#L6585), and [explicit Save](../ALM_Business_Manager.html#L6713). Evidence: [draft, warnings, and saved records](../phase2-local/tests/l07_purchase_orders.rs) and [prior receipt controls](../phase2-local/src/confirmation/purchase_orders/tests.rs). The frozen HTML was not executed. This covers the typed, positive whole-quantity, headered TSV slice, not general paste parity. Receipt processing, supplier output, hosted and device checks, and acceptance gates remain open.

### Partially received PO outputs

**P2-PO-OUTPUT / L07-03 (development, PASS):** Offline Rust fixture at `9e45ebe485b48243c0a3ef6395f918f432e59212`. Synthetic `PO-042` was supplied explicitly for output, with 4 ordered cases, 1 already received, and a seeded dated receipt on `2025-01-06` at ₹3.30. The saved private purchase rate was ₹3.00. No receipt processing was used to create the fixture.

| Output | Expected | Observed |
| --- | --- | --- |
| Internal View | Partially received; ordered 4, received 1, cancelled 0, remaining 3. | Matched; item-name metadata supplied 12 bottles and ₹67.50 MRP. |
| Supplier Print/PDF sink and image-renderer input | Original 4 cases, product-ID MRP ₹89.50 and pack; no purchase rate, receipt progress, or monetary total. | Both captured the same supplier body with 24 tins & jars, ₹89.50, 4 ordered cases and 4 total cases. The print sink captured `_p` and a 350 ms after-load intent; the renderer input width was 760. Neither exposed the purchase rate or receipt progress. |
| Purchase-rate control | Change only the saved line purchase rate from ₹3.00 to ₹22.22; both complete supplier payloads stay identical. | Both complete captured payloads were identical. |
| Synthetic recipient and fallback intents | Resolve supplier ID/name as in source. Native share rejection is terminal; unsupported share downloads then requests chat only for a valid phone; absent PNG requests encoded text only. | Source lookup precedence and valid/invalid phone cases matched. Native branch captured the `o.png` probe then `Order-PO-042.png` share; rejection did not fall back. Unsupported branch captured download then optional chat. No-PNG branch captured only encoded text with the original 4 cases. |

Manager was denied before all sinks. Whole-fixture snapshots showed the order, dated receipt, and stock unchanged across outputs. The supplied PNG was a valid synthetic image fixture, not a bill rendering.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l07_03` → 7 passed, 0 failed.
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` → 173 passed, 0 failed, 2 reported ignored by the top-level harness. Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L07-03](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [supplier document and WhatsApp](../ALM_Business_Manager.html#L6777), [internal View](../ALM_Business_Manager.html#L6848), and [phone normalization](../ALM_Business_Manager.html#L4819). Evidence: [view and supplier content](../phase2-local/src/confirmation/purchase_orders/tests/output.rs) and [handoff branches](../phase2-local/src/confirmation/purchase_orders/tests/output/whatsapp.rs). Frozen HTML was not executed; no printer, recipient, or URL was invoked. Actual rendering, device handoff, hosted checks, and acceptance gates remain open.

### Partial purchase receiving and input checks

**P2-PO-RECEIVE / L08-01 and L08-02 (development, PASS):** Offline synthetic Rust fixture at `ba326b2a2b5b77f2e629a59cc877d974f4fcec2f`. The PO was dated `2025-01-01` and ordered 5 cases. Opening stock was 10 cases at ₹10.00; the initial PO rate and product buy rate were ₹10.00, with no supplier quote.

| Check | Expected | Observed |
| --- | --- | --- |
| First receipt | `2025-01-20`, 2 at ₹13.00; received/remaining 2/3, Partially Received; on hand 12, average ₹10.50, buy rate and quote ₹13.00. | Stored the expected date, quantity and rate. Counts, status, stock, average, buy rate and quote matched. FIFO had the new Jan 20 layer, and the movement query showed 2 on Jan 20 and 0 on Jan 10. |
| Backdated completion | `2025-01-10`, 3 at ₹9.00; received/remaining 5/0, Completed; on hand 15, average ₹10.20, buy rate and quote ₹9.00. | Stored the expected date, quantity and rate after the first record in the log. Counts, status, stock and costs matched. FIFO traversed opening stock, then Jan 10 (3 at ₹9.00), then Jan 20 (2 at ₹13.00); the movement query showed 3 on Jan 10 and 2 on Jan 20. A follow-on sale control consumed the older dated layer first without changing earlier allocation indices. |
| Independent controls after the first receipt | Zero quantity warns without writing; request 50 caps at 3; blank date uses fixed Jan 25; zero rate is logged without replacing the line rate. | `Enter at least one quantity to receive` with identical fixture; cap stored 3; blank date stored `2025-01-25`; zero-rate receipt stored ₹0.00 while the line rate, buy rate and supplier quote stayed ₹13.00, average stayed ₹10.50, and the FIFO layer used ₹13.00. |

An unmatched item retained its dated movement of 2 without changing the matched inventory or costs. The match control preferred a resolved product ID and fell back to the item name when the ID was absent or unresolved. Manager denial and a later invalid line in a staged batch both preserved the whole fixture.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l08_` (7 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (180 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L08-01/L08-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [receive handler](../ALM_Business_Manager.html#L7022), [cost and quote](../ALM_Business_Manager.html#L999), [remaining and status](../ALM_Business_Manager.html#L6252), [FIFO layers](../ALM_Business_Manager.html#L1180), and [movement dates](../ALM_Business_Manager.html#L10866). Evidence: [receipt and movement checks](../phase2-local/src/confirmation/purchase_orders/tests/receiving.rs) and [matching and allocation controls](../phase2-local/src/confirmation/purchase_orders/tests/receiving/matching.rs). The frozen HTML was not executed. Same-day ordering across POs and repricing old zero-rate FIFO layers after subsequent rate changes are not established by this slice. Close-remaining, historical reconciliation, hosted and device checks, and all acceptance gates remain open.

### Close Remaining on a partially received PO

**P2-PO-CLOSE / L08-03 (development, PASS):** Offline Rust fixture at `db82a82f14ce21871a97ec626e6ea5493febaae1`. The existing receiving path recorded 2 of 5 ordered cases on `2025-01-20` at ₹13.00 each.

| Action | Expected and observed ordered / received / cancelled / remaining | Status |
| --- | --- | --- |
| Open and dismiss the confirmation | 5 / 2 / 0 / 3; whole fixture unchanged | Partially Received |
| Manager attempts confirmation | 5 / 2 / 0 / 3; `AccessDenied`, whole fixture unchanged | Partially Received |
| Owner confirms | 5 / 2 / 3 / 0; only the line cancelled quantity changed | Completed, not Cancelled |
| Owner repeats confirmation | 5 / 2 / 3 / 0; whole fixture unchanged from first close | Completed |

No receipt or stock movement was created. Before and after confirmation, the dated receipt and movement still showed 2 cases on `2025-01-20`, on-hand stock was 12, the FIFO catalog was unchanged (including the Jan 20 layer of 2 at ₹13.00), average cost was ₹10.50, and the buy rate and supplier quote were ₹13.00.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l08_close_remaining` (1 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (181 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L08-03](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [Close Remaining confirmation](../ALM_Business_Manager.html#L7007) and [remaining and status](../ALM_Business_Manager.html#L6252). Evidence: [close lifecycle and invariants](../phase2-local/src/confirmation/purchase_orders/tests/receiving/close_remaining.rs). The frozen HTML was not executed. Historical reconciliation, hosted and device checks, and all acceptance gates remain open.

### Pending-only purchase order Edit

**P2-PO-EDIT / L08-04 (development, PASS):** Offline Rust fixture at `45febd397022eae6e0f6391ddd95c794d73d0be0`. On a pending 4-case order, Owner Save changed `Original note` to `Updated note` under the same PO ID. The rest of the fixture was unchanged, including on-hand stock of 25 and receipt history. With an edit copy open, the existing receive path recorded 2 cases on `2025-01-12` at ₹14.00 each. That made the order Partially Received and removed Edit availability. Saving the stale copy returned `OrderNotPending` and left the note, received count of 2, dated receipt, on-hand stock of 27, Jan 12 FIFO layer of 2 at ₹14.00, and Jan 12 movement of 2 unchanged. A competing note save while Pending invalidated the older copy; Manager open and save were denied without mutation.

**Static source-derived comparison, not a legacy walkthrough:** A test-only model rebuilt separate copies of a PO dated `2025-01-10`. The target line, Alpha, began with 5 ordered, 1 received, 1 cancelled, a ₹10.00 line rate, and a dated receipt for 1 at ₹14.00 on `2025-01-12`. Save carries received and cancelled counts from the first exact, case-sensitive item-name match, not from the product ID, and omits the dated receipt list. Expected and observed model values for Alpha:

| Variant | Stored result | On-hand quantity | Inbound movement | FIFO value |
| --- | --- | ---: | --- | ---: |
| Before Save | 1 received, 1 cancelled, receipt retained | 1 | Jan 12: 1 | ₹14.00 |
| Note-only | 1 received, 1 cancelled, receipt list omitted | 1 | Jan 10: 1 | ₹10.00 |
| Case-only rename, same product ID | 0 received, 0 cancelled, receipt list omitted | 0 | None | ₹0.00 |
| Remove Alpha, retain Beta | Alpha absent | 0 | None | ₹0.00 |

The duplicate-name control copied the first matching line's counts for both saved rows, even with different product IDs; reversing the prior rows changed which counts were copied. No operational code calls the source model.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l08_04` (8 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (189 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L08-04](PHASE1_CASES.md#po-save-and-edit-not-run), [Pending-only Edit](../ALM_Business_Manager.html#L6338), [detached form copy](../ALM_Business_Manager.html#L6521), [Save reconstruction](../ALM_Business_Manager.html#L6735), [quantity](../ALM_Business_Manager.html#L1097), [FIFO fallback](../ALM_Business_Manager.html#L1198), and [movement date fallback](../ALM_Business_Manager.html#L10866). Evidence: [guarded edit tests](../phase2-local/src/confirmation/purchase_orders/tests/note_edit.rs) and [test-only comparison](../phase2-local/src/confirmation/purchase_orders/tests/legacy_edit.rs). The frozen HTML was not executed. Historical reconciliation, legacy parity, and all acceptance gates remain open.

### Delete PO on a disposable copy

**P2-PO-DELETE / L08-05 (development, PASS):** Offline Rust tests at `bde172297f228a9253ea5de859eabfebc243828a`. The local receive path seeded 10 opening cases at ₹10.00, a control PO with 1 case received on `2025-01-02` at ₹10.00, and a target PO with 2 cases received on `2025-01-04` at ₹13.90. Deletion was exercised only in a private test copy of the purchase records; the source fixture and its materialized catalog were not modified.

| Check | Expected | Observed |
| --- | --- | --- |
| Warning, open, decline, and Manager confirmation | Warn about the selected PO's 2 cases, not the combined 3; opening, declining, or Manager denial leaves the fixture unchanged. | Exact received-case warning matched; all three paths preserved the full fixture and copied records. |
| Owner confirmation | Remove only the target PO and its dated receipt; no compensating receipt. | The control PO and its dated receipt survived unchanged and were the only remaining order record. |
| Derived on-hand and movements | On-hand 13 to 11. Jan 4 inbound 2 to 0; Jan 2 inbound stays 1. | Matched. Inbound on both PO document dates, Jan 1 and Jan 3, stayed at 0. |
| Stored costs and supplier quote | No rollback of stored prices. | Average cost ₹10.60, buy rate ₹13.90, and target supplier quote ₹13.90 were carried unchanged in the copied product and cost fields. |
| Unreceived PO control | Show the no-stock-effect warning, then remove the PO without changing stock or inbound movement. | Exact warning matched. On-hand stayed at 10 and inbound stayed at 0 after Owner confirmation. |

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l08_05` (4 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (193 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L08-05](PHASE1_CASES.md#counter-checkout-edit-and-outputs), [warning and delete callback](../ALM_Business_Manager.html#L6342), [cumulative PO quantities](../ALM_Business_Manager.html#L1097), [dated movement contributions](../ALM_Business_Manager.html#L10866), and [stored cost and quote writes](../ALM_Business_Manager.html#L999). Evidence: [disposable tests](../phase2-local/src/confirmation/purchase_orders/tests/legacy_delete.rs). No operational delete path was added, and the frozen HTML was not executed. Historical reconciliation, legacy parity, and all acceptance gates remain open.

### Purchase order paste formats and mismatch boundaries

**P2-PO-PASTE-FORMATS / L07-04 (development, PASS):** Offline Rust fixture at `829604cc6546fea7779c1095a8c6d680ded87a74`. Reordered headered TSV and headerless positional TSV both replaced the existing draft lines, kept `Keep this note`, selected `North Supply`, and resolved `29-Feb-24` or `29/02/24` to `2024-02-29`. Each produced `Fixture Lime Green` (unique partial match, product `7`, 2 at ₹1,234.56) and `Fixture Lime` (ambiguous between Green and Gold, unlinked, 1 at ₹505.01). One zero-quantity row was skipped. The unmatched-product, total-mismatch, and mixed-party notices were captured before Save. Explicit Owner Save preserved both lines and their links exactly, with zero received and empty receipt lists. Parse alone created no supplier or order; both actions preserved the two stock counts of 12 and 5. Manager was denied both actions.

| Pasted total | Computed total | Difference | Expected and observed mismatch |
| --- | --- | --- | --- |
| ₹100.00 (₹2 floor) | ₹102.00 | ₹2.00 | No |
| ₹100.00 (₹2 floor) | ₹102.01 | ₹2.01 | Yes |
| ₹500.00 (1% = ₹5) | ₹505.00 | ₹5.00 | No |
| ₹500.00 (1% = ₹5) | ₹505.01 | ₹5.01 | Yes |

A date-only header was recognized; an item/quantity-only row did not qualify as a header. Calendar-invalid inputs left the existing typed draft date unchanged without dropping an otherwise usable line. The frozen source normalizes some impossible dates without validating them; that behavior was not reproduced. Formatted money stayed exact in minor units; malformed or out-of-range amounts were skipped by the Rust slice.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l07_04` (7 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (200 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L07-04](PHASE1_CASES.md#po-parse--fill-not-run), [dates and numeric cleanup](../ALM_Business_Manager.html#L6405), [header detection and positional columns](../ALM_Business_Manager.html#L6439), and [product matching and unchanged strict threshold](../ALM_Business_Manager.html#L6493). Evidence: [draft, Save, and boundary tests](../phase2-local/tests/l07_04_purchase_paste.rs). The frozen HTML was not executed. This is development evidence for the tested TSV layouts, not general legacy parser parity; all acceptance gates remain open.

### Receipt-rate edge cases

**P2-PO-RECEIPT-RATE / L08-06 (development, PASS):** Offline Rust tests at `34d3cfec71f4df46e9833e8aed35d7ea7a0361c7`. Each case cloned the same five-case PO after a receipt of 2 cases at ₹13.00 on `2025-01-20`, then attempted to receive 1 case dated `2025-01-10`. Baseline on-hand was 12, average cost ₹10.50, and the PO line rate, last-buy rate, and supplier quote were each ₹13.00. The only dated FIFO layer was the Jan 20 receipt, at ₹13.00 per case.

| Raw rate input | Frozen source expectation (static; runtime NOT RUN) | Observed Rust result |
| --- | --- | --- |
| `0` | Parses as ₹0.00 and logs that rate. Stock becomes 13; average stays ₹10.50, and line rate, last buy, quote and new FIFO lot rate stay ₹13.00. | Typed zero posted 1 on Jan 10 at a recorded rate of ₹0.00. Stock became 13, total received 3, remaining 2. Average stayed ₹10.50; line rate, last buy and quote stayed ₹13.00. The new Jan 10 FIFO layer cost ₹13.00, independently of the zero receipt rate. |
| `-3` | Parses as −₹3.00 and would log that rate. Stock becomes 13; blended average becomes ₹9.46. Line rate, last buy, quote and new FIFO lot rate stay ₹13.00. | The test decoder produced typed −₹3.00; receiving returned `InvalidReceipt`. No new receipt or lot. Whole fixture matched the baseline, including stock, PO rate, movements, and costs. |
| `not a rate` | `+value \|\| 0` would log ₹0.00 and have the same effects as the zero input. | The test-only decoder rejected the text before constructing `Money` or calling receiving. No receipt or lot, and the whole fixture matched the baseline. This does not establish a production form parsing policy. |

The successful zero-rate receipt followed Jan 20 in the receipt log but preceded it in FIFO order; dated movements remained Jan 20: 2 and Jan 10: 1. A Manager request with typed zero returned `AccessDenied` and left the whole fixture unchanged.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l08_06` (1 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (201 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [raw rate input](../ALM_Business_Manager.html#L6970), [receipt parsing and logging](../ALM_Business_Manager.html#L7031), [average and supplier quote](../ALM_Business_Manager.html#L999), and [FIFO fallback](../ALM_Business_Manager.html#L1198). Evidence: [independent receipt-rate cases](../phase2-local/src/confirmation/purchase_orders/tests/receiving/rate_inputs.rs). No operational receiving behavior changed. Frozen HTML execution, hosted and device checks, legacy parity, and all acceptance gates remain open.

### Receive form on a mixed-status PO

**P2-PO-RECEIVE-FORM / L08-10 (development, PASS):** Offline Rust fixture at `4f6950376c36d40be21a4c08635275f7d36ef1cb`. The existing receive path seeded the mixed-status order for `Synthetic Grove`. The detached form retained the selected PO identity and saved row order, and defaulted its date to the injected `2025-01-20` rather than the PO or receipt date.

| Form row | Ordered / received / remaining | Saved rate | Expected and observed Receive now | Expected and observed quantity / rate editability |
| --- | --- | --- | --- | --- |
| Tangerine | 8 / 3 / 5 | ₹11.25 | 5 | Editable / editable |
| Apple | 2 / 2 / 0 | ₹8.90 | 0 | Disabled / disabled |
| Lime | 4 / 0 / 4 | ₹0.00 | 4 | Editable / editable |

Opening the form, changing local inputs, and discarding it preserved the whole fixture: no new receipt, and no change to stock, costs, or PO progress. Manager requests for existing and missing IDs both returned `AccessDenied` without form data or state changes. In a separate direct helper test, an Owner request for a missing ID returned exactly `PO not found`, with no form data or mutation. That direct call is not an operator action.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l08_10` (4 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (205 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L08-10](PHASE1_CASES.md#L168), [lookup and form defaults](../ALM_Business_Manager.html#L6924), and [field disabling](../ALM_Business_Manager.html#L6970). Evidence: [form projection tests](../phase2-local/src/confirmation/purchase_orders/tests/receive_form.rs). No frozen HTML was executed, and all acceptance gates remain open.

### Product entry and pricing

**P2-PRODUCT-ENTRY / L09-01 (development, PASS):** Offline Rust fixture at `e5d25cf05bbcb73685745bdcdb9cf1ed9db1086c`.

| Check | Expected | Observed |
| --- | --- | --- |
| Brand filter and duplicate add | Exact brand match only; a case- and whitespace-variant of an existing name is rejected even under a different brand. | `Grove` displayed only the soda, `grove` only the juice, and `Gro` neither. The duplicate warning named `Synthetic Soda` and advised using a different name. Filtering and duplicate rejection left the entire fixture unchanged. |
| Buy and margin inputs | Changing buy to ₹12.34 with the existing ₹2.00 margin gives sell ₹14.34; margin ₹2.67 then gives sell ₹15.01. | Both calculated values matched. Save and reopen returned buy ₹12.34, margin ₹2.67 and sell ₹15.01. |
| Sell input | Changing sell to ₹14.25 at buy ₹12.34 gives margin ₹1.91. | Save and reopen returned buy ₹12.34, margin ₹1.91 and sell ₹14.25. A fresh catalog-backed sale review used ₹14.25. On-hand stock stayed 11; stock lots and movement epoch were unchanged. |
| Blank versus zero reorder | Blank uses the current default; explicit zero remains zero. | Reopened values were 5 for the fresh fixture, 13 for the configured default, and 0 for an explicit zero. |
| Blank versus zero tax settings | Blank GST, cess and HSN remain unset and use defaults; explicit zero is retained. | Reopened soda overrides were unset and resolved to GST 18%, cess 0% and HSN `22011010`. Explicit GST and cess zero and HSN `12345678` survived reopen; clearing Mango Juice HSN restored `22029920` while retaining cess 1.25%. |
| Manager boundary | No private product data and no edits. | Manager filter, open, add and save were denied; denied writes left the entire fixture unchanged. |

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l09_01` (11 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (216 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L09-01](PHASE1_CASES.md#L234), [brand filter](../ALM_Business_Manager.html#L7515), [pricing events](../ALM_Business_Manager.html#L7685), [duplicate, defaults and Save](../ALM_Business_Manager.html#L7788), and [GST defaults](../ALM_Business_Manager.html#L4872). Evidence: [entry and reopen tests](../phase2-local/tests/l09_product_entry.rs) and [fixture invariants](../phase2-local/src/confirmation/catalog/product_entry/tests.rs). The frozen HTML was not executed. This covers exact minor-unit synthetic pricing, not general rounding or rendered behavior. OPEN-009, `BillDate`, and both paste-mismatch thresholds are unchanged; rendered, hosted, device, parity, and acceptance gates remain open.

### Supplier price editors and comparison

**P2-SUPPLIER-PRICES / L09-02 and L09-03 (development, PASS):** Offline Rust fixture at `adeb7cd5f0be740af13662654b846e9b3bfce309`, using `Synthetic Orange`. Grove Supply's quote of ₹10.00 was seeded through the existing receipt path. Product and Comparison Editor supplier creation were exercised on independent fixtures.

| Check | Expected and observed |
| --- | --- |
| Comparison before and after a direct quote edit | Grove Supply at ₹10.00 was initially highlighted over Market Supply at ₹12.50. After changing Market Supply to ₹8.75 and reopening, only Market Supply was highlighted. Unquoted Supply stayed blank and unhighlighted. |
| Add through Product Entry | `Orchard Supply` was saved as a supplier and appeared as a blank comparison column immediately. Its ₹12.50 draft quote remained unsaved through a rejected Product Save, then appeared in both reopened editors after a valid Product Save. |
| Add through Comparison | `Market Supply` was saved as a supplier and appeared as a blank column, then retained its quote across comparison reopen and Product Entry reopen. |
| Quote-only effects and role gate | The existing sale (invoice 1, 3 units, ₹60.00 total), stock of 9, and existing PO (5 ordered, dated receipt of 2 at ₹10.00) were unchanged. Average cost stayed ₹8.33 and last buy stayed ₹10.00. Manager access to both editors, supplier creation, and quote writes was denied; saved comparison and directory were unchanged. |

A stored −₹5.00 quote was not eligible for lowest price. Typed blank and zero cleared quotes. The frozen Product Editor publishes draft quotes on Product Save, whereas the frozen comparison editor persists cell changes directly; both can add the supplier before its quote is saved.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l09_supplier_prices` (4 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (220 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L09-02/L09-03](PHASE1_CASES.md#L235), [Product Editor fields and Add Supplier](../ALM_Business_Manager.html#L7725), [Product Editor Save](../ALM_Business_Manager.html#L7782), [Comparison Editor, columns and highlighting](../ALM_Business_Manager.html#L7835), and [Suppliers entry point](../ALM_Business_Manager.html#L10362). Evidence: [cross-editor tests](../phase2-local/tests/l09_supplier_prices.rs). The frozen HTML was not executed. OPEN-009, `BillDate`, and both paste-mismatch thresholds are unchanged. Product rename, deletion with historical links, and all acceptance gates remain open.

### Quoted supplier deletion on a disposable copy

**P2-QUOTED-SUPPLIER-DELETE / L09-03 (development, PASS):** Offline Rust fixture at `371152ad077b81ceef75c4fd9e462aa9d86fe222`. `Synthetic Quoted Supply` had a saved ₹8.75 quote for `Synthetic Orange` and an order dated `2025-01-02`, completed by a dated receipt of 3 cases at ₹13.00 on `2025-01-03`. `Synthetic Control Supply` was an unrelated, unquoted contact. Only the disposable directory and explicit column list modeled deletion; the frozen HTML was not executed and no operational deletion path was added.

| Check | Before confirmation | Observed after Owner confirmation |
| --- | --- | --- |
| Supplier directory | Control and quoted supplier contacts | Only the unchanged control contact remained. |
| Stored product quote | ₹8.75 under the quoted supplier's exact name | Same stored quote and name. |
| Reopened comparison | Control column blank, quoted supplier column ₹8.75 | Retained supplier appeared once as an explicit column, with the same ₹8.75 price and highlight. The control column stayed blank. Both full and selected-product comparisons agreed. |
| Purchase history and stock | Completed PO linked to the quoted supplier, dated receipt for 3 at ₹13.00, stock 13 | PO identity and supplier link, dated receipt, and stock 13 were unchanged. |

The disposable prompt matched the source title and the warning that purchase history and buy rates stay visible. Opening or declining left the copy unchanged. Manager requests to open or confirm deletion and to read the directory or quotes were denied without data disclosure or mutation.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l09_03_supplier_delete` (4 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (224 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L09-03](PHASE1_CASES.md#L259), [delete confirmation and quote-column retention](../ALM_Business_Manager.html#L10466), and [comparison column order](../ALM_Business_Manager.html#L7941). Evidence: [disposable supplier tests](../phase2-local/src/confirmation/purchase_orders/supplier_prices/legacy_delete.rs). OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds were unchanged. Product rename, product deletion with historical links, and all acceptance gates remain open.

### Product rename with historical links

**P2-PRODUCT-RENAME / L09-04 (development, PASS):** Offline Rust fixture at `9caea0077abc14ed2bf08fcd177ecac559b48cbe`. Owner Save renamed product `9` from `Synthetic Peach Soda` to `Synthetic Peach Fizz`. As expected, exact catalog lookup changed from old name → `9`, new name → no match to old name → no match, new name → `9`. Separately, posted invoice `1` retained its stored `Synthetic Peach Soda` label and product `9`, quantity 2, total ₹10.00 and due ₹8.00. The saved PO line retained the old label and product `9`, ordered quantity 5, and its dated receipt of 4 at ₹3.00 on `2025-02-02`. On-hand stayed at 3, FIFO lot balances stayed `[0, 3]`, and allocations were unchanged. Replay returned the original receipt without mutation; a new sale used the new label. Manager denial left the entire fixture unchanged.

**Disposable source model, not an observed legacy run:** Each independent copy renamed `Orange 250ml` to `Orange Glass 250ml`; the stock pairs below are `(opening, fridge)`.

| Legacy stock case | Expected and observed key changes | Expected and observed dependent names |
| --- | --- | --- |
| Destination absent | Old `(17, 4)` was rekeyed to the new name with the same `(101, 7, legacy)` stamp. | Matching Godown and name-only crate names changed; the PID-linked crate component kept the old label and `p9`. |
| Destination occupied | New `(3, 1)` and its `(100, 5, destination)` stamp stayed; old `(17, 4)` was dropped, not merged. | Matching Godown and name-only crate names changed; the PID-linked component stayed unchanged. |
| Exact old-name twin | The twin retained the old name; the cascade left the old key and all dependents unchanged. | Godown and both crate components kept the old label. The primary product still saved under the new name. |

In every modeled case, the primary stamp `(_m, _v, _d)` changed from `(92, 4, catalog)` to `(200, 5, editor)`. Existing ID-keyed stock `(42, 6)` and its stamp were unchanged. Godown, crate, posted bill and PO metadata were not restamped. The modeled stock delta with cursor `100` included the rekeyed row in the empty-destination case, no stock row in the occupied case, and the unchanged old row in the twin case. No deletion marker was emitted. The rekey or removal does not establish a stock transfer or hosted sync behavior.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l09_04` (7 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (231 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy and offline build passed; editor diagnostics timed out.

Source trace: [L09-04](PHASE1_CASES.md#L362), [rename cascade](../ALM_Business_Manager.html#L735), [product Save and stamps](../ALM_Business_Manager.html#L7814), and [stock delta filter](../ALM_Business_Manager.html#L9486). Evidence: [operational history checks](../phase2-local/src/confirmation/l09_04_operational.rs) and [disposable source model](../phase2-local/tests/l09_04_legacy_rename.rs). The frozen HTML was not executed. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds were unchanged. Product deletion, hosted sync, device checks, and all acceptance gates remain open.

### Product deletion with historical links on a disposable copy

**P2-PRODUCT-DELETE / L09-02 and L09-03 (development, PASS):** Offline test-only source model at `d47ce919d08ff162f1018a32f3b05a2a5a9d63a5`. The synthetic catalog contained `p9` (`Synthetic Orange 250ml`) and unrelated control `p10` (`Synthetic Lime 250ml`). Declining as Owner and attempting confirmation as Manager left the whole copy unchanged. The Manager check is local fixture policy, not a claim about the frozen dialog.

| Check | Before | Expected and observed after Owner confirmation |
| --- | --- | --- |
| Catalog and delete marker | `p9` and `p10` resolve; no marker. | Only `p9` was removed. One `products:p9` marker was recorded; `p10` still resolved unchanged. With no exact-name replacement, both linked and name-only bill and PO lookups failed. |
| Stored linked bill | `p9`, `Synthetic Orange 250ml`, quantity 3, MRP 25, rate 20, amount 60, frozen cost-at-sale field 11 (synthetic money units). | All stored fields unchanged. |
| Stored linked PO and receipt | `p9`, same label, 12 ordered and 5 received, line rate 13; receipt `2025-01-02`, quantity 5, rate 14 (synthetic money units). | Line identity, text, quantities, rate and dated receipt unchanged. |
| Stored stock | `p9` opening/fridge `42/6`; `p10` opening/fridge `17/4`. | Both stock keys and values unchanged. No stock was moved. |

Linked history still aggregated under `p9` (3 sold, 5 received). The name-only controls (2 sold, 2 received) aggregated under `n:Synthetic Orange 250ml` without an exact-name master. On a separate copy with exact-name product `p8`, both line lookups resolved to `p8` after deletion, but only name-only history aggregated there. Linked IDs and the `p9` stock entry did not move to `p8`.

- Focused: `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l09_legacy_product_delete` (4 passed, 0 failed).
- Full: `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (235 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [historical references after deletion](PHASE1_CASES.md#historical-references-after-deletion), [product delete confirmation](../ALM_Business_Manager.html#L7769), [catalog lookups](../ALM_Business_Manager.html#L950), [record removal and tombstone](../ALM_Business_Manager.html#L974), [sale quantity keys](../ALM_Business_Manager.html#L1040), and [PO lot keys](../ALM_Business_Manager.html#L1198). Evidence: [disposable product deletion tests](../phase2-local/tests/l09_legacy_product_delete.rs). No operational deletion path was added and the frozen HTML was not executed. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged. Hosted, device, parity, and acceptance gates remain open.

### Mixed-unit crate template checkout

**P2-CRATE-TEMPLATE / L10-01 template portion (development, PASS):** Offline Rust fixture at `f246f04f025a004cc6681307cda9d7fb2755e8b5`. The template copied two distinct products into the existing checkout path.

| Check | Expected and observed |
| --- | --- |
| Suggestion and entered rate | 6 Piece at ₹11 MRP plus 3 Case at ₹73 sell gave a ₹285 suggestion. The saved and copied price was ₹250, distinct from both the suggestion and the ad hoc crate rate of ₹321. |
| Posted bill | One crate row at ₹250 each, quantity 2, total ₹500. The copied component order and quantities were 6 Piece then 3 Case per crate. |
| Stock and frozen FIFO | The Piece product had 4 pieces per pack; 12 pieces took 3 packs, reducing stock from 6 to 3. The Case product took 6 cases, reducing stock from 9 to 3. FIFO froze ₹54 and ₹150 respectively, for ₹204 total; both products' remaining lot balances were `[0, 3]`. |
| Template edit and deletion | A newly prepared draft loaded the edited order of 1 Case then 4 Piece and the edited ₹95 price. After editing and deleting the template, the original sale reopened with identical row contents, price, quantities, receipt, and frozen allocations. Stock and ledger were unchanged. |

The copied row survived SQLite draft reopen and pending confirmation replay; replay returned the original receipt without another stock or ledger effect. Manager template requests were denied and left the fixture and draft unchanged.

- Focused: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l10_01` (2 passed, 0 failed).
- Full: `cargo test --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (239 passed, 0 failed, 2 reported ignored by the top-level harness). Formatting, offline Clippy, and offline build passed; editor diagnostics timed out.

Source trace: [L10-01](PHASE1_CASES.md#L236), [template suggestion, edit and delete](../ALM_Business_Manager.html#L7967), [crate builder](../ALM_Business_Manager.html#L10124), [packet expansion](../ALM_Business_Manager.html#L1039), and [bill snapshot and FIFO](../ALM_Business_Manager.html#L4039). Evidence: [template lifecycle and checkout tests](../phase2-local/src/confirmation/tests/restart/crate_template.rs). Template storage is in-memory; only copied rows and pending approvals were exercised through SQLite. The frozen HTML was not executed. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds were unchanged. Repeated-product valuation, fractional rounding, hosted and device checks, parity, and acceptance gates remain open.

### Owner Stock Lots and shortage valuation

**P2-STOCK-LOTS / L11-01 (development, PASS):** Local in-memory Rust fixture on macOS at `aa8cb6a942d36a9b8bdd8a4f87946950161deb4f`. Before the run, expected rows were calculated from the receipt quantities and rates, consuming the oldest lot and one packet from the next in each four-packet sale. The [fixture observations](../phase2-local/src/confirmation/catalog/l11_01.rs) matched at all stages. Rows below are in displayed projection order, as `receipt day: packets left × unit cost`; money is in minor units and receipt dates are in February 2025.

| Receipt entry order | Before sale: expected = observed | After sale: expected = observed | After cancellation: expected = observed |
| --- | --- | --- | --- |
| Feb 17, then backdated Feb 4 | `4: 3 × 110; 17: 5 × 230` → 8 on hand, value 1,480 | `17: 4 × 230` → 4 on hand, value 920; frozen sale cost 560 | Original rows, 8 on hand, value 1,480 |
| Feb 8, rate 110 then 230 | `8: 3 × 110; 8: 3 × 230` → 6 on hand, value 1,020 | `8: 2 × 230` → 2 on hand, value 460; frozen sale cost 560 | Original rows, 6 on hand, value 1,020 |
| Feb 8, rate 230 then 110 | `8: 3 × 230; 8: 3 × 110` → 6 on hand, value 1,020 | `8: 2 × 110` → 2 on hand, value 220; frozen sale cost 800 | Original rows, 6 on hand, value 1,020 |

There was no intervening stock movement between the sale and cancellation. Whole-fixture equality held around every open. Manager got `AccessDenied` with no rows or costs for known and unknown products; Owner got `ProductNotFound` for the unknown product. Both multiplication and total overflow returned `Overflow` with no state change. An undated opening layer of 2 packets with unknown cost plus 1 receipt packet at 110 returned 3 on hand and unknown total, not a fabricated rate. Empty stock returned no rows and zero value.

**P2-STOCK-LOTS-SHORT / L11-01 (development, PASS on the same revision):** The [Node fixture](../phase2-local/tests/l11_01_shortage.cjs) executed only the extracted, hash-checked [frozen `fifoCostOf` helper](../ALM_Business_Manager.html#L1252) against fresh disposable in-memory synthetic copies, with synthetic dependencies. No browser or application boot ran. With 8 units requested, the expected and observed shortage entries all had `short: true`:

| Fallback condition | Shortfall quantity × rate | Total cost | Unit cost |
| --- | --- | --- | --- |
| Nonzero buy rate takes priority over the last lot | 4 × 31 | 162 | 20.25 |
| Zero buy rate uses the last lot | 4 × 11 | 82 | 10.25 |
| Missing buy rate uses the last lot even when it is exhausted | 8 × 11 | 88 | 11 |
| No buy rate or lot | 8 × 0 | 0 | 0 |

Separately, the [local posting regression](../phase2-local/tests/l11_01_shortage.rs) expected and observed `InsufficientStock` for 4 units against 3 on hand. Stock stayed at 3; sales ledger, received ledger, customer due and posted request count stayed at 0. There was no posted sale and the draft was unchanged. Correcting the same draft to 3 units and reusing request `21` issued invoice `1`, with total 300, received 125, due 175 and stock 0. The helper is not used to authorize or post a sale.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l11_01 -- --nocapture` (7 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (246 passed, 0 failed, 2 ignored).
- `NODE_OPTIONS= node --test /Users/apple/ALM/phase2-local/tests/l11_01_shortage.cjs` (4 passed, 0 failed).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [L11-01](PHASE1_CASES.md#L237), [equal-date construction order](PHASE1_CASES.md#equal-date-lot-order), and [legacy Stock Lots dialog](../ALM_Business_Manager.html#L1339). The local view is a typed projection, not a native dialog; it does not reproduce the legacy source or original-quantity columns, mixed historical purchase/PO import ordering, or fractional display rounding. The legacy walkthrough remains **NOT RUN**. No real records, credentials, hosted services or target devices were used. OPEN-009 remains OWNER-BLOCKED; `BillDate`, both paste-mismatch thresholds, and all phase and acceptance gates are unchanged.

### Owner physical stock counts

**P2-PHYSICAL-COUNT / L11-02 (development, PASS):** [Local in-memory Rust tests](../phase2-local/tests/l11_02.rs) on macOS at `3f71adc6b953f945079ad6884dfb5d1e9795374e`. Each case began with independent synthetic stock of 7 billing packets (FIFO layers of 3 at 80 and 4 at 120 minor units), a separate fridge display of 11, and empty adjustment history. Expected deltas were calculated as counted minus billing stock, without the fridge count.

| Submitted count | Billing stock, expected = observed | Fridge display, expected = observed | Adjustment history, expected = observed |
| --- | --- | --- | --- |
| Above: 10 | 10 | 11 | One movement dated 2025-02-12: 7 to 10, delta +3; Count correction and trimmed note `recount at close` |
| Below: 3 | 3 | 11 | One movement dated 2025-02-12: 7 to 3, delta -4; blank note omitted |
| Equal: 7, with and without a fridge edit | 7 in both cases | 13 after edit; otherwise 11 | No movement; FIFO layers unchanged |
| Invalid count, with proposed fridge 12 | 7 unchanged | 11 unchanged | Rejected; no movement or FIFO change |

Invalid controls covered blank, non-finite, negative, fractional, overflowing, and nonnumeric input in each field. Explicit endpoints 0 and 4,294,967,295 produced signed deltas -7 and +4,294,967,288. The increase appended 3 packets at unknown cost; after the decrease, only 3 packets at 120 remained, with FIFO value 360 minor units. A sale demanding 8 with 7 billing packets and 11 displayed in the fridge returned `InsufficientStock`, with no posting or ledger change. Manager reads and submissions returned `AccessDenied` before lookup or validation and left stock, fridge, and history unchanged. Only a nonzero correction made sale cancellation undo stale; equal, fridge-only, and invalid inputs did not. The submission-time control used current stock of 6 rather than the previously displayed 7, recording 6 to 7, delta +1.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l11_02 -- --nocapture` (9 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (255 passed, 0 failed, 2 ignored).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [L11-02](PHASE1_CASES.md#L238), [frozen count handler](../ALM_Business_Manager.html#L8184), and [billing stock and fridge projection](../ALM_Business_Manager.html#L1129). The frozen handler rejects blank or non-finite count text, rounds the delta to hundredths against modal-open stock, and records only nonzero deltas. It saves the fridge separately. The fixture accepts whole nonnegative packets within its typed range, validates a supplied fridge count, and uses submission-time stock. Its unknown-cost adjustment layer is not a receipt, a transfer, or a claim of legacy FIFO equivalence. The legacy walkthrough remains **NOT RUN**. Hosted, target-device, phase, and acceptance gates remain open. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged.

### Manual Godown count isolation

**P2-MANUAL-GODOWN / L12-01 (development, PASS):** [Local in-memory Rust fixture](../phase2-local/src/confirmation/tests/l12_01.rs) on macOS at `d4fbce40359585913ca3cb2be8080fe287982485`, with one synthetic product. Expected billing quantities were calculated from dated receipts and a posted sale before the edit. The Owner edited the same manual row using different case and surrounding whitespace. Reopening it returned the new count and preserved the `back rack` note.

| Reopened view | Before edit, expected = observed | After edit, expected = observed |
| --- | --- | --- |
| Manual Godown | 3 cases | 8 cases |
| Billing stock | 7 packets | 7 packets |
| Fridge display | 11 packets | 11 packets |
| FIFO lots (money in minor units) | Feb 10: 3 at 80 (value 240); Feb 11: 4 at 120 (value 480); total 720; posted sale cost 160 | Identical dates, quantities, costs, and values |

The [test-only dated register](../phase2-local/src/confirmation/tests/l12_01/dated_register.rs) was recomputed from billing records on both sides of the edit. Each below is in packets; expected rows matched both observations.

| Date | Opening | Received | Dispatched | Closing |
| --- | ---: | ---: | ---: | ---: |
| 2025-02-10 | 0 | 5 | 0 | 5 |
| 2025-02-11 | 5 | 4 | 2 | 7 |
| 2025-02-12 | 7 | 0 | 0 | 7 |

Whole-fixture equality with only the expected manual row changed confirmed that the edit created no receipt, dispatch, adjustment, or transfer. Manager read and save attempts returned `AccessDenied` before validation; each left the entire fixture unchanged. The Owner validation test also covered atomic rejection and saving a manual-only item without a billing product link.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l12_01 -- --nocapture` (3 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (258 passed, 0 failed, 2 ignored).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [L12-01](PHASE1_CASES.md#L239), [manual storage list and save handler](../ALM_Business_Manager.html#L10950), and [billing movement computation](../ALM_Business_Manager.html#L10850). Whole-case input is a synthetic fixture restriction, not legacy fractional-input parity. The comparison does not implement L12-02 or resolve undated movement attribution or production location boundaries. The legacy walkthrough remains **NOT RUN**; hosted, device, phase, and acceptance gates remain open. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged.

### Owner daily movement register

**P2-MOVEMENT-REGISTER / L12-02 (development, PASS):** [Local in-memory Rust fixture](../phase2-local/src/confirmation/tests/l12_02.rs) on macOS at `7c3ff1d79f8543e26f085f51da243cc295d27815`. Each row was independently calculated from 16 seeded billing packets, dated PO receipts entered out of date order, the posted sale, and signed physical adjustments. Fridge 13 packets and manual Godown 31 cases did not enter the calculation. Values below are packets; expectations matched observations. A dash represents a zero display quantity; display dispatch is shown with a minus sign.

| Date | Sale state | Opening | PO receipts | Sale dispatch | Net adjustment | Display received | Display dispatched | Closing |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2025-02-08 | Active | 16 | 0 | 0 | 0 | — | — | 16 |
| 2025-02-10 | Active | 16 | 5 | 0 | +2 | +7 | — | 23 |
| 2025-02-11 | Active | 23 | 4 | 7 | -3 | +4 | -10 | 17 |
| 2025-02-12 | Active | 17 | 0 | 0 | 0 | — | — | 17 |
| 2025-02-25 | Active | 17 | 0 | 0 | 0 | — | — | 17 |
| 2025-02-11 | Cancelled | 23 | 4 | 0 | -3 | +4 | -3 | 24 |
| 2025-02-12 | Cancelled | 24 | 0 | 0 | 0 | — | — | 24 |

Cancellation removed the 7-packet dispatch on its original bill date and changed the next opening without adding a return. Opening left the entire fixture unchanged; Manager received `AccessDenied`, not rows. The focused suite also checked idle-row omission for offsetting adjustments, overflow, and frozen dispatch quantities after bill edit, checkout unit conversion, and crate expansion.

[PO key controls](../phase2-local/src/confirmation/tests/l12_02/purchase_receipts.rs) retain the frozen register distinction between a name-only line and a present stale ID. Expected and observed name-only rows `(opening, received, closing)` on Feb 10, 11, and 12 were `(10, 3, 13)`, `(13, 5, 18)`, and `(18, 0, 18)` after the current name matched. A stale stored ID was not rekeyed onto the name match: the matched product's Feb 11 and 12 rows were both `(10, 0, 10)`. Local on-hand ended at 15 in both controls. This disagreement is recorded, not resolved as a production attribution policy.

**P2-MOVEMENT-REMAINDER / L12-02 (development, PASS on the same revision):** The [disposable Node fixture](../phase2-local/tests/l12_02_remainder.cjs) executed only the hash-checked frozen helpers against fresh synthetic copies. No operational Rust fallback was enabled. Cumulative received was 5, with 2 supported by a dated Feb 12 log and 3 attributed to the Feb 10 PO date by the source rule. The PO date is **not** evidence of a historical receipt date. Expected and observed rows:

| Selected date | Opening | Received | Dispatched | Closing |
| --- | ---: | ---: | ---: | ---: |
| 2025-02-09 | 0 | 0 | 0 | 0 |
| 2025-02-10 (PO-date fallback) | 0 | 3 | 0 | 3 |
| 2025-02-12 (dated log) | 3 | 2 | 0 | 5 |
| 2025-02-13 | 5 | 0 | 0 | 5 |

Neither quantity was counted twice. The fully logged control received all 5 on Feb 12 and none on the PO date. An undated log put 2 into opening and left 3 for the PO date; without a PO date the remainder of 3 went into opening and the dated receipt of 2 remained on Feb 12. All synthetic inputs were unchanged by the helper reads.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l12_02 -- --nocapture` (8 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (266 passed, 0 failed, 2 ignored).
- `NODE_OPTIONS= node --test /Users/apple/ALM/phase2-local/tests/l12_02_remainder.cjs` (4 passed, 0 failed).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [L12-02](PHASE1_CASES.md#L240), [frozen register buckets](../ALM_Business_Manager.html#L10850), [receipt remainder](../ALM_Business_Manager.html#L10866), and [row calculation](../ALM_Business_Manager.html#L11188). This is a typed local projection, not a verified legacy or installed-app display. The legacy walkthrough remains **NOT RUN**. Historical date attribution, production location boundaries, hosted and device checks, and all acceptance gates remain open. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged.

### Owner Reorder Planner and Copy List

**P2-REORDER / L13-01 (development, PASS):** [Local synthetic Rust fixture](../phase2-local/src/confirmation/catalog/reorder/l13_01.rs) on macOS at `1ba36d115b50c326ad388ab71fc13e227af4da81`. The expected and observed rows below are in ascending billing on-hand order. The suggested quantity is `max(ceil(3 × reorder level − on-hand), 1)`. Rate and raw estimate are in minor units; display estimates round to rupees.

| Item | On hand / reorder | Suggested packets | Rate source / rate | Raw estimate | Display |
| --- | --- | ---: | --- | ---: | ---: |
| Synthetic Zero | 0 / 0 | 1 | Buy fallback / 151 | 151 | ₹2 |
| Synthetic Lime & Soda | 2 / 5 | 13 | Synthetic Orchard / 835 | 10,855 | ₹109 |
| Synthetic Tied Stock | 2 / 123,458 | 370,372 | Buy fallback / 101 | 37,407,572 | ₹3,74,076 |
| Synthetic Equal | 5 / 5 | 10 | Buy fallback / 2,350 | 23,500 | ₹235 |

Synthetic Above (6 on hand, threshold 5) was excluded. The two equal-stock rows retained insertion order. A lower quote outside the active comparison columns did not determine the minimum; among eligible positive quotes, the minimum beat the higher quote, and stored quote order broke the tie. Zero and negative quotes did not replace the buy-rate fallback. The [buy-rate controls](../phase2-local/src/confirmation/catalog/reorder/l13_01/buy_rate.rs) checked fallback after clearing the positive receipt's quote, explicit manual Buy edits, and a later receipt. At 12 suggested packets the current receipt rate of 1,235 yielded 14,820, and the explicit manual rate of 950 yielded 11,400. The later receipt at 1,475 yielded 16,225 for 11 packets. Receiving preserved the sell rate and refreshed the product margin.

Exact expected and observed Copy List payloads, escaped to show trailing newlines. Each Owner copy called the inert sink once; the nonempty lines matched the planner's order and quantities. The empty planner returned no rows, but copying still emitted its header.

```text
Nonempty: "*ALM Reorder List* (09-Feb-2024)\n\nSynthetic Zero — 1 pkt\nSynthetic Lime & Soda — 13 pkt (Synthetic Orchard ₹8.35)\nSynthetic Tied Stock — 3,70,372 pkt\nSynthetic Equal — 10 pkt\n"
Empty:    "*ALM Reorder List* (09-Feb-2024)\n\n"
```

[New Purchase Order](../phase2-local/src/confirmation/purchase_orders/fresh_form/tests.rs) returned a detached draft dated 2025-03-14, with no supplier, an empty note, and one blank item, quantity and rate. The expected previews `PO-001` with an empty book and `PO-002` with an existing order matched observation; opening did not reserve the number or import suggestions. Fixture equality confirmed that opening, copying, and starting the draft did not create a saved PO, receive stock, or change quotes. Manager requests were denied with no price data and zero sink calls.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l13_01 -- --nocapture` (15 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (281 passed, 0 failed, 2 ignored).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [L13-01](PHASE1_CASES.md#L241), [Reorder projection, `suggestQty` and Copy List](../ALM_Business_Manager.html#L8308), [fresh PO defaults](../ALM_Business_Manager.html#L6521), and [positive receipt buy-rate update](../ALM_Business_Manager.html#L1013). These are local development results for whole-packet fixtures; the real clipboard and legacy walkthrough were **NOT RUN**. Hosted, device, parity, and acceptance gates remain open. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged.

### Order Planner checkout and explicit PO Save

**P2-ORDER-PLANNER / L13-02 (development, PASS for scoped whole-packet flow):** [Local synthetic Rust tests](../phase2-local/tests/l13_02_order_planner.rs) at `abc5459f60b633e0009c0b977d7ed9fb4dccd835` on macOS. The frozen `orderRate` handler selects the minimum positive quote from live supplier columns, or the buy rate with no supplier attribution if none qualifies. The PO supplier is inferred from the whole cart; editing the supplier in the detached PO form does not reprice the captured lines.

| Main case, amounts in minor units | Expected and observed cart, checkout draft, and saved PO |
| --- | --- |
| Product 1, Synthetic Lime | Supplier A quote 825 beat B quote 1,100; 3 packets × 825 = 2,475 at all stages. |
| Product 2, Synthetic Soda | A's quote was -100 and B's absent, so no eligible quote; 4 packets × buy rate 1,325 = 5,300 at all stages. |
| Supplier and total | Cart attributed Lime to A and had no attribution for Soda. Checkout prefilled A. Owner selected B on the detached draft and explicitly saved it under B; total stayed 7,775 throughout. |

The draft dated 2024-02-09 saved nothing on checkout. Explicit Save created one Pending PO (`PO-001`) with 3 and 4 packets remaining and no receipt entries, then cleared the saved lines from the cart. Billing stock stayed at 2 and 4; FIFO lots, buy rates, and quotes were unchanged. Closing without saving preserved the cart and order book. Manager plan, checkout, and Save attempts returned `AccessDenied` with no price data and left the entire fixture and cart unchanged.

[Controls](../phase2-local/tests/l13_02_order_planner/controls.rs): When only B quoted Soda, checkout inferred B and kept its rate of 975, not the buy rate, when the Owner saved under A; 4 × 975 = 3,900. With both positive lines attributed to different suppliers, checkout retained both lines and the 6,375 total but left supplier blank; Save returned `MissingSupplier` without changes. Setting Soda to zero omitted it from the draft but still prevented supplier inference; removing it restored A and the Lime-only total of 2,475. Successful Save retained cart entries omitted from the saved PO.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml l13_02 -- --nocapture` (8 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (289 passed, 0 failed, 2 ignored).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [L13-02](PHASE1_CASES.md#L242), [planner rate](../ALM_Business_Manager.html#L10523), [checkout](../ALM_Business_Manager.html#L10546), and [explicit PO Save](../ALM_Business_Manager.html#L6713). Fractional quantities and group Add all remain outside this implementation; no permanent legacy departure is approved. The frozen HTML was unchanged and the legacy walkthrough was **NOT RUN**. Hosted, device, parity, and acceptance gates remain open. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged.

### Order Planner Group Add All and Copy Plan

**P2-ORDER-PLAN-ACTIONS / L13-02 group action and L13-03 (development, PASS):** Synthetic local Rust fixture on macOS at `05ad1101403d7fdda78fc28c71e8639d97b2b811`. [Group Add All](../phase2-local/tests/l13_02_group_add_all.rs) received a supplied list of visible members. Expected and observed cart order was Existing (17 packets, unchanged), First (8 suggested packets), Visible High (9 packets at 475 paise from Group Fixture Supplier), and Last (6 packets). The supplied above-threshold member was included; the omitted hidden member and unknown ID were not. Repeating the full action left the cart identical. Manager denial did not change the cart, quotes, stock, or order book.

[Copy Plan](../phase2-local/src/confirmation/purchase_orders/order_planner/copy/tests.rs) emitted the exact expected payloads below. The nonempty cart kept the zero line and used its captured supplier rates; the buy-rate fallback had no supplier suffix. Its two nonzero line amounts of 149 paise each sum to 298 paise, displayed as ₹3 rather than the ₹2 sum of individually rounded lines. The empty cart read current catalog rows at or below threshold, independently of a restricted visible subset containing only Synthetic Lime & Soda. It excluded the above-threshold item and emitted no total. Backslash escapes below show the actual newline placement.

```text
Cart: "*ALM Order Plan* (09-Feb-2024)\n\nSynthetic Lime & Soda — 1 pkt (Synthetic Orchard ₹1.49)\nSynthetic Above — 0 pkt (Synthetic Orchard ₹1,23,456.78)\nSynthetic Equal — 1 pkt\n\nTotal ₹3"
Empty cart: "*ALM Order Plan* (09-Feb-2024)\n\nSynthetic Equal — 10 pkt\nSynthetic Lime & Soda — 13 pkt (Synthetic Orchard ₹8.45)\nSynthetic New Low — 1,23,456 pkt\n"
Rejected, no low rows: "*ALM Order Plan* (09-Feb-2024)\n\n"
Numeric keys: "*ALM Order Plan* (09-Feb-2024)\n\n0 — 1 pkt\n2 — 1 pkt\n10 — 1 pkt\n4294967294 — 1 pkt\nZed — 1 pkt\n4294967295 — 1 pkt\n01 — 1 pkt\n+1 — 1 pkt\n4294967296 — 1 pkt\nAlpha — 1 pkt\n\nTotal ₹10"
```

Expected and observed feedback: `Order plan copied ✓` after one accepted write, `Copy failed` after one rejected write, and `Copy not available in this browser` when no writer was supplied. Manager received `AccessDenied`, no price data, and zero writer calls. Copy left the complete fixture and plan unchanged; neither action saved a PO, received stock, or changed quotes. The display-only Node arithmetic control `50 * 0.29` yielded `14.499999999999998`, which rounds to ₹14 in the frozen calculation; the Rust payload matched, without changing exact cart arithmetic. Additional tests cover numeric key order, signed half ties, selected large values, and overflow without a partial write; they do not establish exhaustive numeric parity.

Commands run from `/Users/apple/ALM` on the recorded revision:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l13_02_group_add_all -- --nocapture` (2 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l13_03 -- --nocapture` (11 passed, 0 failed).
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (302 passed, 0 failed, 2 ignored).
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check`, `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings`, and `cargo build --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml` passed. Editor diagnostics timed out.

Source trace: [group preservation](PHASE1_CASES.md#L622), [Copy Plan cases](PHASE1_CASES.md#L627), [frozen Group Add All handler](../ALM_Business_Manager.html#L10721), and [frozen Copy Plan handler](../ALM_Business_Manager.html#L10821). Installed UI group selection, fractional-quantity parity, actual clipboard behavior, the legacy walkthrough, and all acceptance gates remain open. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds are unchanged.

### Local terminal provisional-draft demo

**DEV-DRAFT-DEMO / R-6 (development, PASS):** [Terminal launcher](../phase2-local/src/bin/alm-draft-demo.rs) and [two-process test](../phase2-local/tests/draft_demo.rs) at `3292b202f6d217b4812f8ea5ece1423fc0d9117a`, on the development Mac. The Owner approved this synthetic demo only. It uses the existing Rust `Role::Manager` session and SQLite draft store, not a real login or an Owner confirmation review. It exposes no posting, invoice, payment, stock reservation, or goods-release action.

**Owner replay:** Use Cargo and `sqlite3` on `PATH`. In the same terminal, run the setup once to make a fresh, unsynced directory under the ignored local build directory. Never point the demo at a real or shared database; use one demo process at a time.

```sh
cd /Users/apple/ALM && mkdir -p /Users/apple/ALM/phase2-local/target && db_dir=$(mktemp -d /Users/apple/ALM/phase2-local/target/alm-demo.XXXXXX)
```

Run this launcher for both sessions, keeping the same `db_dir`:

```sh
cd /Users/apple/ALM && cargo run --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --bin alm-draft-demo -- --db "$db_dir/drafts.sqlite"
```

1. Enter `new`, `Synthetic Customer`, `1` (Synthetic Lime), `3`, `review`, `save`, and `quit`, one entry per line. Note the saved draft ID.
2. Run the same launcher again. Enter `open`, the saved draft ID (`1` in a fresh database), `review`, and `quit`.

**Expected and observed:** The reopened draft retained its ID, customer, item, and quantity. `SAVED` indicates SQLite persistence only; both reviews showed `PROVISIONAL — NOT POSTED`. Selected transcript from the actual launcher replay (paths and repeated prompts omitted):

```text
Launch 1
ALM synthetic Manager demo — local drafts only; not authenticated.
PROVISIONAL — NOT POSTED
Draft ID: 1
State: UNSAVED
Customer: Synthetic Customer
Item: Synthetic Lime | Quantity: 3
Saved draft 1: PROVISIONAL — NOT POSTED.

Launch 2
ALM synthetic Manager demo — local drafts only; not authenticated.
Opened draft 1: SAVED.
PROVISIONAL — NOT POSTED
Draft ID: 1
State: SAVED
Customer: Synthetic Customer
Item: Synthetic Lime | Quantity: 3
```

The automated restart assertion checked distinct CLI process IDs. An attempted `post` was rejected as an unknown command. A read-only SQLite check of the launcher replay found 1 provisional draft and 0 pending owner confirmations. No real records were used.

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test draft_demo -- --nocapture`: 2 passed, 0 failed.
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`: 305 passed, 0 failed, 2 ignored.
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check` and `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --bin alm-draft-demo --test draft_demo -- -D warnings` passed. The launcher built and ran offline in both sessions. Editor diagnostics timed out.

Owner testing is pending. This is terminal development evidence, not visual parity, a verified legacy walkthrough, or phase acceptance. No hosted, device, migration, or production gate changed. OPEN-009 remains OWNER-BLOCKED; `BillDate` and both paste-mismatch thresholds remain unchanged.

### PC-002 milestone A: Draft to reviewed bill

| Item | Disposition and commit | Run ID |
| --- | --- | --- |
| D1 | Contract verified at `a7f9def` (PC-002 / DEC-022). Standing approval covers reversible synthetic local work; per-case approval and optional demo-feedback waits are no longer prerequisites. No feedback file was created or awaited. | `PC002-CONTRACT` (static) |
| D2 | Runnable local kickoff verified: shared pricing/GST `4f733ef`, Manager preview `2a624e4`, separate Owner simulation `1bdbfed`. | `A-MANAGER-REPLAY`, `A-OWNER-SIM` (executed development) |
| D3 | Consolidated checklist verified, not satisfied as acceptance. The approved plan, prior evidence, and blocked date work were unchanged by the milestone implementation at `1bdbfed`. | `PC002-CONTRACT` (static), `A-OFFLINE` (executed development) |

**PC002-CONTRACT:** `git apply --reverse --check /Users/apple/ALM/.bridge/plan/changes/PC-002.diff` confirmed the approved patch was present; `git diff --exit-code a7f9def HEAD -- /Users/apple/ALM/{CLAUDE.md,bridge.toml,docs,phase2-local/src/bill_date.rs,phase2-local/src/confirmation/purchase_orders/paste.rs}` passed before appending this entry. [OPEN.md](OPEN.md#consolidated-owner-checklist) retains the separate owner decisions and prerequisites. The replan's Done when checklist holds: routine stops are removed, milestone A has a runnable kickoff, and historical evidence, phase status, and acceptance criteria are intact. No owner replay or approval of the result is asserted.

**A-MANAGER-REPLAY (development, PASS; R-6, L03-02 and L06-01 calculation slices):** On the development Mac at `1bdbfed`, used the [DEV-DRAFT-DEMO replay commands](#local-terminal-provisional-draft-demo) with a fresh disposable SQLite database. Both launches used the same database. After reopening, `review` displayed the existing draft and the new preview. The fixed synthetic catalog uses an inclusive unit price of ₹118.00 at 18% intra-state GST. The independent expectation was 3 × ₹118.00 = ₹354.00; ₹354.00 ÷ 1.18 = ₹300.00 taxable; the ₹54.00 difference splits into ₹27.00 each. The observed second-launch transcript matched:

```text
Opened draft 1: SAVED.
PROVISIONAL — NOT POSTED
Draft ID: 1
State: SAVED
Customer: Synthetic Customer
Item: Synthetic Lime | Quantity: 3
Unit price (inclusive): ₹118.00 | Line total (inclusive): ₹354.00
Taxable: ₹300.00
CGST: ₹27.00
SGST: ₹27.00
Inclusive total: ₹354.00
```

The [two-process test](../phase2-local/tests/draft_demo.rs) confirmed distinct processes, unchanged SQLite logical contents and `data_version` across reopen/review, and 0 pending confirmations. The Manager output contained no cost or profit fields; `post` was rejected. The launcher has no invoice, payment, reservation, release, or posting path. The [shared GST calculation](../phase2-local/src/bill_math.rs) follows the inclusive-tax source rules for this exact fixture; this is not a legacy runtime or broader rounding comparison.

**A-OWNER-SIM (development, PASS; R-7 local test double):** The [separate test](../phase2-local/tests/owner_simulation.rs) used a detached copy of the same CLI draft shape reopened from its disposable SQLite file. The unit rate changed from 11,800 to 14,160 minor units. Stale confirmation and Manager confirmation were rejected; fresh review left stock at 7, with no sale or financial effects. Explicit Owner confirmation applied one simulated sale before the test dropped its reply. Expected and observed: stock fell to 4, FIFO value moved from 47,000 to 28,000, sales ledger became 42,480, received ledger 20,000, due 22,480. Identical retry returned the original simulated receipt without another effect. Conflicting reuse returned `RequestConflict`; the SQLite draft remained unchanged. No final invoice was issued by the launcher.

**A-OFFLINE (development):** Commands run from `/Users/apple/ALM` at `1bdbfed`:

- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test draft_demo --test owner_simulation -- --nocapture`: 3 passed, 0 failed.
- `cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet`: 313 passed, 0 failed, 2 ignored.
- `cargo fmt --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml -- --check` and `cargo clippy --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --all-targets -- -D warnings` passed. The launcher also built and ran offline; editor diagnostics timed out.

The contained legacy walkthrough, hosted integration, actual device/parity, accounting sign-off, migration, and cutover were not run and remain gated. Phase 1 remains open; no phase exit or acceptance is recorded. OPEN-009 remains OWNER-BLOCKED. Local milestone work may continue without optional owner feedback.

### Milestone B: Purchasing to stock

**B-PURCHASE-REPLAY (development, PASS):** [One local Rust replay](../phase2-local/tests/milestone_b_replay.rs), with its [purchasing checkpoints](../phase2-local/tests/milestone_b_replay/purchasing.rs), ran on the development Mac at `14fbc3a24dbc9b5b6ad1d0ed6c6fae39e1b29a51`. All quantities below are billing packets unless noted; amounts are minor units. A and B refer to the two synthetic products.

| Checkpoint, February 2025 | Expected = observed (A / B) | Case disposition |
| --- | --- | --- |
| Feb 10, plan and explicit PO Save | Winning quotes 100 / 180 beat 160 / 260. Reorder levels 4 / 3 at zero stock suggested 12 / 9; planned value was 2,820. Checkout saved nothing. Save created one Pending PO with 12 / 9 outstanding, no receipts, no register movement, and zero on-hand and FIFO value. | [L09-02](PHASE1_CASES.md#L235), [L13-02](PHASE1_CASES.md#L242), [L07-02](PHASE1_CASES.md#L159): quote selection and save slices passed. |
| Feb 12 receipt, entered first | Received 5 at 130 / 4 at 210. On hand 5 / 4; outstanding 7 / 5; FIFO value 1,490. | [L08-01](PHASE1_CASES.md#L161): dated partial receipt slice passed. |
| Feb 11 receipt, entered second | Received 3 at 110 / 1 at 190. Cumulative received and on hand 8 / 5; outstanding 4 / 4; FIFO value 2,010. Both receipt dates, quantities, and rates were retained. PO remained Partially Received. | [L08-01](PHASE1_CASES.md#L161), [L11-01](PHASE1_CASES.md#L237): backdated receipt and FIFO ordering slices passed. |
| Feb 13, simulated dispatch | Two crates loaded from a saved template used 2 Case of A and 6 Piece of B per crate, with 6 pieces per packet for B. Dispatch consumed 4 / 2 packets, exhausting the Feb 11 layers first. Only Feb 12 lots remained: 4 at 130 / 3 at 210, worth 520 / 630. PO outstanding stayed 4 / 4. | [L10-01](PHASE1_CASES.md#L236), [L11-01](PHASE1_CASES.md#L237): mixed-unit dispatch and remaining valuation slices passed. |

**Valuation reconciliation:** FIFO value received, 2,010, equaled the value removed from inventory, 860 (`3×110 + 1×130 + 1×190 + 1×210`), plus 1,150 remaining (`4×130 + 3×210`). The replay compared the dated lot balances and remaining valuation; it did not read a stored sale-cost field.

**Movement register:** Expected and observed tuples `(opening, received, dispatched, closing)` matched; adjustments were zero.

| Date | A | B |
| --- | --- | --- |
| Feb 10, PO date | No row | No row |
| Feb 11 | (0, 3, 0, 3) | (0, 1, 0, 1) |
| Feb 12 | (3, 5, 0, 8) | (1, 4, 0, 5) |
| Feb 13 | (8, 0, 4, 4) | (5, 0, 2, 3) |
| Feb 14 | (4, 0, 0, 4) | (3, 0, 0, 3) |

The manual Godown row for A reopened at 31 cases, then at 47 after the edit. Billing stock, FIFO, the register, and PO progress stayed unchanged. [L12-01](PHASE1_CASES.md#L239) manual isolation and [L12-02](PHASE1_CASES.md#L240) dated register slices passed. The tested Manager actions were denied at the fixture boundary.

- **B-PURCHASE-REPLAY:** `cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_b_replay -- --nocapture` (1 passed, 0 failed).
- **B-OFFLINE:** `cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (314 passed, 0 failed, 2 ignored). All-target offline Clippy with `-D warnings` and formatting also passed.
- **Blocked:** OPEN-009 remains OWNER-BLOCKED. LSP diagnostics timed out; no analyzer result is claimed.
- **Not run by this replay:** PO completion, template edit/delete, sale cancellation or shortage, production location/date attribution, undated receipt fallback, or restart of the in-memory purchasing fixture. The contained legacy walkthrough, hosted and device checks, migration, and cutover were not run. No acceptance or phase exit is claimed. `BillDate`, both paste-mismatch thresholds, and the approved contract and gates were unchanged.

### Milestone C: Bill history to accounts

**C-BILL-REPLAY (development, PASS):** [Local Rust integration replay](../phase2-local/tests/milestone_c_replay.rs) on the development Mac at `aa220fad0d85c3ca50c71919b0054b3af2a3a031` (account projections `fcc273a`). Reused A's explicit synthetic Owner confirmation pattern and B's reverse-entry dated PO receipts. All amounts are minor units; A/B stock is in billing packets. Independent expected values matched the observed values below for synthetic invoice 1, dated 2025-02-21.

| Checkpoint | Saved invoice total / bill paid | GST taxable / tax | Active sales / bill-paid ledger | Udhaar closing balance | Cash Book Feb 21 Cash / Mar 1 Online | FIFO A / B; remaining value |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Before confirmation | No invoice | No invoice | 0 / 0 | 0 (customer ledger not yet available) | 0 / 0 | 4 / 2; 32,000 |
| Posted | 23,600 / 10,000 | 20,000 / 3,600 | 23,600 / 10,000 | 13,600 | 10,000 / 0 | 2 / 2; 19,000 |
| Separate Online receipt | 23,600 / 10,000 | 20,000 / 3,600 | 23,600 / 10,000 | 8,600 | 10,000 / 5,000 | 2 / 2; 19,000 |
| Edited | 41,000 / 10,000 | 35,000 / 6,000 | 41,000 / 10,000 | 26,000 | 10,000 / 5,000 | 2 / 1; 16,500 |
| Cancelled | 41,000 / 10,000 (archived) | 35,000 / 6,000 (marked cancelled) | 0 / 0 | -5,000 advance | 0 / 5,000 | 4 / 2; 32,000 |

The original two A packets at 11,800 consumed A's Feb 19 lot at 6,000 and one from the Feb 20 lot at 7,000. Editing repriced the retained line to 17,700 per packet and appended one B at 5,600; the edit consumed one B from Feb 20 at 2,500, without consuming A again. Cancellation restored every original lot and left the separate 5,000 receipt as the only live customer credit. Sales CSV retained both edited lines marked `CANCELLED` with the original invoice identity and date. GST kept the saved document and cancellation marker: original CGST/SGST 1,800 each; edited and cancelled 3,000 each, with the appended product in its own HSN group.

Estimate As on bill date/Latest was 13,600/13,600 after posting, 13,600/8,600 after the separate receipt, 31,000/26,000 after edit, and 31,000/-5,000 after cancellation. The estimate's Print and Save as PDF intents were captured in memory only. Manager calls to restricted history/CSV, profit, GST, estimate, account and Cash Book methods returned typed denials, with no restricted output; denied writes preserved the compared Owner readbacks. Trusted fixture observers are not exposed by the provisional Manager launcher. These checks do not attest to hosted authentication or staff-device data isolation.

**Case dispositions:** [L03-02, L04-01, L04-02, L05-01 and L05-02](PHASE1_CASES.md#L137): ordinary part-paid bill, current invoice readback, edit, cancel, and inert estimate slices passed. [L06-01](PHASE1_CASES.md#L145): ordinary intra-state GST renderer slice passed. [L11-01](PHASE1_CASES.md#L237): dated depletion and restoration passed. [L14-01](PHASE1_CASES.md#L243): separate receipt and customer ledger slice passed. [L15-01](PHASE1_CASES.md#L245): dated Cash Book system comparison slice passed. No complete legacy case or phase exit is asserted.

- **C-BILL-REPLAY:** `cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_c_replay -- --nocapture` (1 passed, 0 failed).
- **C-ACCOUNTS:** `cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml customer_accounts` (8 passed, 0 failed), including backdated receipt ordering, signed rounding, and denial/invalid/overflow atomicity.
- **C-OFFLINE:** `cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (323 passed, 0 failed, 2 ignored). Formatting, all-target offline Clippy with `-D warnings`, and offline build passed.
- **Blocked:** OPEN-009 remains OWNER-BLOCKED. LSP diagnostics timed out; no analyzer pass is claimed. `BillDate` and both paste-mismatch thresholds were unchanged.
- **Not run by this replay:** Online payment made on a bill (the synthetic ordinary bill path is Cash), manual Cash Book entry and monthly reports, full date-filtered Sales history, cancel undo, actual print/PDF/share, and broad rounding parity. The legacy walkthrough, hosted, device, accounting acceptance, migration, and cutover checks remain unrun and gated.

### Milestone D: Outputs, settings and recovery

**D-OUTPUT-RECOVERY (development, scoped PASS):** [Joined replay](../phase2-local/tests/milestone_d_replay.rs) on the development Mac at `b6dd68f42bb0abf2b8434c084154230585f91bd2`. Reused C's cancelled invoice, dated PO receipts and customer credit. The [coverage crosswalk](MILESTONE_D_COVERAGE.md) maps 118 explicit inventory IDs with no missing or duplicate rows; unexercised variants retain their unrun or blocked disposition.

```sh
cd /Users/apple/ALM && ALM_REPLAY_QUICKLOOK_PNG=1 cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_replay --quiet -- --nocapture
```

The optional raster command uses the development Mac's Quick Look and `sips` and retains artifacts under the printed report directory. The [observed artifact directory](../phase2-local/target/milestone-d-replay-1795244138172422000-0/) contains the [SVG](../phase2-local/target/milestone-d-replay-1795244138172422000-0/synthetic-cancelled-estimate.svg), [PNG](../phase2-local/target/milestone-d-replay-1795244138172422000-0/synthetic-cancelled-estimate.svg.png), [print HTML](../phase2-local/target/milestone-d-replay-1795244138172422000-0/synthetic-estimate-print.html), [Sales CSV](../phase2-local/target/milestone-d-replay-1795244138172422000-0/sales.csv), [backup](../phase2-local/target/milestone-d-replay-1795244138172422000-0/d-read-model-v2.sqlite) and [restored store](../phase2-local/target/milestone-d-replay-1795244138172422000-0/d-read-model-restored.sqlite). These are disposable synthetic files, not source-controlled artifacts; the command regenerates them.

| Case slice | Expected versus observed development result |
| --- | --- |
| L05-01 to L05-05: estimate output and routing | Compared frozen source anchors to the generated SVG's header and cancellation marker, identity, table column order and summary/footer. Invoice 1 dated 2025-02-21 showed Synthetic Buyer, amounts ₹354.00 and ₹56.00, total ₹410.00, paid ₹100.00 and Latest balance ₹-50.00. Quick Look generated a 1440 × 940 PNG, SHA-256 `e9d11d636b5c236b4a02604f9ac69884434fa50e2fc60c1107e3c54ccf616969`; the inert file sink received the same bytes. The SVG is a reconstruction, not a frozen-app render; print HTML layout and number formatting differ. Print and Save as PDF were captured intents with shared HTML, not actual print/PDF files. Share/download and text fallbacks were inert; Sales-row UI and actual device handoff were not run. |
| L13-01, L13-03 and L19-03: clipboard and export | Clipboard callbacks captured Reorder and Copy Plan text; no system clipboard was accessed. Sales CSV retained the two cancelled lines with bill totals and paid once. The [restored CSV](../phase2-local/target/milestone-d-replay-1795244138172422000-0/d-restored-sales.csv) came from archived output bytes, not from rerunning the exporter against structured records. It matched the original byte for byte, SHA-256 `7538b74ca2fadad140d7dadfb2e799d78a335a89f52959bf7e6dbcc20c3000bc`. SpreadsheetML and full export parity were not run. |
| L01-07, L18-01 and L19-01: synthetic settings and recovery comparison | Backed up the versioned SQLite **read model**, restored to a fresh file without reseeding, and reopened through a separate read-only SQLite connection. Sale and GST projections, PO/receipt records, Cash Book, customer credit, FIFO and synthetic profile/control readbacks matched before backup and after reopen. The test control still showed the synthetic business profile and `online` preference. Denied, malformed, wrong-version and existing-destination restore controls did not publish or replace a store. This is not application settings persistence, full application-state rehydration, or a legacy JSON/browser/folder restore. |
| R-5 local fixture boundary | Inspected the separately reopened Manager provisional draft for forbidden cost, FIFO, profit, quote and balance fields or markers. Restricted document/export/share methods returned denial without callbacks; archive denials exercised the test helper, not OS file permissions. Staff-device/cache isolation and hosted authorization remain unverified. |

- **D-OUTPUT-RECOVERY:** Opt-in command above, 2 passed, 0 failed. The default offline path uses a sentinel only for image routing and does not perform rasterization.
- **D-OFFLINE:** `cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet` (325 passed, 0 failed, 2 ignored). Formatting, offline all-target Clippy with `-D warnings`, and offline build passed. Editor diagnostics timed out.
- **Remaining:** Application backup/restore and settings, remaining exports and output branches, actual WhatsApp/print/PDF/clipboard delivery, controlled legacy walkthrough, and installed-device parity remain unrun. Hosted, protected-data, accounting, migration and cutover gates remain open. OPEN-009 remains OWNER-BLOCKED. C's Online bill payment and manual Cash Book entry dispositions were not changed.

#### Structured Sales exports and fresh recovery

**D-STRUCTURED-190ee03 (development, scoped PASS).** Tested `190ee03030d6d6bff7ffe0340adba381cba8f0fa` on the local development Mac using synthetic data only. The [replay](../phase2-local/tests/milestone_d_structured.rs) reused C's cancelled two-line bill and separate customer receipt. It added an earlier active control bill to distinguish stored order from date order. Expectations come from [L19-03](PHASE1_CASES.md#sales-export-projections-not-run) and the frozen source, not a legacy runtime run.

```sh
cd /Users/apple/ALM && ALM_STRUCTURED_RETAIN=1 cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured --test milestone_d_setting --test milestone_d_replay --test l09_product_entry -- --nocapture
cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

| Case slice | Expected versus observed (development) |
| --- | --- |
| L19-03 Sales CSV | Exact rows matched: active invoice 99 dated 2025-01-01 appeared before cancelled invoice 1 dated 2025-02-21, with `Mode` and `Pack`. Cancelled lines showed ₹354 and ₹56; ₹410 total and ₹100 paid appeared only on the first line. On the active bill the stored quantities were 6 pieces (pack size 12) and 2 crates, with active status blank and no component expansion. |
| L19-03 SpreadsheetML | Four named sheets: Products, Customers, Sales and Stock. Sales kept stored order (cancelled before active), omitted `Mode` and `Pack`, and matched the checked numeric cells, quantities, blank later-line totals and paid, and status markers. Neither sales projection included synthetic sale IDs, crate component details, or the standalone receipt. Opening the workbook in Excel was not run. |
| L19-03 full supported JSON | Parsed versioned JSON retained both synthetic sale IDs and nested lines, the crate component quantity of 3, and C's standalone Online receipt dated 2025-03-01 for ₹50 (synthetic receipt ID). This is a complete snapshot of the supported local read model: products with stock fields, customers, sales, receipts and reorder default. It is not the complete legacy `DB` format or evidence that POs, FIFO lots, ledger history, or unsupported settings can be restored through it. |
| L18-01 / L09-01 saved setting | Saved the [source-backed reorder default](../ALM_Business_Manager.html#L9092) through the Owner-only local Rust service, from 5 to 13. The blank-reorder product save and reopen showed 13 both before backup and after restore through the [product-entry behavior](../ALM_Business_Manager.html#L7809). No installed Settings UI or legacy browser controls ran. |
| L01-07 / L19-01 recovery and R-5 local guard | Dropped the source store handle, restored from the saved JSON backup file into an absent destination, and opened the restored file separately without reseeding its records. Regenerated both exports from structured records; each matched its pre-backup bytes. Manager received no CSV, workbook, or backup bytes and could not save the setting or restore. Manager denial, malformed JSON, unsupported version, and invalid date left the destination absent; an existing destination rejected restore. These are local service checks, not OS isolation or hosted authorization. Neither this JSON store nor the earlier SQLite read-model archive is authoritative for posted sales. |

Artifacts: [structured-d-61325-1795245908991209000](../phase2-local/target/structured-d-61325-1795245908991209000/). The source and restored CSVs share SHA-256 `91ab9449a55a5ed65c59fc8ca316e2b0f5810e50336afc96e91dc0435cf55c85`; the SpreadsheetML pair shares `8ed2e7aa8511355ab60b185356f48d553a14d01121ce180e146e9b634a2c9630`; the backup and reopened JSON store share `18f9f596408287d237e38014bb3738d86edceb739c6b9047984f17b02d9794a3`. Artifacts and logs are disposable and unstaged.

- **D-STRUCTURED-190ee03-focused:** [Transcript](../phase2-local/target/D-STRUCTURED-190ee03-focused.log): 10 passed, 0 failed, 0 ignored, including the existing SQLite archive regression in the default non-raster path. An initial invocation selected the nonexistent `product_entry` target and ran no tests; the corrected target was `l09_product_entry`.
- **D-STRUCTURED-190ee03-offline:** [Transcript](../phase2-local/target/D-STRUCTURED-190ee03-offline.log): 328 passed, 0 failed, 2 ignored (subprocess worker entry points). `cargo fmt --check`, offline locked all-target Clippy with `-D warnings`, and offline locked build passed. Rust editor diagnostics timed out; no LSP pass is claimed.
- **Not run / blocked:** Frozen legacy runtime and pixel parity, actual WhatsApp/print/PDF/clipboard delivery, installed-device checks, hosted access and authorization, and protected-data recovery were not run. No owner or accounting acceptance, migration result, or cutover approval is claimed. OPEN-009 remains OWNER-BLOCKED and did not block this run; `BillDate` and both mismatch thresholds were unchanged.

#### Business identity save and output recovery

**D-L18-04-757e119 (development, scoped PASS).** Tested `757e119268b2ebf96fe2094abe0c36bb86726924` on the development Mac. The [single replay](../phase2-local/tests/l18_04.rs) used synthetic FSSAI `F<&`, business GSTIN `G<&`, and a distinct synthetic buyer GSTIN. Expectations are from [L18-04](PHASE1_CASES.md#rename-cascades-and-other-source-order-cases) and frozen source: [estimate HTML](../ALM_Business_Manager.html#L4285), [canvas](../ALM_Business_Manager.html#L4576), [GST invoice](../ALM_Business_Manager.html#L5076), and [settings save](../ALM_Business_Manager.html#L9082).

| Saved profile variant | Expected and observed in estimate HTML and fallback draw calls | Observed in GST business header |
| --- | --- | --- |
| Both flags unset; FSSAI on/GSTIN off | FSSAI only | Both identifiers |
| FSSAI off/GSTIN unset; both off | Neither | Both identifiers |
| FSSAI unset/GSTIN on; both on | FSSAI then GSTIN | Both identifiers |
| Empty FSSAI, both flags on | GSTIN only | GSTIN; no FSSAI row |
| Empty GSTIN, both flags on | FSSAI only | FSSAI and an empty `GSTIN/UIN:` field |
| Both values empty | Neither | No FSSAI row; empty `GSTIN/UIN:` field |

For each variant, saved through the local Owner settings service, dropped and reopened the source store, backed up, then restored to a fresh local file and reopened without reseeding the settings. The replay compared generated estimate HTML, ordered literal canvas identity draw calls, and standalone GST business-header markup before and after restore. Markup escaped the synthetic values, an HTML image success skipped the canvas fallback, and the GST header did not substitute the buyer GSTIN. The local profile stamp advanced on save and survived restore; prior archives without a profile loaded the default. Manager identity save and read were denied. This did not restore posting authority or render a complete GST invoice document.

```sh
cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l18_04 -- --nocapture
cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-L18-04-757e119-focused:** [Transcript](../phase2-local/target/D-L18-04-757e119-focused.log): 1 passed, 0 failed, 0 ignored. Final replay files were confined to a disposable repository `target` directory. An earlier development run used the OS temporary directory before the test path was corrected; it is not the cited run.
- **D-L18-04-757e119-offline:** [Transcript](../phase2-local/target/D-L18-04-757e119-offline.log): 329 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out. [DEC-023](DECISIONS.md#dec-023-use-the-standard-rust-json-serializer-for-local-recovery) pins `serde` with `derive` at `1.0.229` and `serde_json` at `1.0.154`; `Cargo.lock` was unchanged.
- **Not run / blocked:** Installed Settings UI, legacy runtime and pixel parity, actual raster or device delivery, hosted access, and acceptance were not run. OPEN-009 remains owner-blocked and independent.

#### Presentation preferences and storage failures

**D-PREF-ec56ac6 (development, scoped PASS).** Tested `ec56ac6a5f8a393d294e822f6b1215968dcfdb2c` on the development Mac. The [single synthetic replay](../phase2-local/tests/preference_replay.rs) exercises the [L18-01/L05-01 failure cases](PHASE1_CASES.md#L625) through separate local preference files, a readable business archive, and the Rust estimate renderer. Replay Buyer's ₹250.00 bill had ₹100.00 paid and a later ₹60.00 standalone receipt. The observed markup distinguished bill-date **Balance Due: ₹150.00** from latest **Total Due (as on 01-Mar-2025): ₹90.00**.

| Case | Expected and observed (development) |
| --- | --- |
| Successful save and reopen | Dark theme, privacy on, and latest balance returned. The business archive's bytes stayed unchanged; its records and profile remained readable and unchanged. |
| Preference read failures only | Unreadable key fixtures fell back to light, privacy off (the sample figure remained visible), and bill-date balance with the ₹150.00 row. After restoring key reads, dark, privacy on, and the latest ₹90.00 row returned. Business reads continued to succeed. |
| Reject each write separately with saved keys | The current session changed only the attempted preference: light theme, visible figure, or the bill-date ₹150.00 row, respectively. Each reopen returned the prior dark, privacy-on, latest ₹90.00 state. |
| Reject each write separately with missing keys | The current session changed only the attempted preference: dark theme, masked figure, or the latest ₹90.00 row, respectively. Each reopen returned light, privacy off, and the bill-date ₹150.00 row. |
| Manager with privacy on and off | The presentation mask changed; the local role checks did not. Named sale review, profit, and business backup remained denied, and provisional draft save/reopen remained allowed. Masking is not authorization. |

```sh
cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test preference_replay -- --nocapture
cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-PREF-ec56ac6-focused:** [Transcript](../phase2-local/target/D-PREF-ec56ac6-focused.log): 1 passed, 0 failed, 0 ignored.
- **D-PREF-ec56ac6-offline:** [Transcript](../phase2-local/target/D-PREF-ec56ac6-offline.log): 330 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Installed UI, browser storage behavior and legacy runtime parity, system theme detection, visual masking and reveal controls, actual device output, and hosted authorization. No acceptance is claimed. OPEN-009 remains owner-blocked and did not block this replay.

#### Clear All versus JSON restore with split writes

**D-CLEAR-f01c338 (development, scoped PASS).** Tested `f01c33865eb2bfccaf09ca60eca7859d8159d42e` on the development Mac. The [replay](../phase2-local/tests/clear_restore_replay.rs) models [L18-02 and L19-01](PHASE1_CASES.md#clear-all-data-versus-json-restore-not-run) using independent disposable fixtures, file-backed stand-ins for the localStorage mirror and IndexedDB primary, and no transport adapters. Expectations come from the frozen [clear handler](../ALM_Business_Manager.html#L9392), [save and reload logic](../ALM_Business_Manager.html#L684), and [restore handler](../ALM_Business_Manager.html#L10029).

| Scenario | Expected and observed immediate state | Expected and observed slot contents before reopen (mirror / primary) | Expected and observed selection |
| --- | --- | --- | --- |
| Decline Clear All | Populated revision 9 and prior activity; no writes attempted | Populated 9 / populated 9 | Populated mirror 9 |
| Confirm; both writes accepted | Cleared revision 1; only `clear` activity | Cleared 1 / cleared 1 | Cleared mirror 1 |
| Confirm; mirror accepts, primary rejects | Cleared revision 1; only `clear` activity | Cleared 1 / populated 9 | Older populated primary 9; separately, the modeled successful follow-up saved populated revision 10 to both slots |
| Confirm; primary accepts, mirror rejects | Cleared revision 1; only `clear` activity | Populated 9 / cleared 1 | Older populated mirror 9 |
| Restore marked JSON; both writes accepted | Imported revision 3 advanced to 4, not from outgoing 9; imported history plus `restore` | Imported 4 / imported 4 | Imported mirror 4 |
| Equal-revision control, distinct payloads | Not an action; reload selection only | Cleared 7 / populated 7 | Cleared mirror 7; no modeled follow-up write |

The cleared payload matched a separately created fresh archive: no products or stock rows, customers, sales, or receipts; reorder default 5 and default business profile. The JSON restore used a file with distinct marked records and profile, including imported reorder default 27 instead of outgoing 11. Dark theme, privacy masking, and latest balance reopened from separate preference files after each action scenario. The typed Rust archive handled the supported records and profile; the test harness modeled revision, activity, write rejection and reload selection. The immediate cleared state did not prove durable deletion.

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test clear_restore_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-CLEAR-f01c338-focused:** [Transcript](../phase2-local/target/D-CLEAR-f01c338-focused.log): 2 passed, 0 failed, 0 ignored.
- **D-CLEAR-f01c338-offline:** [Transcript](../phase2-local/target/D-CLEAR-f01c338-offline.log): 332 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Actual browser storage, asynchronous save timing, confirmation UI, legacy runtime parity, full legacy JSON migration, sync watermarks, and backup-folder handles. No remote deletion, migration, or acceptance evidence is claimed. OPEN-009 remains owner-blocked and independent.

#### Folder backup, scheduling, and reconnect

**D-FOLDER-d1ea4e5 (development, scoped PASS).** Tested `d1ea4e5132857374bbd6e6667d1bc4a032764c6a` on the development Mac. The [Rust replay](../phase2-local/tests/folder_backup_replay.rs) models the frozen [folder flow](../ALM_Business_Manager.html#L854) and [Settings actions](../ALM_Business_Manager.html#L9273), using a controlled clock, simulated picker and permission responses, an in-memory handle-token store shared across simulated sessions, and real synthetic JSON files in disposable unsynced directories. Feedback labels are normalized, not browser toasts.

| Case | Expected and observed feedback and file readback | Expected and observed timestamp and reopened handle |
| --- | --- | --- |
| L19-05 automatic, no handle / burst | No handle: no pending timer, callback, or files. With a handle, the burst moved the deadline from 1600 to 1700 ms. No write at the superseded deadline; both `ALM_data.json` and `ALM_backup_2024-05-01.json` parsed to the callback-time record at the replacement deadline, with no prompt or control feedback. | The successful callback advanced `lastFileBackup` from 7 to 1700 on the controlled clock; serialized files still carried 7. The directly assigned test handle was not persisted. |
| L19-05 automatic, permission denied at callback | Queried after denial, marked reconnect needed, and neither requested permission nor wrote either file. No manual feedback. | `lastFileBackup` stayed 7; no stored token in this fixture. |
| L19-02 manual Save and Reconnect | Save requested permission and wrote both files when granted; denied Save reported “Could not write” with neither file. Denied Reconnect reported “Permission denied”; granted retry reported “Reconnected & backed up” and updated current while preserving the same-day dated copy. Day rollover created a separate new dated copy with the updated record while retaining the earlier one. | Successful manual sequence advanced 7 to 100 to 200; rejected operations did not advance it. The directly assigned manual handles were not persisted. |
| L19-06 / L19-08 Connect and reopen | Successful Connect reported “Backup folder set” and both parsed files matched the selected-folder snapshot. Reopen with granted, prompt, or denied permission queried without requesting permission or writing; prompt and denied marked reconnect needed. | Connect advanced 7 to 100 and the selected token reopened. |
| L19-07 picker cancel vs. failure | Cancellation was silent; failure reported “Could not connect folder.” Neither reached the writer or produced either file. | Timestamp stayed 7 and prior handle remained selected and reopened in both cases. |
| L19-08 Connect with denied permission | The modeled permission request was denied. Connect still reported “Backup folder set”; neither file existed. | Timestamp stayed 7; newly stored handle reopened with reconnect needed. |
| L19-08 selected handle not persisted | A false token-store result did not stop “Backup folder set” or either backup file; both parsed to the new folder's synthetic record. | Timestamp advanced 7 to 100. Fresh session restored the prior token or none, not the newly selected handle. |
| L19-08 dated publication failure after current close | Connect still reported “Backup folder set.” Current JSON contained the expected record; dated JSON did not publish. Manual retry wrote the dated copy and reported “Saved to folder.” | Timestamp stayed 7 and daily marker stayed unset on failure; the new token reopened. Retry advanced the timestamp to 200. |

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test folder_backup_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-FOLDER-d1ea4e5-focused:** [Transcript](../phase2-local/target/D-FOLDER-d1ea4e5-focused.log): 11 passed, 0 failed, 0 ignored.
- **D-FOLDER-d1ea4e5-offline:** [Transcript](../phase2-local/target/D-FOLDER-d1ea4e5-offline.log): 343 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Actual browser picker and permissions, IndexedDB handle durability, boot warning and Settings rendering, unsupported picker, missing permission methods, rejected queries, initial current-file failure, full `persist()` fan-out, and device behavior. The staged dated-file publication is a test model, not evidence of browser write atomicity. OPEN-009 remains owner-blocked and independent.

#### Persist fan-out before local write completion

**D-PERSIST-89a8c38 (development, scoped PASS).** Tested `89a8c3893b75b230001093c9bc1b97a6d2e5a9b6` on the development Mac. The [offline Rust replay](../phase2-local/tests/persist_replay.rs) models [L19-04](PHASE1_CASES.md#persist-fan-out-not-run) from frozen [`saveDB()`](../ALM_Business_Manager.html#L717) and [`persist()`](../ALM_Business_Manager.html#L785). It seeded two disposable JSON files as stand-ins for the localStorage mirror and IndexedDB primary. Capture and completion were controlled independently; scheduler calls were recorded in-process, without transport adapters.

**Expected and observed order for every call:** revision increment → mirror write attempt and result → IndexedDB invocation → folder scheduler → cloud scheduler → clear previous Sheets timer and register its 2,500 ms replacement → side-statistics refresh. The burst canceled the first pending Sheets timer and retained only the second. All synchronous follow-up events were recorded with IndexedDB completion held, including when the mirror had already failed. The delay is a modeled timer argument, not measured browser time.

| Scenario | Expected and observed local file contents and deferred warning |
| --- | --- |
| Single, both writes succeed | Before releasing IndexedDB, mirror held revision 11 (`first`) and primary still held seed revision 10. After release, both held 11; no warning. |
| Burst, both writes succeed | Before either release, mirror held revision 12 (`second`) and primary still held 10. Releases in the scripted order wrote primary 11 (`first`), then 12 (`second`); no warning. |
| Single or burst, neither store writes | The model advanced to 11 or 12 respectively and ran the same scheduling and stats sequence. Both files retained the original seed bytes. No warning while pending; each failed release produced the matching save's “Could not save — use folder/cloud backup!” warning (`bad`, 6,000 ms argument). |
| Mixed burst, later primary released first | Mirror failed for 11 and saved 12 (`second`); primary stayed at seed 10. The later failed primary emitted no warning because its mirror saved. The earlier failed primary emitted the warning for 11 only. This is scripted release order, not an IndexedDB ordering claim. |

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test persist_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-PERSIST-89a8c38-focused:** [Ordered trace](../phase2-local/target/D-PERSIST-89a8c38-focused.log): 2 passed, 0 failed, 0 ignored.
- **D-PERSIST-89a8c38-offline:** [Transcript](../phase2-local/target/D-PERSIST-89a8c38-offline.log): 345 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Actual browser timing, storage and warning display, mirror serialization or size-limit skips, scheduler callback execution in this replay, hosted delivery, and device parity. The prior folder replay covers its own simulated callback cases; L20 delivery and callback guards are not covered by the scheduler call trace. OPEN-009 remains owner-blocked and independent.

#### Activity log retention and unsent changes

**D-ACTIVITY-4b66ccd (development, scoped PASS).** Tested `4b66ccd302c2bbc82f6d31ab8d2fc3a5a33def7e` on the development Mac. The [test-only Rust replay](../phase2-local/tests/l18_05_replay.rs) follows [L18-05](PHASE1_CASES.md#settings-activity-log-not-run) and the frozen [append](../ALM_Business_Manager.html#L838), [Settings projection](../ALM_Business_Manager.html#L9346), [backup](../ALM_Business_Manager.html#L10016), and [change selection](../ALM_Business_Manager.html#L9472) paths. It serialized and decoded the full modeled database (`log` and `deleted`) and a separate unsent `p_records` envelope. No request was sent.

| Check | Expected and observed |
| --- | --- |
| Stored append boundary | Appending entry 4,000 retained every ID `log-1` through `log-4000`. Appending 4,001 retained exactly 3,000 IDs, `log-1002` through `log-4001`, in original order. The highest seeded timestamp belonged to `log-1` and did not save it from trimming. |
| Independent Settings boundary | The 200-entry fixture projected Details positions 200 down to 1. The 201-entry fixture projected 201 down to 2, with 201 ahead of 200 despite its earlier timestamp, and the highest-timestamp position 1 omitted. Neither projection mutated the stored fixture. After the large trim, projected Details were 4,001 down to 3,802. |
| Full JSON before and after trim | Before: `log-1` through `log-4000`; after: `log-1002` through `log-4001`. Thus `log-1001` disappeared, `log-3801` and `log-4000` remained, and `log-4001` entered the backup. `deleted` was empty in both captures. |
| Unsent changes at fixed `pushedM = 50,000` | Before: exactly `log-1001`, `log-3801`; after: exactly `log-3801`, `log-4001`, all in the `log` collection. `log-3801` remained eligible despite becoming hidden in Settings. `log-4000` remained visible after trim but was ineligible because `_m` equaled the watermark. No deletion collection row was emitted. |

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l18_05_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-ACTIVITY-4b66ccd-focused:** [Transcript](../phase2-local/target/D-ACTIVITY-4b66ccd-focused.log): 3 passed, 0 failed, 0 ignored.
- **D-ACTIVITY-4b66ccd-offline:** [Transcript](../phase2-local/target/D-ACTIVITY-4b66ccd-offline.log): 348 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Legacy or installed Settings execution, browser timestamp formatting, durable browser storage, and hosted upload or retention. Absence from Settings or the unsent payload is not evidence of remote deletion or prior delivery. OPEN-009 remains owner-blocked and independent.

#### Modal dismissal and privacy reveal

**D-MODAL-6e420d5 (development, scoped PASS).** Tested `6e420d520e4ec2e1a4cad1793b47510b0e84a26b` on the development Mac. The [offline Rust replay](../phase2-local/tests/l18_03_replay.rs) follows the [L18-03 dismissal assertions](PHASE1_CASES.md#shared-modal-dismissal-not-run) and frozen [privacy and modal handlers](../ALM_Business_Manager.html#L1503), [Edit Bill](../ALM_Business_Manager.html#L4174), [Receive Payment](../ALM_Business_Manager.html#L5928), and [regular confirmation](../ALM_Business_Manager.html#L7069). Frozen HTML SHA-256 observed: `cd2887712e8a5a7e2fb9d45299d9034614cb4f9ec640a08ab1670acc42dd0043`. Events run against a test-only model, not a browser; bill and ledger readback and local role denials use the Rust synthetic fixture.

| Scenario | Expected and observed |
| --- | --- |
| Edit Bill and Receive Payment, clean or dirty | Header Close popped the form directly, discarding any unsaved input. Escape or an overlay-target press closed a clean form but opened a discard question over a dirty form. An inside press kept the form and its input intact. A top-level clean form closed to an empty stack with each applicable close control. |
| Discard question over either form | Keep editing, child header Close, Escape, and overlay-target press popped only the question and returned to the same dirty form with the same unsaved inputs. Repeating the original dismissal reopened the question. Discard changes then popped the question and form, dropping the unsaved inputs and leaving only the helper fixture's lower modal. |
| Regular nested confirmation control | Cancel popped the child without invoking the callback. Yes popped the child before invoking the inert callback, which observed the original dirty form on top. Neither branch saved a record. This is a helper control, not a claim that either normal Save action opens that confirmation. |
| Dirty events and footer controls | Body input, change and button/descendant clicks marked dirty; plain body and footer-only events did not. Restoring the original field value did not clear dirty. Dirty Edit Bill footer Cancel closed directly. A modeled failed Receive Payment footer action left a clean form eligible for direct Escape. |
| Records and privacy | The dismissal matrix and nested actions left the synthetic posted bill, existing standalone receipt and ledger unchanged; the matrix also checked the separate New Bill draft. The record comparison's positive mutation control intentionally added a receipt and triggered the expected assertion failure. With privacy on, an eligible figure reveal consumed the modeled click, exposed only that figure, and did not open the card; tapping again re-masked it. The Owner's permitted data was unchanged. Manager bill and ledger reads remained denied before and after reveal. |

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l18_03_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-MODAL-6e420d5-focused:** [Transcript](../phase2-local/target/D-MODAL-6e420d5-focused.log): 7 passed, 0 failed, 0 ignored, including the expected-panic mutation control.
- **D-MODAL-6e420d5-offline:** [Transcript](../phase2-local/target/D-MODAL-6e420d5-offline.log): 355 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Actual browser keyboard, pointer or event propagation, installed-device behavior, visual blur, real footer validation or save execution, and hosted authorization. OPEN-009 remains owner-blocked and independent.

#### Rate List selection and output capture

**D-RATE-73f4099 (development, scoped PASS).** Tested `73f4099340a61d605c15424e13cab62c618500c3` on the development Mac. The [offline Rust workflow](../phase2-local/tests/rate_list_replay.rs) uses a synthetic Alpha/Beta catalog and a later unbranded item. Expectations are from [L17-01 through L17-03](PHASE1_CASES.md#rate-list-selection-and-output-guards-not-run), [selection source](../ALM_Business_Manager.html#L11263), and [output source](../ALM_Business_Manager.html#L11475). No browser or production Rate List was run.

| Case | Expected and observed |
| --- | --- |
| L17-01: shown, selected, emitted | First visit showed IDs `[3,2,1]`, selected `[1,2,3]`, and chose them in catalog order `[1,2,3]`. Filtering Alpha to show only ID 2 and clearing shown left `[1,3]`; the filtered group toggle changed only 2, preserving hidden 3 and Beta 1. With Beta showing the unticked ID 1 and only hidden ID 3 selected, Preview, Print, PDF-request markup and WhatsApp emitted 3 only. With no picker matches in the session scenario, selected IDs 1 and 4 still reached all four outputs. With all rows selected, HTML grouped by brand and kept catalog order within each group: `[2,3,1,4]`. |
| L17-02: format and sink behavior | For ID 3 the picker rate was ₹123; markup and WhatsApp used ₹123.46. HTML included escaped item text, `1 L ×4`, MRP ₹200, business/date header, brand subset and footer. Print and PDF captured identical HTML with an inert print trigger, each requested `_rl` at `820 × 900`, and PDF added the 3,800 ms hint. WhatsApp captured the exact plain-text heading, date, group, item and sell rate, without Pack, MRP or mobile, plus the encoded recipient-free URI. Restricted fixture markers were excluded from the public row projection and absent from the generated and retained outputs. The blocked-popup case recorded attempts but no document; PDF still emitted the hint. |
| L17-03: new IDs, revisit, empty guard | A later visit selected new ID 4 but left deselected known IDs 2 and 3 off. Same-session revisit preserved the Alpha and search filters and selected `[1,4]`; fresh-session initialization showed `[4,3,2,1]` and selected all. With a populated catalog and no selection, preview emitted no document; Print, PDF and WhatsApp made no popup, document or chat calls. They warned, and PDF also emitted its hint. |

Retained [preview](../phase2-local/target/rate-list-replay-22290-1795257561321851000/preview.html), [Print markup](../phase2-local/target/rate-list-replay-22290-1795257561321851000/print.html), [PDF-request markup](../phase2-local/target/rate-list-replay-22290-1795257561321851000/pdf-print.html), [WhatsApp text](../phase2-local/target/rate-list-replay-22290-1795257561321851000/whatsapp.txt) and [captured URI as text](../phase2-local/target/rate-list-replay-22290-1795257561321851000/whatsapp-uri.txt). The Print and PDF-request files share SHA-256 `d64e1de14fea13661f31bc23ef2060d7521fb1358d812bf53c6902f70d935375`. These are disposable local artifacts, not delivered outputs.

```sh
cd /Users/apple/ALM && ALM_RATE_LIST_ARTIFACTS=1 cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test rate_list_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-RATE-73f4099-focused:** [Transcript](../phase2-local/target/D-RATE-73f4099-focused.log): 4 passed, 0 failed, 0 ignored.
- **D-RATE-73f4099-offline:** [Transcript](../phase2-local/target/D-RATE-73f4099-offline.log): 359 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Actual Rate List UI or browser locale/rounding parity beyond the fixed fixture, print layout and printer delivery, PDF creation, WhatsApp delivery, installed-device parity and hosted role authorization. The replay did not change application permissions. OPEN-009 remains owner-blocked and independent.

#### Standalone GST Print, Save PDF, and markup page boundaries

**D-GST-e24c787 (development, scoped PASS).** Tested `e24c7877960590a0dd988154f18c0fb1be16d908` on the development Mac. The [offline replay](../phase2-local/tests/gst_preview_replay.rs) saves and reads back synthetic standalone invoices through the local Rust fixture. It then models the frozen [preview actions](../ALM_Business_Manager.html#L5135), [popup handler](../ALM_Business_Manager.html#L4826), and [page chunker](../ALM_Business_Manager.html#L5101). This is an in-memory invoice readback and source-derived markup, not a browser run or complete invoice-layout comparison.

**L06-04 (local PASS):** Print and Save PDF each rendered before requesting `_p` (`width=840,height=920`). On success each captured and closed an inert document with the same preview body and title `GST-Invoice-24-25-47`, and a 350 ms on-load print intent. An updated fixture reached the renderer rather than reusing the earlier body. For each blocked action, the trace recorded the open attempt then “Pop-up blocked — allow pop-ups for this page to print” (`warn`), with no document delivered.

**L06-05 (local PASS):** Expected and observed item IDs matched in both actions' HTML readback. Only the last markup page contained CGST, SGST, grand total and footer. Each preceding page contained its next-page continuation and `page-break-after:always`. All item IDs appeared exactly once and in order.

| Item count | Expected and observed page contents (`ITEM-` IDs) | Summary page |
| --- | --- | --- |
| 12 | `001–012` | 1, with items |
| 13 | `001–013`; no items | 2, summary only |
| 20 | `001–020`; no items | 2, summary only |
| 32 | `001–020`; `021–032` | 2, with items |
| 33 | `001–020`; `021–033`; no items | 3, summary only |

Retained representative HTML: [12-row Print](../phase2-local/target/gst-preview-replay-33080-1795259050868309000/invoice-12-print.html), [33-row Print](../phase2-local/target/gst-preview-replay-33080-1795259050868309000/invoice-33-print.html), and [33-row Save PDF request](../phase2-local/target/gst-preview-replay-33080-1795259050868309000/invoice-33-save-pdf.html). The print script is inert; the replay omits unrelated invoice details such as transport metadata, the HSN breakdown and amounts in words.

```sh
cd /Users/apple/ALM && ALM_GST_PREVIEW_ARTIFACTS=1 cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test gst_preview_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-GST-e24c787-focused:** [Transcript](../phase2-local/target/D-GST-e24c787-focused.log): 4 passed, 0 failed, 0 ignored.
- **D-GST-e24c787-offline:** [Transcript](../phase2-local/target/D-GST-e24c787-offline.log): 363 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Actual browser preview or popup, physical page fit, printer delivery, PDF creation, and installed-device behavior. OPEN-009 remains owner-blocked and independent.

#### Milestone B purchase order outputs after partial receipt

**D-PO-c315f51 (development, scoped PASS).** Tested `c315f512389a43dbeb03fd81f22227702007a6b1` on the development Mac. The [L07-03 replay](../phase2-local/tests/milestone_b_replay/l07_03.rs) reused Milestone B's planned `PO-001` and dated partial receipts, then invoked the existing Rust View, shared Save PDF / Print capture, and handoff paths. Expectations are from [Supplier PO Outputs](PHASE1_CASES.md#supplier-po-outputs-not-run).

| Check | Expected and observed |
| --- | --- |
| Internal View | `PartiallyReceived`. Synthetic A: 12 ordered, 8 received, 0 cancelled, 4 outstanding; Synthetic B: 9 ordered, 5 received, 0 cancelled, 4 outstanding. View resolved A by item name to `11 jars`, MRP ₹71.75. |
| Supplier copy | The shared Save PDF / Print HTML and PNG render input used A's product ID to show `12 bottles`, MRP ₹67.50, and 12 cases; B used the item-name fallback and showed `6 cans`, MRP ₹89.50, and 9 cases. The footer counted 21 cases, with the stored supplier name and note retained. No receipt progress, purchase rates (₹1.00 and ₹1.80), or monetary total (₹28.20) appeared. The captured `_p` document carried an inert 350 ms on-load print intent. |
| Image and recipient branches | Native share success and rejection each stopped at one share request without download, chat or retry. Unsupported file sharing captured a download and a separate chat intent only when a usable phone resolved. The matching ID took priority over an earlier exact-name match; a stale or missing ID used the first exact-name match; without an exact name, a resolved ID served as fallback. An unusable chosen phone did not trigger another lookup. With no PNG, only targeted or generic text was captured, with the original 12 and 9 cases. Manager View, Print and handoff were denied before output. |
| No inventory mutation | Before and after the outputs, the saved PO and receipt records were equal, billing stock stayed at 8 and 5 packets, and dated FIFO layers were unchanged at ₹9.80 and ₹10.30 (₹20.10 combined). The supplier copy labels ordered quantities as cases; no conversion between those counts and billing stock is inferred. A separate explicit Close Remaining control moved the 4 open cases on each line to cancelled without changing stock or FIFO; its supplier copy still showed the original ordered cases. |

Retained [supplier HTML](../phase2-local/target/l07-03-po-51976-1795260954504708000/supplier.html), [Print/PDF-request HTML](../phase2-local/target/l07-03-po-51976-1795260954504708000/print-intent.html), [raster source SVG](../phase2-local/target/l07-03-po-51976-1795260954504708000/supplier.svg), [PNG](../phase2-local/target/l07-03-po-51976-1795260954504708000/supplier.svg.png), and [branch and inventory trace](../phase2-local/target/l07-03-po-51976-1795260954504708000/replay-trace.txt). Quick Look rasterized a fixture-specific SVG derived from the captured supplier HTML. The decoded and inspected 760 × 760 image showed both MRPs and original quantities. Its SHA-256 is `b0d7f289566961fe05582bde94324cd94bb1728eac33e9020b92d895b4f47339`; the inert share sink received the generated PNG bytes. Other image branches used routing-only bytes, and the default offline suite does not rasterize.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target/tmp ALM_L07_03_PNG=1 cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_b_replay l07_03_supplier_outputs_preserve_milestone_b_progress_and_inventory -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-PO-c315f51-focused:** [Transcript](../phase2-local/target/D-PO-c315f51-focused.log): 1 passed, 0 failed, 0 ignored; artifact mode enabled.
- **D-PO-c315f51-offline:** [Transcript](../phase2-local/target/D-PO-c315f51-offline.log): 364 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run:** Legacy browser HTML-to-PNG encoder and layout parity, printer delivery, PDF creation, WhatsApp delivery or attachment, and installed-device behavior. OPEN-009 remains owner-blocked and independent.

#### Supplier chat and customer reminder navigation capture

**D-CONTACT-c12fa44 (development, scoped PASS).** Tested `c12fa440f8b87adf26be3110a71be34528cdb1b3` on the development Mac. The [offline replay](../phase2-local/tests/contact_reminder_replay.rs) models [L09-06](PHASE1_CASES.md#supplier-contact-chat-navigation-not-run) and [L14-06](PHASE1_CASES.md#customer-reminder-navigation-not-run) using synthetic contacts and an in-memory recorder with no navigation or delivery adapter.

| Case | Expected and observed |
| --- | --- |
| L09-06 supplier WA | Blank mobile hid the control and emitted nothing. Nonempty malformed mobile showed the control and captured `_blank` at `wa.me/91`; the formatted synthetic mobile showed the control and captured `_blank` at `wa.me/910000000001`. Neither request had message text, a warning, or a PO attachment. |
| L14-06 visibility | For Customers **Remind**, ledger **Send Reminder**, udhaar **WA**, Dashboard Top debtors **WA**, and ageing detail **WA**, the valid and malformed mobile fixtures showed the control; missing mobile and the advance fixture without an outstanding row did not. The ageing model separately checked that a positive outstanding row can show WA without positive current balance, and that 49 and 50 paise are excluded while 51 paise qualifies. Top-debtor ranking and ageing allocation were not replayed. |
| L14-06 warning and request | At all five entry points the malformed debtor recorded `No valid mobile for A & B` (`warn`) with no open request. The valid debtor captured one `_blank` request to `wa.me/910000000001` with the exact encoded `text` query and no warning. Decoding recovered the greeting, synthetic business name, pending balance and sign-off. |
| L14-06 click-time balance | The modeled current balance recomputed by ID was ₹740 (₹100 opening + ₹500 bill − ₹80 bill payment + ₹250 second bill − ₹30 standalone receipt). A cancelled sale and a same-name customer’s records were excluded. After a further ₹125 receipt, clicking the same ageing row captured ₹615, not the fixture’s ₹420 invoice snapshot or ₹250 ageing-row amount. |

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test contact_reminder_replay -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-CONTACT-c12fa44-focused:** [Transcript](../phase2-local/target/D-CONTACT-c12fa44-focused.log): 2 passed, 0 failed, 0 ignored.
- **D-CONTACT-c12fa44-offline:** [Transcript](../phase2-local/target/D-CONTACT-c12fa44-offline.log): 366 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run / blocked:** Actual legacy and installed controls remain unrun; actual handoff is owner-blocked under OPEN-005. No chat was opened and no message was sent. OPEN-009 remains independent.

#### Sales-row WhatsApp and cancelled estimate history

**D-SALES-6e12f3a (development, scoped PASS).** Tested `6e12f3a85c8d8426ede9a12e1fb71da57427c618` on the development Mac. The [offline replay](../phase2-local/tests/milestone_d_replay/sales_output.rs) invokes the fixture-backed Rust Sales-row and history routes against [L05-05](PHASE1_CASES.md#L150). It reuses the existing estimate renderer and inert handoff helpers but does not run the legacy or installed Sales UI.

| Entry point | Expected and observed |
| --- | --- |
| Active Sales row → WA, usable phone | Selected stored row `DraftId(21)` for Estimate #1 with a second posted sale and a decoy contact in the fixture. The row resolved the matching customer ID to synthetic recipient `910000000000`. With the first image generator returning sentinel bytes and native sharing unavailable, the sink captured an `Estimate-1.png` download request and a separate chat target, with no text fallback or canvas attempt. |
| Active Sales row → WA, no usable phone | The same selected row, with only the nonmatching contact available, resolved no recipient. The sink captured the same file request with no chat or text request. |
| Cancelled history row → View → preview WA | View reopened stored Estimate #1 with `<p>CANCELLED</p>` in the preview markup. When the HTML and canvas generators both failed, in that order, the sink captured one encoded `_blank` text request for the matching synthetic recipient, without a file probe, file request or separate chat. The literal comparison used the frozen text format: 21-Feb-2025, Synthetic Buyer, Synthetic A ×2 at ₹354 and Synthetic B ×1 at ₹56 as line amounts, loading ₹0, bill amount ₹410, paid ₹100 and latest due ₹-50 as of 01-Mar-2025. The text did not include a cancellation marker. |
| Denied routes | Manager row selection was denied; cancelled direct row WA was rejected before either image generator or any output sink was called. |

```sh
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_replay sales_output:: -- --nocapture
cd /Users/apple/ALM && cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-SALES-6e12f3a-focused:** [Transcript](../phase2-local/target/D-SALES-6e12f3a-focused.log): 3 passed, 0 failed, 0 ignored, 2 filtered out.
- **D-SALES-6e12f3a-offline:** [Transcript](../phase2-local/target/D-SALES-6e12f3a-offline.log): 369 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy with `-D warnings`, and locked offline build passed. Rust editor diagnostics timed out.
- **Not run / blocked:** Actual Sales-row UI, legacy runtime and cancellation marker in a rendered image were not checked by this replay. File bytes in the active-row test were a routing sentinel. No chat opened and no file was sent; actual device handoff remains owner-blocked under OPEN-005. OPEN-009 remains independent.

#### HTML PNG encoder selection offline replay

**D-PNG-33d9bd8 (development, scoped PASS).** Tested `33d9bd8b13c39556ad53b79a011d9c0e73efb7fe` on the development Mac. The [test-only encoder](../phase2-local/tests/milestone_d_replay/png_encoder.rs) models the [source-defined post-image-load branch](PHASE1_CASES.md#html-png-encoder-selection-not-run). The [caller replay](../phase2-local/tests/milestone_d_replay/png_output.rs) runs the existing Rust estimate and supplier PO handoff paths with synthetic records, controlled PNG encoders and in-memory output sinks. The primary and hand-drawn fallback fixtures have distinct bytes; neither is an image of the document.

| Case and control | Ordered helper calls and callback result (both callers) | Ordered caller actions after the helper callback |
| --- | --- | --- |
| L05-03 / L07-03: `toBlob` returns a Blob | `drawImage` → `toBlob("image/png")` → callback with the **same Blob object** (reference identity checked). No `toDataURL` or decode. | Estimate: probe → capture download of `Estimate-1.png`. PO: probe `o.png` → capture download of `Order-PO-001.png`. Probe and download bytes match the primary fixture; no fallback. |
| L05-03 / L07-03: `toBlob` absent | `drawImage` → `toDataURL("image/png")` → base64 decode → callback with `image/png` and bytes equal to the fixed primary fixture. No `toBlob` call. | Both callers took the same file routes as above with the exact decoded bytes; no caller fallback. |
| L05-04 / L07-03: `toBlob` calls back with `null` | `drawImage` → `toBlob("image/png")` → callback with `null`. No helper `toDataURL`, decode or second callback. The deliberate retry control failed before the retry was removed. | Estimate: separate hand-drawn canvas stub → its own `toDataURL("image/png")` → decode → probe → capture download of `Estimate-1.png` with the distinct fallback bytes. PO: one `_blank` text intent for the original Synthetic A order of 3 cases, with no second render, canvas, file probe or download. |

The PO caller requested the HTML render at width 760 once in each variant. File probes reported native sharing unavailable and both fixtures deliberately omitted a recipient. No share or separate chat request was allowed. The estimate's second-canvas failure was not injected by this encoder replay; [the existing estimate fallback slice](#inert-estimate-canvas-and-text-fallback) covers that case separately.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_replay png_ -- --nocapture --test-threads=1
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-PNG-33d9bd8-focused:** [Transcript](../phase2-local/target/D-PNG-33d9bd8-focused.log): 3 passed, 0 failed, 0 ignored, 5 filtered out. PASS for the named helper and caller branches only.
- **D-PNG-33d9bd8-offline:** [Transcript](../phase2-local/target/D-PNG-33d9bd8-offline.log): 372 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy (`-D warnings`) and locked offline build passed. Rust editor diagnostics timed out.
- **Not run / blocked:** This is branch behavior, not image fidelity. The frozen HTML was not served or executed; the Phase 1 runtime cases remain not run under OPEN-008. No chat was opened and no file was sent. Actual handoff remains owner-blocked under OPEN-005. OPEN-009 is independent and unchanged.

#### Standalone GST form and invoice actions

**D-GST-289dfaf (development, scoped PASS).** Tested `289dfaf8023d0b1c07e2058ae4231b79aa83329f` on the development Mac with synthetic records. Form state and the hard-delete confirmation were modeled in Rust tests. Save, invoice readback, cancellation, billing stock and customer ledger used the existing Rust fixture APIs. No production workflow changed.

**L06-06: GSTIN form behavior.** [Replay](../phase2-local/src/confirmation/tests/gst_form_replay.rs); source expectations: [input handler](../ALM_Business_Manager.html#L5421) and [initial control setup](../ALM_Business_Manager.html#L5575).

| Step | Buyer state / code, expected and observed | Place of supply, expected and observed | Buyer State / Code editable | Place of Supply State / Code editable | GSTIN editable | Length warning, expected and observed |
| --- | --- | --- | --- | --- | --- | --- |
| Reopen populated draft with recognized `27`; no input event | Kerala / `32` retained | Goa / `30` retained | No / No | Yes / Yes | Yes | None for the stored 15-character value; the padded, lowercase reopen control retained its raw text and warned at 17. |
| Enter recognized `27`, correct trimmed length | Maharashtra / `27` inferred | Maharashtra / `27` inferred | No / No | Yes / Yes | Yes | None. |
| Enter recognized `27`, wrong trimmed length | Maharashtra / `27` still inferred | Maharashtra / `27` still inferred | No / No | Yes / Yes | Yes | Warned at 14, independent of recognition. |
| Enter unrecognized `88`, correct trimmed length, on a separate copy of the prefilled form | Kerala / `32` retained | Goa / `30` retained | Yes / Yes | Yes / Yes | Yes | None. |
| Clear after recognized input | Maharashtra / `27` retained | Maharashtra / `27` retained | Yes / Yes | Yes / Yes | Yes | None; GSTIN empty. |

Modeled input uppercased the text without stripping padding; the input warning counted the trimmed value. Separately, Rust Save rejected the wrong-length value with `InvalidGstin` and emitted no invoice. The correct-length unknown prefix round-tripped through Rust Save/readback, retaining the caller-supplied `Inter` jurisdiction. Neither prefix recognition nor this Save check validates registration or establishes tax policy.

**L06-03: delete versus cancel.** [Replay](../phase2-local/src/confirmation/tests/gst_action_replay.rs); source expectations: [row actions](../ALM_Business_Manager.html#L5260) and [number suggestion](../ALM_Business_Manager.html#L5170). Each branch started from an independent copy with an active target numbered `700` and control invoice `699`. Billing stock for fixture products `1`, `2`, and `3` and named-customer ledger dues were read before and after each action.

| Action | Expected target | Observed Rust readback | Billing stock before → after (units) | Customer dues before → after | Modeled next number, observation only |
| --- | --- | --- | --- | --- | --- |
| Decline delete | Same active invoice | Full invoice unchanged, `cancelled=false`. | `[3, 4, 4]` → `[3, 4, 4]` | ₹342 → ₹342 | `701` |
| Confirm delete | Target absent | Test-only removal; real readback returned `NotFound` and emitted nothing. | `[3, 4, 4]` → `[3, 4, 4]` | ₹342 → ₹342 | `700` |
| Cancel invoice | Same invoice retained, flagged cancelled | Readback matched the full original record and totals except `cancelled=true`. | `[3, 4, 4]` → `[3, 4, 4]` | ₹342 → ₹342 | `701` |

The control invoice and ordinary customer ledger rows remained identical in all branches. The source-shaped number observation used the remaining records, including cancelled invoices; no subsequent invoice was issued and no reuse rule was approved. Legacy deletion persistence, tombstones and sync were not exercised.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::gst_ -- --nocapture --test-threads=1
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- **D-GST-289dfaf-focused:** [Transcript](../phase2-local/target/D-GST-289dfaf-focused.log): 6 passed, 0 failed, 0 ignored, 256 filtered out. Before the final replay, the harness failed on two padding assertions and an unsupported rounding fixture; the model and synthetic fixture were corrected without changing production code.
- **D-GST-289dfaf-offline:** [Transcript](../phase2-local/target/D-GST-289dfaf-offline.log): 378 passed, 0 failed, 2 ignored (subprocess workers). Formatting, locked offline all-target Clippy (`-D warnings`) and locked offline build passed. Rust editor diagnostics timed out.
- **Not run / blocked:** Frozen HTML remained unserved under OPEN-008. No browser, installed device, registration, numbering policy or accounting acceptance is implied.

#### Milestone D handoff rerun

**Scoped local development evidence** at `ab376e9c9f7711ed2691e0c7b227ad56d70146c1`. See the [coverage crosswalk](MILESTONE_D_COVERAGE.md#handoff-rerun-dispositions).

| Run ID / log | Observed |
| --- | --- |
| [D-HANDOFF-ab376e9-focused](../phase2-local/target/D-HANDOFF-ab376e9-focused.log) | 10 passed, 0 failed, 0 ignored: `l18_04` (1), `milestone_d_replay` (8, one joined pre-raster workflow plus separate encoder/routing tests), `milestone_d_structured` (1). |
| [D-HANDOFF-ab376e9-offline](../phase2-local/target/D-HANDOFF-ab376e9-offline.log) | 378 passed, 0 failed, 2 ignored. The green regression suite does not establish a full handoff PASS. |
| [D-HANDOFF-ab376e9-gst-guard](../phase2-local/target/D-HANDOFF-ab376e9-gst-guard.log) | 1 passed, 0 failed, 0 ignored, 261 filtered out. Ordinary GST negative control only: asserted `UnsupportedRounding` and no output. |

Replay commands:

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured --test milestone_d_replay --test l18_04 -- --nocapture --test-threads=1
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
cd /Users/apple/ALM && cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::l06_01::l06_01_unrepresentable_taxable_rate_emits_nothing -- --exact --nocapture
```

- **End-to-end, structured exports and reorder setting only:** The Owner changed the reorder default from 5 to 13, reopened the source store, generated Sales CSV and SpreadsheetML from C's cancelled bill and an active control, and saved the backup before restoring. The populated store also held a separate receipt. The test restored to an absent destination, reopened without reseeding, and regenerated both exports. Assertions checked date-sorted CSV rows with Mode/Pack, stored-order SpreadsheetML Sales rows without those columns, first-line totals and paid amounts, and survival of IDs, nested crate components, and the receipt. Before and after restore, an Owner product save with the reorder field blank reopened with level 13. On the source store the Manager received no CSV, SpreadsheetML or backup output and could not restore or modify the setting; applying the setting was denied before and after restore.
- **Retained structured artifacts:** [source.json](../phase2-local/target/structured-d-1119-1795266188096201000/source.json), [backup.json](../phase2-local/target/structured-d-1119-1795266188096201000/backup.json), [restored.json](../phase2-local/target/structured-d-1119-1795266188096201000/restored.json), [sales.csv](../phase2-local/target/structured-d-1119-1795266188096201000/sales.csv) and [regenerated-sales.csv](../phase2-local/target/structured-d-1119-1795266188096201000/regenerated-sales.csv), [workbook.xls](../phase2-local/target/structured-d-1119-1795266188096201000/workbook.xls) and [regenerated-workbook.xls](../phase2-local/target/structured-d-1119-1795266188096201000/regenerated-workbook.xls). `cmp` found exact matches for both original versus regenerated export pairs; the content and restored control assertions above went beyond byte equality.
- **Separate SQLite pre-raster replay:** The joined workflow produced estimate HTML and reconstructed SVG, captured inert Print/PDF/share/clipboard intents, checked the exact ordinary GST projection, and verified scoped archive restore readback. The CSV was copied, not regenerated. Provisional Manager output contained no restricted markers; restricted output attempts and the SQLite backup helper call as Manager were denied. No artifacts were retained from this nonraster replay. Encoder and routing tests ran separately from the joined workflow.
- **Separate `l18_04` identity replay:** Restored profile settings from an archive with empty sales and bound them to in-memory bills to check estimate markup, canvas identity lines, and standalone GST header markup. This was not full bill recovery.
- **Unsupported / not run:** Regenerating estimates, GST, PO and other outputs from the same reopened populated store was not supported or run. No passing helper was substituted for that integration step. Separately, the original standalone L06-03 fixture at an inclusive rate of 10,500 paise and 18% GST failed with `UnsupportedRounding`; `289dfaf` replaced it with the exact 11,800-paise fixture. The original is excluded and unsupported, was not tested in this handoff, and is not covered by the ordinary GST guard.

OPEN-008 still gates the legacy walkthrough, and OPEN-005 still gates actual device outputs and handoff. No full application restore, accounting sign-off, acceptance, or phase completion is claimed.

#### Milestone D same-store estimate recovery

**Scoped development PASS** at `17fb557c9e68e35c1e45f8c9cbb536884952b862` (renderer refactor `1b07f6b`). This closes only the estimate HTML regeneration gap recorded in the historical `ab376e9` handoff. The joined structured test rendered from the populated source, backed it up, dropped the origin fixture and source handle, then restored and freshly reopened the JSON without reseeding. It regenerated the estimate from the reopened records and saved profile, not cached HTML. Estimate rendering is read-only and does not restore posting authority.

| Check | Expected and observed |
| --- | --- |
| Cancelled C bill | Invoice #1, 21-Feb-2025, Synthetic Buyer, `CANCELLED`; A × 2 at ₹354.00 for the row and B × 1 at ₹56.00 for the row; bill ₹410.00, paid ₹100.00, latest balance ₹-50.00 as of 01-Mar-2025. FSSAI `A<&>` was HTML-escaped; GSTIN was hidden by the saved profile. |
| Independent controls | In a disposable control store, changing the linked receipt to ₹70 yielded a latest balance of ₹-70.00; flipping the profile flags hid FSSAI and displayed the escaped GSTIN. In another control, assigning the active bill to the same account changed the cancelled estimate’s latest balance to ₹-42.00. Missing, duplicate, or dangling links failed closed. The supported scope uses an explicit zero opening balance; fractional latest balances and nonzero opening balances remain unsupported. Older unscoped v1 JSON remained readable but did not provide an estimate. |
| Access and read-only behavior | Manager received exactly `AccessDenied` for estimate and backup before and after restore. Estimate reads left both the disk state and the in-memory backup unchanged. |

The test independently checked the case anchors in both HTML outputs; `cmp` confirmed an exact HTML match. Retained evidence: [estimate.html](../phase2-local/target/structured-d-54111-1795267841077953000/estimate.html), [regenerated-estimate.html](../phase2-local/target/structured-d-54111-1795267841077953000/regenerated-estimate.html), [backup.json](../phase2-local/target/structured-d-54111-1795267841077953000/backup.json), and [restored.json](../phase2-local/target/structured-d-54111-1795267841077953000/restored.json).

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured --test l18_04 -- --nocapture --test-threads=1
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [D-ESTIMATE-17fb557-focused](../phase2-local/target/D-ESTIMATE-17fb557-focused.log): 2 passed, 0 failed, 0 ignored (one joined structured workflow and the existing separate `l18_04` identity replay).
- [D-ESTIMATE-17fb557-offline](../phase2-local/target/D-ESTIMATE-17fb557-offline.log): 378 passed, 0 failed, 2 ignored. Build, formatting, and all-target Clippy passed; Rust LSP timed out.

At `17fb557`, same-store GST and PO regeneration were **not run**. See the ordinary GST follow-up below. The original standalone GST fixture (10,500 paise inclusive at 18%) remains unsupported. OPEN-008 and OPEN-005 still gate the legacy walkthrough and actual device outputs and handoff. This is not a full restore, accounting sign-off, acceptance, or phase completion.

#### Milestone D same-store ordinary GST recovery

**Scoped L06-01 / L19-01 development PASS** at `a3f3af989dc0ce141284a07a6a92e4e37713a355` (shared calculator `7150513`). The structured test generated a typed ordinary GST document, backed up the store, dropped the source, then restored and reopened the JSON. It regenerated the document from the saved sale and ordered tax metadata, not from saved calculated outputs, a catalog lookup, or a replay of the sale.

The source and regenerated documents independently matched the Milestone C case: cancelled invoice #1, 21-Feb-2025, Synthetic Buyer; A × 2 for ₹354 and B × 1 for ₹56. Total ₹410, taxable ₹350, GST ₹60, CGST and SGST ₹30 each, IGST ₹0.

| Line | HSN | GST rate | Taxable | GST | CGST | SGST |
| --- | --- | --- | --- | --- | --- | --- |
| A | `22029920` | 18% | ₹300 | ₹54 | ₹27 | ₹27 |
| B | `21069099` | 12% | ₹50 | ₹6 | ₹3 | ₹3 |

**Controls:** Manager requests for known and unknown sales returned `AccessDenied`. The same cancelled sale without tax metadata returned `MissingTax`. An archived second-line rate of 1,201 basis points returned `UnsupportedRounding` with unchanged sale totals. Malformed positions, lines, or totals were invalid. The rejected cases produced no output. Both successful and rejected requests left the store file and serialized in-memory backup unchanged.

`cmp` confirmed an exact match between [gst.json](../phase2-local/target/structured-d-23970-1795269290231793000/gst.json) and [regenerated-gst.json](../phase2-local/target/structured-d-23970-1795269290231793000/regenerated-gst.json). Retained recovery files: [backup.json](../phase2-local/target/structured-d-23970-1795269290231793000/backup.json) and [restored.json](../phase2-local/target/structured-d-23970-1795269290231793000/restored.json).

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured --test milestone_c_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [D-ORD-GST-focused](../phase2-local/target/D-ORD-GST-focused.log): 2 passed (Milestones C and D), 0 failed, 0 ignored.
- [D-ORD-GST-offline](../phase2-local/target/D-ORD-GST-offline.log): 380 passed, 0 failed, 2 ignored. Formatting, all-target Clippy, and build passed; Rust LSP timed out.

Same-store PO regeneration was **not run at `a3f3af9`**; see the PO follow-up below. The separate standalone ₹105 inclusive fixture at 18% remains unsupported. OPEN-008 and OPEN-005 remain in force. This is local typed JSON evidence only, not actual print or device evidence, accounting sign-off, or phase acceptance.

#### Milestone D same-store purchase-order recovery

**Scoped L07-03 / L19-01 development PASS** at `68c661a68fd6a13e10ef6ca1c15fa822d378fbe8` (renderer `fae3b7e`). After dropping the Milestone B and C fixtures, the structured test restored from backup and freshly reopened the store. It regenerated supplier HTML and internal PO readback from saved records, without replaying receipts or using cached markup. The store is a read model, not posting authority.

- **Supplier HTML:** Independent golden checks on both outputs confirmed original quantities of 12 and 9 cases and MRPs of ₹67.50 and ₹89.50, rendered as ₹67.5 and ₹89.5. The only total was 21 cases; no order rates, receipt progress, or monetary total appeared.
- **Internal readback:** Ordered/received/outstanding quantities were A 12/8/4 and B 9/5/4; cancelled quantities were zero. Receipt entries were unchanged across restore and retained append order: Feb 12, then Feb 11.
- **Access and state:** Manager requests for known and unknown POs returned `AccessDenied` with no output. Readback and rendering left state and persisted bytes unchanged.

`cmp` matched both artifact pairs exactly: [purchase-order.html](../phase2-local/target/structured-d-15409-1795271320015425000/purchase-order.html) and [regenerated-purchase-order.html](../phase2-local/target/structured-d-15409-1795271320015425000/regenerated-purchase-order.html); [purchase-order-readback.txt](../phase2-local/target/structured-d-15409-1795271320015425000/purchase-order-readback.txt) and [regenerated-purchase-order-readback.txt](../phase2-local/target/structured-d-15409-1795271320015425000/regenerated-purchase-order-readback.txt). Retained recovery files: [backup.json](../phase2-local/target/structured-d-15409-1795271320015425000/backup.json) and [restored.json](../phase2-local/target/structured-d-15409-1795271320015425000/restored.json).

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured --test milestone_b_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [D-PO-RESTORE-68c661a-focused](../phase2-local/target/D-PO-RESTORE-68c661a-focused.log): 4 passed (Milestone B and structured D: 2 each), 0 failed, 0 ignored.
- [D-PO-RESTORE-68c661a-offline](../phase2-local/target/D-PO-RESTORE-68c661a-offline.log): 384 passed, 0 failed, 2 ignored. All-target Clippy and build passed. The initial format check failed; formatting was corrected and the final check passed. Rust LSP timed out.

The standalone ₹105 inclusive GST fixture at 18% remains unsupported. OPEN-008 and OPEN-005 remain in force; no actual printing, PDF creation, or delivery was tested. No accounting or phase acceptance is claimed.

#### Milestone D integrated offline handoff

**Scoped development PASS** at `8ba8334a5df43faecf3e7fe57fe117de70e33536`. The [existing structured replay](../phase2-local/tests/milestone_d_structured.rs) populated the read model with the synthetic Milestone C sale and customer receipt, the active export control, the Milestone B partially received PO and its receipts, and Owner settings. It dropped both origin fixtures after capturing typed records. All five source outputs came from that populated store. The replay saved one recovery backup, dropped the source store handle, restored into an absent destination, and regenerated all five outputs from the reopened store without reseeding, reposting, or using cached documents. Backup calls used for immutability assertions and separate negative-control restores are not additional inputs to the joined restore.

| Output | Case expectation checked in the joined run | Source / regenerated artifact |
| --- | --- | --- |
| Sales CSV (L19-03) | Date-sorted records with Mode and Pack. Cancelled invoice #1 retained both item rows at ₹354 and ₹56, with ₹410 total and ₹100 paid only on the first row. The active control retained its piece and crate quantities. | [Source](../phase2-local/target/structured-d-31601-1795273429199641000/sales.csv) / [regenerated](../phase2-local/target/structured-d-31601-1795273429199641000/regenerated-sales.csv) |
| SpreadsheetML (L19-03) | Products, Customers, Sales and Stock tabs; Sales retained stored order, omitted Mode and Pack, and preserved cancellation and first-line totals. | [Source](../phase2-local/target/structured-d-31601-1795273429199641000/workbook.xls) / [regenerated](../phase2-local/target/structured-d-31601-1795273429199641000/regenerated-workbook.xls) |
| Cancelled estimate HTML (L05-01/L18-04) | Estimate #1 dated 21-Feb-2025 retained its cancellation marker, ₹410 total, ₹100 paid, and latest balance of ₹-50 after the linked customer receipt. The reopened profile displayed escaped FSSAI and hid GSTIN as configured. | [Source](../phase2-local/target/structured-d-31601-1795273429199641000/estimate.html) / [regenerated](../phase2-local/target/structured-d-31601-1795273429199641000/regenerated-estimate.html) |
| Ordinary GST (L06-01) | Cancelled invoice #1 dated 21-Feb-2025 retained ₹410 total, ₹350 taxable, ₹30 each CGST and SGST, and HSN groups `22029920` and `21069099`. The retained artifact is a typed document serialized to JSON. | [Source](../phase2-local/target/structured-d-31601-1795273429199641000/gst.json) / [regenerated](../phase2-local/target/structured-d-31601-1795273429199641000/regenerated-gst.json) |
| Supplier PO HTML (L07-03) | `PO-001` retained original supplier quantities of 12 and 9 cases and MRPs of ₹67.50 and ₹89.50, without purchase rates, receipt progress or monetary total. Internal progress remained 12/8/4 and 9/5/4 (ordered/received/outstanding). | [Source](../phase2-local/target/structured-d-31601-1795273429199641000/purchase-order.html) / [regenerated](../phase2-local/target/structured-d-31601-1795273429199641000/regenerated-purchase-order.html) |

`cmp` confirmed that all five source/regenerated pairs matched byte for byte. Retained [backup](../phase2-local/target/structured-d-31601-1795273429199641000/backup.json), [reopened store](../phase2-local/target/structured-d-31601-1795273429199641000/restored.json), and [restored PO progress and receipt readback](../phase2-local/target/structured-d-31601-1795273429199641000/regenerated-purchase-order-readback.txt) are local synthetic artifacts. The restored reorder default was also exercised: a product saved with a blank reorder setting reopened at level 13. Manager requests received no restricted output: CSV and SpreadsheetML denials were exercised on the source store, and estimate, ordinary GST, PO and backup denials on the reopened store. CSV and SpreadsheetML Manager requests were not repeated after restore in this focused test.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured structured_exports_survive_fresh_recovery -- --exact --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [D-JOINED-8ba8334-focused](../phase2-local/target/D-JOINED-8ba8334-focused.log): 1 passed, 0 failed, 0 ignored, 1 filtered out.
- [D-JOINED-8ba8334-offline](../phase2-local/target/D-JOINED-8ba8334-offline.log): 384 passed, 0 failed, 2 ignored.

The separate image encoder and output-routing tests are regressions, not stages of the joined recovery. No raster PNG, image fidelity, physical print, PDF creation, or delivery is established by the joined run. The standalone ₹105 inclusive GST fixture at 18% remains unsupported. OPEN-008 gates legacy execution and OPEN-005 gates actual device handoff. No phase or accounting acceptance is claimed. `bridge.toml` was not changed.

#### Milestone D reopened-store Manager export denial

**Scoped L19-03 / R-5 development PASS** at `c7ded1e5dc5c66010db91789118acf69315743df`. In the same reopened populated store used for Owner regeneration, Manager requests for Sales CSV and SpreadsheetML each returned exactly `Err(AccessDenied)`, with no export payload. The Owner requests succeeded on that same store and retained both the pre-backup equality controls and the expected-content checks. The [original `8ba8334` run](#milestone-d-integrated-offline-handoff) still documents source-store-only Manager export checks; this follow-up does not change its evidence.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured structured_exports_survive_fresh_recovery -- --exact --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [D-EXPORT-DENIAL-c7ded1e-focused](../phase2-local/target/D-EXPORT-DENIAL-c7ded1e-focused.log): 1 passed, 0 failed, 0 ignored, 1 filtered out. [Retained replay artifacts](../phase2-local/target/structured-d-33987-1795273742034799000/).
- [D-EXPORT-DENIAL-c7ded1e-offline](../phase2-local/target/D-EXPORT-DENIAL-c7ded1e-offline.log): 384 passed, 0 failed, 2 ignored. Formatting and the locked offline build passed; Rust LSP timed out.

This verifies local export denial only. Hosted authorization, device isolation and phase acceptance remain open; OPEN-008 and OPEN-005 are unchanged.

#### Manual Cash Book close across month end

**L15-01 / L15-02 scoped development PASS** at `1b83700649962ea2e91888eb280b6c3f3c4d720b`. The [runnable Rust replay](../phase2-local/tests/l15_cashbook.rs) compared the existing system day projection with disposable in-memory manual entries. The [Cash Book source](../ALM_Business_Manager.html#L8432) was read as text only. Expected and observed figures matched in both tables; all amounts are rupees.

| Date and system entry kinds | System Cash / Online, exact → rounded | Manual Cash / Paytm / PhonePe before copy | Manual less rounded system Cash / Online, displayed |
| --- | --- | --- | --- |
| 28-Feb-2025: one Cash bill part-payment | 100.51 / 0.00 → 101 / 0 | 90.00 / 8.00 / 7.00 | -11 / +15 |
| 01-Mar-2025: separate Cash and Online customer receipts | 21.49 / 50.50 → 21 / 51 | 88.00 / 9.00 / 16.00 | +67 / -26 |

**Use system figures** copied the March buckets to Cash 21.00 and Paytm 51.00, cleared PhonePe from 16.00 to 0.00, and preserved Goods 40.01, Miscellaneous 50.02, Salary 60.03 and Debt 70.04. The stored row did not change until Save, which retained its ID. A blank date returned `MissingDate` without inserting a row. Declining deletion preserved the saved row; confirming removed only that row, leaving the other March 1 row and the February row intact. The posted sale, both dated receipts, and customer ledger stayed unchanged; the customer closing balance remained ₹63.50. A deliberate test control omitting the PhonePe clear failed before that clear was restored.

| Month checkpoint | Rows | Goods | Miscellaneous | Salary | Debt (separate) | Income | Expenses | Net |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| February | 1 | 12.01 | 23.02 | 34.03 | 45.04 | 105.00 | 69.06 | 35.94 |
| March, copy not yet saved | 2 | 41.02 | 52.04 | 63.06 | 74.08 | 239.00 | 156.12 | 82.88 |
| March, after Save | 2 | 41.02 | 52.04 | 63.06 | 74.08 | 198.00 | 156.12 | 41.88 |
| March, after confirmed Delete | 1 | 1.01 | 2.02 | 3.03 | 4.04 | 126.00 | 6.06 | 119.94 |

Expenses include Goods, Miscellaneous and Salary only. Debt did not enter expenses or net. Monthly values are exact model readbacks, not rendered KPIs or Reports P&L totals.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l15_cashbook -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L15-1b83700-focused](../phase2-local/target/L15-1b83700-focused.log): 1 passed, 0 failed, 0 ignored.
- [L15-1b83700-offline](../phase2-local/target/L15-1b83700-offline.log): 385 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and build passed; Rust LSP timed out.

**Unsupported / not run:** Online payment made on a bill remains unsupported in the local fixture; a standalone Online receipt is not evidence for that path. This replay did not establish browser form or storage behavior, persisted manual rows across restart, tombstones, sync, hosted authorization, device isolation or accounting acceptance. Legacy execution remained gated by OPEN-008.

#### Owner bill payment mode in Cash Book

**L03-02 / L04-02 / L14-01 / L15-01 scoped development PASS** at `9fc4ad8098c2dc2222b78013a02d3bdd942a2ee5`. The [paired replay](../phase2-local/src/confirmation/tests/customer_accounts/cashbook_scope.rs) used independent synthetic fixtures identical except for the Owner-selected mode. Confirmation saved the approved mode. The payment appeared once as a bill entry on 21-Feb-2025, not as a standalone receipt. Expected and observed figures matched below; the first pair is exact paise and the second is rounded rupees.

| Fixture | Bill-date Cash / Online before cancellation | Bill-date Cash / Online after cancellation | Receipt-date Cash / Online before and after cancellation |
| --- | --- | --- | --- |
| Cash bill payment | `75 / 0` → `1 / 0` | `0 / 0` → `0 / 0` | `0 / 50` → `0 / 1` |
| Online bill payment | `0 / 75` → `0 / 1` | `0 / 0` → `0 / 0` | `0 / 50` → `0 / 1` |

Both fixtures had a separate 50-paise Online receipt dated 01-Mar-2025. Before cancellation the ledger showed a 75-paise bill credit and a closing balance of zero; after cancellation only the standalone receipt remained and the ledger closed at -50 paise. Replaying the same approval did not duplicate the posting; a mode-only change with the same request ID returned `RequestConflict`. Manager denials were checked without changing provisional draft behavior. The focused run also checked Online approval round-trip through the pending codec and SQLite client restart after a lost response. Older named snapshots still decode as Cash.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --offline --locked --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib named_ -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L15-MODE-9fc4ad8-focused](../phase2-local/target/L15-MODE-9fc4ad8-focused.log): 13 passed, 0 failed, 0 ignored, 256 filtered out.
- [L15-MODE-9fc4ad8-offline](../phase2-local/target/L15-MODE-9fc4ad8-offline.log): 388 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and build passed; Rust LSP timed out.

The historical `1b83700` replay did not exercise an Online bill payment; its original limitation stands. This follow-up covers only the synthetic Owner named-bill path. Hosted authorization, device isolation, legacy runtime (OPEN-008) and accounting acceptance remain open.

#### Cash Book signed inputs and numeric rounding

**L15-01 / L15-02 scoped development PASS** at `c32eafb258c07b8a322bd5e76f129e4c002cb513`. The [test-only replay](../phase2-local/src/confirmation/tests/l15_cashbook_numeric_replay.rs) exercised the [numeric case expectations](PHASE1_CASES.md#cash-book-day-close-comparison-not-run) using existing Rust projections and manual-row APIs. No production code or payment-entry validation changed.

| Independent fixture | Expected and observed count | Exact Cash / Online (paise) | Rounded Cash / Online (rupees) |
| --- | ---: | ---: | ---: |
| Signed history | 4 | 250 / -150 | 3 / -1 |
| Two 25-paise standalone entries per bucket | 4 | 50 / 50 | 1 / 1 |

The signed day counted the 175-paise Cash bill payment and the same-date standalone receipts of +75 paise Cash, -150 paise Online and zero Online, each once. The zero-paid bill and the seeded -125-paise bill contributed neither amount nor count. The normal APIs still rejected a negative bill-paid submission and a zero standalone receipt; only the test seeded those historical values directly.

With the 25-paise fixture fixed, these manual comparisons used the rounded system figures, summed Paytm and PhonePe before subtraction, and rounded only the resulting differences:

| Entered Cash / Paytm / PhonePe (paise) | Expected Cash / Online difference (rupees) | Observed |
| --- | ---: | ---: |
| 150 / 25 / 24 | +1 / -1 | +1 / -1 |
| 49 / 75 / 75 | -1 / +1 | -1 / +1 |
| 50 / 25 / 25 | 0 / 0 | 0 / 0 |
| 100 / 60 / 40 | 0 / 0 | 0 / 0 |

Discarding the detached draft and reopening the saved row retained the original `111 / 222 / 333` paise. Explicit Save retained the same row identity and stored `149 / 76 / 73` paise as separate fields rather than the rounded comparison values. These are numeric checks only; signs and unsigned-zero rendering, browser cancellation and durable browser storage were not exercised. Legacy execution remains gated by OPEN-008 and accounting acceptance remains open.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l15_cashbook_numeric_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L15-NUMERIC-c32eafb-focused](../phase2-local/target/L15-NUMERIC-c32eafb-focused.log): 1 passed, 0 failed, 0 ignored, 269 filtered out.
- [L15-NUMERIC-c32eafb-offline](../phase2-local/target/L15-NUMERIC-c32eafb-offline.log): 389 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and build passed; Rust LSP timed out.

#### Sales history filters and drilldown inputs

**L04-03 / L04-04: PASS (development only)** at Rust commit `1c1cf9a3f1f613dbca8fb1fe89f402906af4bbea`. One [offline replay](../phase2-local/src/confirmation/tests/l04_sales_history_replay.rs) used an in-memory `ConfirmationFixture` and a test-only Sales projection traced to [the case expectations](PHASE1_CASES.md#L149) and [drilldown expectations](PHASE1_CASES.md#L359). Fixed Today: `2025-03-15`. Bill IDs below are fixture draft IDs; the posting sequence `41, 12, 73, 36, 24, 58` stands in for creation timestamps. Document dates deliberately disagree with that sequence. Separately dated customer receipts have replay IDs assigned by append position. The projection resolves stable fixture party names by customer ID; it does not cover historical name changes.

Every observed sequence and amount matched the literal expectation. The active column applies to **both** Profit and Collected; the receipt column applies only to Collected. Amounts are exact paise, ordered as **Sales / bill paid / receipt paid / Collected / Est. Profit**.

| Filter | Sales row IDs (ordered) | Active bill IDs (ordered) | Matched receipt IDs (ordered inputs) | Expected and observed exact paise |
| --- | --- | --- | --- | --- |
| Today | 58, 24, 36 | 58, 36 | 4 | 2548 / 149 / 151 / 300 / 998 |
| This Month (no upper cutoff) | 58, 24, 36, 73, 41 | 58, 36, 73, 41 | 1, 2, 4, 5, 6, 7 | 6145 / 447 / 499 / 946 / 2445 |
| All | 58, 24, 36, 73, 12, 41 | 58, 36, 73, 12, 41 | 1, 2, 3, 4, 5, 6, 7 | 7194 / 522 / 550 / 1072 / 2894 |
| Custom Mar 1–15, inclusive | 58, 24, 36, 73 | 58, 36, 73 | 1, 2, 4, 6, 7 | 4047 / 298 / 450 / 748 / 1547 |
| Custom start only, Mar 10 | 58, 24, 36, 41 | 58, 36, 41 | 1, 2, 4, 5, 6 | 4646 / 298 / 449 / 747 / 1896 |
| Custom end only, Mar 15 | 58, 24, 36, 73, 12 | 58, 36, 73, 12 | 1, 2, 3, 4, 6, 7 | 5096 / 373 / 501 / 874 / 1996 |
| Reversed custom bounds | none | none | none | 0 / 0 / 0 / 0 / 0 |
| Mar 1–15, party `gRoVe` | 36, 73 | 36, 73 | 1, 6, 7 | 2548 / 298 / 250 / 548 / 998 |
| Mar 1–15, item `LiMe` | 58, 24, 73 | 58, 73 | none | 2998 / 149 / 0 / 149 / 1098 |
| Mar 10 only | none | none | 1, 2, 6 | 0 / 0 / 249 / 249 / 0 |
| Mar 10 only, party `gRoVe` | none | none | 1, 6 | 0 / 0 / 200 / 200 / 0 |

On Today, cancelled bill `24` remained visible with a saved 1248-paise remainder and a zero shown balance; it was excluded from the active totals and inputs. The active packet count was 2. Linked bill `36` used the current Grove ledger balance of 3849 paise, not its own 900-paise remainder. Guest bill `58` showed its own 1499-paise remainder. The Manager profit request returned `Err(AccessDenied)` without a payload at the test projection boundary; the reads did not change fixture state.

For Mar 1–15, Collected detail sorted in this order by document date then synthetic creation order: receipt `4` (151p), bill `36` (149p), receipt `6` (51p), receipt `2` (49p), receipt `1` (149p), receipt `7` (50p), bill `73` (149p). The test asserted the following fixture display strings separately from the exact amounts:

| Output | Exact paise | Expected and observed local rounded display |
| --- | --- | --- |
| Collected tile: bills / receipts / total | 298 / 450 / 748 | ₹3 / ₹5 / ₹7 |
| Collected detail: Cash / Online / total | 397 / 351 / 748 | ₹4 / ₹4 / ₹7 |
| Collected detail rows in the order above | 151 / 149 / 51 / 49 / 149 / 50 / 149 | ₹2 / ₹1 / ₹1 / ₹0 / ₹1 / ₹1 / ₹1 |
| Est. Profit: revenue / frozen cost / profit | 4047 / 2500 / 1547 | ₹40 / ₹25 / ₹15 |

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l04_sales_history_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L04-HISTORY-1c1cf9a-focused](../phase2-local/target/L04-HISTORY-1c1cf9a-focused.log): 1 replay passed, 0 failed, 0 ignored, 270 filtered out.
- [L04-HISTORY-1c1cf9a-offline](../phase2-local/target/L04-HISTORY-1c1cf9a-offline.log): 390 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and build passed; editor diagnostics timed out.

The replay is limited to synthetic regular bills with known FIFO costs and local whole-rupee formatting. It does not exercise browser controls, rendered drilldowns, production authorization, or legacy display parity. The frozen HTML remained unserved under OPEN-008. Browser parity and accounting acceptance remain open.

#### Monthly Reports and customer ranking

**L16-01: PASS (development only)** at Rust commit `8f8f1092ef3a7917f5df23f271293446d0079d3c`. The [offline replay](../phase2-local/src/confirmation/tests/l16_monthly_reports_replay.rs) reuses the L04 Sales history and extends the L15 saved Cash Book fixture, preserving its counted Cash, Paytm and PhonePe amounts. The [test-only projection](../phase2-local/src/confirmation/tests/l16_reports_projection.rs) follows the [source-derived L16-01 expectations](PHASE1_CASES.md#L246); it is not a production Reports endpoint. With Today fixed to `2025-04-15`, the report offered November 2024 through April 2025, oldest first, from the calendar rather than transaction presence. This is a six-month table, not an interactive month picker.

Expected and observed matched throughout. Bill IDs are fixture draft IDs; receipt IDs are one-based append positions. Exact figures are **Sales / frozen cost / Gross Profit / Goods (cash) / Misc / Salary / Net**, in paise. Display figures are **bill count / Sales / Gross Profit / Goods (cash) / Other Expenses / Net**; frozen cost is a reconciliation input, not a displayed P&L column.

| Offered month | Active bill IDs | Saved Cash Book IDs | Receipt IDs excluded from P&L | Exact paise | Local rounded display |
| --- | --- | --- | --- | --- | --- |
| 2024-11 | none | none | none | 0 / 0 / 0 / 0 / 0 / 0 / 0 | 0 / ₹0 / ₹0 / — / ₹0 / ₹0 |
| 2024-12 | none | none | none | 0 / 0 / 0 / 0 / 0 / 0 / 0 | 0 / ₹0 / ₹0 / — / ₹0 / ₹0 |
| 2025-01 | none | none | 8 | 0 / 0 / 0 / 0 / 0 / 0 / 0 | 0 / ₹0 / ₹0 / — / ₹0 / ₹0 |
| 2025-02 | 12 | 0 | 3 | 1049 / 600 / 449 / 1201 / 2302 / 3403 / -5256 | 1 / ₹10 / ₹4 / ₹12 / ₹57 / ₹-53 |
| 2025-03 | 36, 41, 58, 73 | none | 1, 2, 4, 5, 6, 7 | 6145 / 3700 / 2445 / 0 / 0 / 0 / 2445 | 4 / ₹61 / ₹24 / — / ₹0 / ₹24 |
| 2025-04 | 80 | 1 | none | 15025 / 5000 / 10025 / 999 / 25 / 25 / 9975 | 1 / ₹150 / ₹100 / ₹10 / ₹1 / ₹100 |

Backdated bill `12` contributed to its February document month; bill `80` dated April 25 contributed to April despite the April 15 clock. Cancelled bill `24` contributed neither revenue nor cost. January's 100-paise receipt `8` affected its customer account but left the month's P&L at zero. Bill `81` dated October 20 was outside the offered months but still contributed to all-time ranking.

April Net was calculated as `10025 - 25 - 25 = 9975` paise before rounding. Gross Profit and Other Expenses displayed as ₹100 and ₹1, but Net displayed as ₹100, not ₹99. Goods (cash) of 999 paise displayed as ₹10 separately and was not deducted again.

| All-time rank by stored name | Contributing bill IDs (customer ID) | Exact paise | Local rounded display |
| --- | --- | ---: | ---: |
| Synthetic Grove | 36, 41, 73 (`grove`); 80 (`same-name`) | 19671 | ₹197 |
| Synthetic Ancestor | 81 (`ancestor`) | 15025 | ₹150 |
| Synthetic Guest | 58 (unlinked) | 1499 | ₹15 |
| Synthetic Orchard | 12 (`orchard`) | 1049 | ₹10 |

The two Synthetic Grove accounts remained separate: ledger closing and customer due each read back as 3849 paise for `grove` and 14925 paise for `same-name`. Manager received `Err(AccessDenied)` at the test projection boundary, before any report payload was assembled. The report reads left the Sales and Cash Book fixtures unchanged.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l16_01_monthly_reports_synthetic_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L16-REPORTS-8f8f109-focused](../phase2-local/target/L16-REPORTS-8f8f109-focused.log): 1 passed, 0 failed, 0 ignored, 271 filtered out.
- [L16-REPORTS-8f8f109-offline](../phase2-local/target/L16-REPORTS-8f8f109-offline.log): 391 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Browser rendering, hosted role authorization, legacy parity and accounting acceptance were not established by this replay.

#### Dead stock cutoff across midnight and DST

**L16-02: PASS (development only)** at `5f3b55be739c03b4737502f752c50a57ff57b3b7`. The [test-only Rust replay](../phase2-local/tests/l16_02_replay.rs) models the [L16-02 source rule](PHASE1_CASES.md#L247) for these clock windows: derive `todayISO()` from the local clock; parse that date at UTC midnight; use local `getDate()`/`setDate()` to shift back 30 calendar days; take the date from the shifted UTC ISO string. A separate [native Date probe](../phase2-local/tests/l16_02_date_probe.mjs) agreed on all local dates and shifted instants under Node `v24.20.0`, tzdata `2026c`.

| Zone | Frozen clock (UTC) | Local `todayISO()` | Shifted instant (UTC) | Cutoff (expected = observed) | Expected eligible IDs | Observed eligible IDs |
| --- | --- | --- | --- | --- | --- | --- |
| Asia/Kolkata | 2024-11-03T18:29:59Z | 2024-11-03 | 2024-10-04T00:00:00Z | 2024-10-04 | 1, 4, 5, 8 | 1, 4, 5, 8 |
| Asia/Kolkata | 2024-11-03T18:30:00Z | 2024-11-04 | 2024-10-05T00:00:00Z | 2024-10-05 | 1, 2, 4, 5, 8 | 1, 2, 4, 5, 8 |
| America/New_York | 2024-11-03T05:59:59Z | 2024-11-03 | 2024-10-04T00:00:00Z | 2024-10-04 | 1, 4, 5, 8 | 1, 4, 5, 8 |
| America/New_York | 2024-11-03T06:00:00Z | 2024-11-03 | 2024-10-04T00:00:00Z | 2024-10-04 | 1, 4, 5, 8 | 1, 4, 5, 8 |
| America/New_York | 2024-11-04T12:00:00Z | 2024-11-04 | 2024-10-04T23:00:00Z | 2024-10-04 | 1, 4, 5, 8 | 1, 4, 5, 8 |

The Kolkata pair straddled local midnight. The New York transition pair straddled fall-back: the clock offset changed from UTC-04:00 to UTC-05:00, but the parsed date-only anchor was still UTC-04:00 in both runs. On November 4 the parsed anchor was UTC-05:00 and the shifted instant was in UTC-04:00. Subtracting 30 UTC days from that anchor instead gives `2024-10-05`, which would incorrectly admit product `2` for that run.

Stocked products `1`, `2`, `3` and `9` had last active sale document dates October 3, 4, 5 and 6, respectively. Equality was excluded: `2` did not qualify at the October 4 cutoff and `3` did not qualify at the October 5 cutoff. Product `2` also had an October 1 bill created on November 2, later than its October 4 bill; the later-created bill did not determine the last sale date. Reversing sale iteration produced the same IDs at every clock. The positive-stock controls `4` (never sold), `5` (only a cancelled November 1 sale) and `8` (only an undated active sale) qualified. Products `6` and `7`, with on-hand `0` and `-1`, did not qualify.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l16_02_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
cd /Users/apple/ALM && TZ=Asia/Kolkata node /Users/apple/ALM/phase2-local/tests/l16_02_date_probe.mjs
cd /Users/apple/ALM && TZ=America/New_York node /Users/apple/ALM/phase2-local/tests/l16_02_date_probe.mjs
```

- [L16-DEAD-5f3b55b-focused](../phase2-local/target/L16-DEAD-5f3b55b-focused.log): 1 passed, 0 failed, 0 ignored.
- [L16-DEAD-5f3b55b-offline](../phase2-local/target/L16-DEAD-5f3b55b-offline.log): 392 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and offline build passed. Rust editor diagnostics timed out; no JavaScript language server was installed.
- Native Date cross-checks passed: [Kolkata](../phase2-local/target/L16-DEAD-5f3b55b-node-kolkata.log) and [New York](../phase2-local/target/L16-DEAD-5f3b55b-node-new-york.log).

The replay used seeded on-hand values and checked selection, not stock derivation, valuation, report rendering, or cross-platform timezone parity. The frozen HTML remained unchanged and unserved under OPEN-008; legacy browser parity and accounting acceptance were not established.

#### Dead stock cancellation, valuation, and identity

**L16-03 / L16-04 / L16-05: PASS (development only)** at `c6ede1f9875e6d800b8eaa1e7a37c8e013d0d5ed`. One [offline replay target](../phase2-local/tests/l16_dead_stock_replay.rs) ran three [case assertions](../phase2-local/tests/l16_dead_stock_replay/cases.rs) against a shared [test-only report model](../phase2-local/tests/l16_dead_stock_replay/model.rs). It reused the verified L16-02 cutoff `2024-10-04` as a fixture input and reran the original cutoff test separately in the same focused command. The [source-derived cases](PHASE1_CASES.md#L248) describe the frozen report branches; no app path was run. Quantities below are packets; amounts are rupees.

**L16-03: cancellation and undo.** Product `p` opened at 5 packets with current buy rate ₹4. `old-bill` was dated `2024-10-03` for 1 packet; `recent-bill` was dated `2024-10-05` for 2 packets. Undo toggled the cancellation flag on the same seeded bill. It did not invoke an operator action or posting API.

| History | Expected last active / on hand / visible IDs | Observed last active / on hand / visible IDs | Observed raw candidate / displayed Locked Value |
| --- | --- | --- | --- |
| Old active + recent cancelled | 2024-10-03 / 4 / `p` | 2024-10-03 / 4 / `p` | ₹16 / ₹16 |
| Recent cancelled only | never / 5 / `p` | never / 5 / `p` | ₹20 / ₹20 |
| Old active + recent restored | 2024-10-05 / 2 / none | 2024-10-05 / 2 / none | ₹8 / no row |

**L16-04: valuation.** All 16 ranking candidates had positive seeded opening stock and no active sale date. FIFO is a separate contrast using seeded layers, not a report input. Raw values preserve fractional paise for the ranking check.

| Product(s) | On hand / current buy rate | Expected raw / displayed / FIFO | Observed raw / displayed / FIFO |
| --- | --- | --- | --- |
| `h01` through `h12`, each | 1 / ₹20 | ₹20 / ₹20 / ₹1 | ₹20 / ₹20 / ₹1 |
| `higher` | 1 / ₹10.75 | ₹10.75 / ₹11 / ₹2 | ₹10.75 / ₹11 / ₹2 |
| `fraction` | 2.5 / ₹4.25 | ₹10.625 / ₹11 / ₹65 | ₹10.625 / ₹11 / ₹65 |
| `missing` | 1 / absent | ₹0 / ₹0 / ₹7 | ₹0 / ₹0 / ₹7 |
| `zero` | 1 / ₹0 | ₹0 / ₹0 / ₹9 | ₹0 / ₹0 / ₹9 |

The first 15 IDs matched exactly: forward `h01` through `h12` ascending, then `higher`, `fraction`, `missing`; with input reversed, `h12` through `h01` descending, then `higher`, `fraction`, `zero`. `higher` outranked `fraction` on raw value despite equal display and opposite FIFO order. Exact ties retained input order, including at the cap. The nonempty-input control excluded `no-stock` (0 on hand, never sold) and `boundary` (1 on hand, last active `2024-10-04`): expected and observed no IDs and the modeled empty message `No dead stock 👍`.

**L16-05: identity.** All seeded sales were active and dated `2024-10-05`. The direct and crate scenarios each started from the same baseline. The crate contained the same renamed product with its retained ID, not a separate product. No ambiguous reference was relinked by name alone.

| Line variant | Expected key / packets / matched current ID | Observed key / packets / matched current ID |
| --- | --- | --- |
| Direct line with old name and retained ID | `renamed` / 1 / `renamed` | `renamed` / 1 / `renamed` |
| Crate with retained-ID component | `renamed` / 1 (2 × 0.5) / `renamed` | `renamed` / 1 (2 × 0.5) / `renamed` |
| Stale stored ID with matching current name | `stale` / 0.5 (5 pieces, pack size 10) / none | `stale` / 0.5 / none |
| No ID and no matching name | `n:Unmatched` / 1 / none | `n:Unmatched` / 1 / none |
| No ID, unique exact-name control | `control` / 1 / `control` | `control` / 1 / `control` |

Expected and observed baseline rows were `renamed`, `current`, each with 3 on hand, no last active date, and ₹3 Locked Value. Either matching variant moved `renamed` to 2 on hand with last date `2024-10-05`, excluding it; only `current` remained visible at 3 packets and ₹3. The unique-name control `control` had 2 on hand and last date `2024-10-05`, so was excluded in all variants. The stale key used a name lookup for packet size only; the lookup did not transfer sales activity or quantities to `current`.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l16_dead_stock_replay --test l16_02_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L16-DEAD-FOLLOWUP-c6ede1f-focused](../phase2-local/target/L16-DEAD-FOLLOWUP-c6ede1f-focused.log): 4 passed (three follow-up cases and the L16-02 regression), 0 failed, 0 ignored.
- [L16-DEAD-FOLLOWUP-c6ede1f-offline](../phase2-local/target/L16-DEAD-FOLLOWUP-c6ede1f-offline.log): 395 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unchanged and unserved under OPEN-008. This source-model replay did not test browser rendering, duplicate-name migration, or accounting acceptance.

#### Customer opening balance, deletion guard, and ledger views

**L14-04 / L14-02 with scoped L02-04 and L05-01 controls: PASS (development only)** at `e1f531acbd6788c5bd5d321857833abe5c59e04c`. The [offline replay](../phase2-local/tests/l14_opening_balance_replay.rs) separates [legacy source modeling](../phase2-local/tests/l14_opening_balance_replay/modeled_cases.rs) from [existing Rust application APIs](../phase2-local/tests/l14_opening_balance_replay/rust_seams.rs). The modeled branches trace to the [case inventory](PHASE1_CASES.md#L360) and frozen stamp, balance, ageing and customer editor/ledger source (HTML L961–965, L1114–1173, L2516–2572, L7269–7312, L7367–7411).

**Modeled save, `acct-a`.** Each independent copy started at 1200 paise opening. The fixed `bill-a` dated `2025-02-10` contributed 10000 debit less 2000 paid; `receipt-a` dated `2025-02-12` credited 3000. `cancelled-a` dated `2025-02-11` was excluded. The signed ledger opening row was dated `2025-02-01` UTC and carried zero credit. Ageing used `2025-02-25`; the age-15 bill was in `d15`.

| Input | Expected and observed saved opening / exact due (paise) | Expected and observed rounded due (rupees) | Expected and observed running ledger (opening → bill → receipt, paise) | Expected and observed ageing |
| --- | --- | --- | --- | --- |
| Positive | 4500 / 9500 | 95 | 4500 → 12500 → 9500 | 1500 paise undated opening (`old`, age 999); 8000 paise bill (`d15`) |
| Negative | -7500 / -2500 | -25 | -7500 → 500 → -2500 | No debt rows |
| Zero | 0 / 5000 | 50 | 0 → 8000 → 5000 | 5000 paise bill (`d15`) |
| Blank | 0 / 5000 | 50 | 0 → 8000 → 5000 | 5000 paise bill (`d15`) |

Each successful modeled save replaced the opening value and changed `_v` from 7 to 8, `_m` from `1738368000000` to `1740441600000` (2025-02-25 UTC), and `_d` from `old-device` to `synthetic-device`. The `created` value stayed `1738368000000` (2025-02-01 UTC). No payment was created, and the complete bill and receipt records stayed equal. `acct-b` kept its 1100-paise opening, original stamp, and 7600-paise due (`bill-b`: 8000 total / 1000 paid; `receipt-b`: 500). Its ledger and ageing also stayed unchanged.

**Same-name control.** The frozen editor rejects an existing duplicate normalized name before saving. With both IDs named `Synthetic`, all four opening-save attempts were expected and observed to be rejected without changing either account, its stamp, bills, or receipts. Due remained **6200 paise for `acct-a`** and **7600 paise for `acct-b`**; their linked ledgers and ageing were separate. The successful variants above therefore use a distinct name on the control account rather than bypassing the editor guard.

**Modeled deletion guard, `acct-a`.** `OfferConfirmation` means not blocked by the guard, not deleted. No confirmation action, contact deletion, or tombstone was tested.

| Exact balance (expected = observed, paise) | Guard balance (expected = observed, rupees) | Expected and observed outcome |
| --- | --- | --- |
| 9500 | 95 | Blocked: debt |
| -2500 | -25 | Blocked: advance |
| 0 | 0 | Confirmation offered |
| 25 | 0 | Confirmation offered despite nonzero debt |
| 50 | 1 | Blocked: debt |
| -50 | 0 | Confirmation offered; JavaScript negative zero compares equal to zero |

**Existing Rust path.** Used `ConfirmationFixture` to register, review and confirm named bills, record standalone receipts, read exact due and linked ledgers, and request both bill-preview modes. No opening save, customer stamp, ageing or deletion operation used the Rust application path.

| Customer / scenario | Expected and observed API result (paise) |
| --- | --- |
| `acct-a`, invoice 1 dated Feb 10, after Feb 12 receipt of 3000 | Bill due 8000; bill-date preview 8000; latest and current due 5000 |
| `acct-a`, after a further 1000-paise receipt posted later but dated Feb 9 | Document-order running balances: Feb 9 -1000, Feb 10 7000, Feb 12 4000. Bill-date preview stayed 8000; latest and exact due were 4000 |
| `acct-b`, invoice 2, same name as `acct-a` | Own separate ledger with one fully paid bill and zero closing/current due |
| Unlinked `Local - Neighbor`, invoice 3 | Total and paid 10000; zero due and zero balance in both preview modes, with no toggle. Linked-ledger lookup returned `InvalidDraft`; rereading both named ledgers after posting returned unchanged rows |

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_opening_balance_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-ACCOUNT-e1f531a-focused](../phase2-local/target/L14-ACCOUNT-e1f531a-focused.log): 4 passed, 0 failed, 0 ignored.
- [L14-ACCOUNT-e1f531a-offline](../phase2-local/target/L14-ACCOUNT-e1f531a-offline.log): 399 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unchanged and unserved under OPEN-008. No legacy editor, browser persistence or deletion was executed. Browser parity and accounting acceptance remain open.

#### Customer rename snapshot and local delta merge

**L14-05: PASS (development only)** at `dba9932ec1763fa56c1945a280c13401d2419885`. The [offline replay](../phase2-local/tests/l14_05_customer_rename_replay.rs) exercised a [typed source model](../phase2-local/tests/l14_05_customer_rename_replay/model.rs), traced to the [rename cases](PHASE1_CASES.md#rename-cascades-and-other-source-order-cases) and frozen HTML L717–734, L776–783, L961–965, L7292–7313 and L9472–9562. No Rust application rename or sync path ran. The snapshot check used an in-memory JSON serialization and independent decode, not a browser storage write or reload. The payload was serialized and decoded separately and never sent.

**Save and decoded snapshot.** Expected and observed matched by ID. Stamps below are `(_m, _v, _d)`. A duplicate-name control (` shared `) was rejected without mutation; the permitted input `  Renamed A  ` was trimmed and saved on `c-a`.

| Collection and ID | Link | Name before → after (expected = observed) | Stamp before → after (expected = observed) |
| --- | --- | --- | --- |
| customers `c-a` | target | `Shared` → `Renamed A` | `(92, 4, seed)` → `(200, 5, sender)` |
| customers `c-b` | same-name control | `Shared` → `Shared` | `(91, 3, seed)` unchanged |
| sales `s-a`, `s-cancel`; payments `p-a` | `c-a` | `Shared` → `Renamed A` | `(_m, 4, seed)` unchanged, with `_m` seeded to 99, 100, or 101 per copy |
| sales `s-b`; payments `p-b` | `c-b` | `Shared` → `Shared` | `(80, 2, seed)`; `(82, 2, seed)` unchanged |
| sales `s-none`; payments `p-none` | no ID | `Shared` → `Shared` | `(81, 2, seed)`; `(83, 2, seed)` unchanged |

The cancelled flag on `s-cancel` remained set. Snapshot `meta.rev` advanced from 7 to 8 while the meta stamp `(90, 2, seed)` remained unchanged. Only `c-a` acquired a new modification stamp.

**Unsent payload.** Each independent copy used fixed `pushedM=100`. All three linked labels changed in every snapshot, but payload IDs matched the strict `_m > pushedM` expectation:

| Linked `_m` | Expected payload IDs | Observed payload IDs |
| --- | --- | --- |
| 99 (below) | `c-a` | `c-a` |
| 100 (equal) | `c-a` | `c-a` |
| 101 (above) | `s-a`, `s-cancel`, `p-a`, `c-a` | `s-a`, `s-cancel`, `p-a`, `c-a` |

The above-watermark dependents were already eligible before Save with `Shared`. After Save, they carried `Renamed A` with the same `(101, 4, seed)` stamps and corresponding outer envelope fields. Control records were omitted in all copies.

**Local receiver.** On every independent receiver `c-a` became `Renamed A` at `(200, 5, sender)`. The linked rows `s-a`, `s-cancel`, and `p-a` were evaluated separately; same-name and unlinked controls remained unchanged.

| Input to receiver | Expected and observed linked names and stamps |
| --- | --- |
| Customer-only payload | All stayed `Shared`, `(99, 4, seed)`; customer arrival did not rewrite history |
| Dependent version 4 vs receiver version 4; incoming `_m=101` vs receiver `_m=50` | All stayed `Shared`, `(50, 4, receiver)`; newer `_m` did not break the version tie |
| Dependent version 4 vs receiver version 3; incoming `_m=101` vs receiver `_m=300` | All became `Renamed A`, `(101, 4, seed)`; higher version applied despite the older `_m` |

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_05_customer_rename_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-RENAME-dba9932-focused](../phase2-local/target/L14-RENAME-dba9932-focused.log): 1 passed, 0 failed, 0 ignored.
- [L14-RENAME-dba9932-offline](../phase2-local/target/L14-RENAME-dba9932-offline.log): 400 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unchanged and unserved under OPEN-008. No sync request, hosted merge, browser persistence, or cloud rebuild was run. This does not establish browser parity, deployed convergence, or accounting acceptance.

#### Supplier rename snapshot and local delta merge

**L09-05: PASS (development only)** at `0e3f55b890c4f079817d7503e85fe7201a357ae9`. One [offline replay](../phase2-local/tests/l09_05_supplier_rename_replay/assertions.rs) exercised the [test-only source model](../phase2-local/tests/l09_05_supplier_rename_replay/model.rs), traced to [L09-05](PHASE1_CASES.md#L364) and frozen HTML L757–774, L10483–10498 and L9451–9562. The frozen supplier Save branch rejects blank input but has no duplicate-name guard. The model rejected blank input without mutation and accepted ` Target ` even though `s2` already had that name. Zero, null and duplicate-column states were seeded inputs, not created through an editor. No legacy editor or Rust application rename or sync path ran.

**Save and decoded full fixture snapshot.** Stamps are `(_m, _v, _d)`. Each copy's snapshot was serialized and decoded independently of its unsent payload. Expected and observed matched throughout.

| Record ID | Expected and observed name before → after | Expected and observed stamp before → after |
| --- | --- | --- |
| Supplier `s1` | `Old` → `Target` | `(90, 2, seed)` → `(200, 3, sender)` |
| Supplier `s2` | `Target` unchanged | `(91, 1, seed)` unchanged |
| Purchase `p1` and PO `o1` | `Old` → `Target`; `supId=other` unchanged | `(_m, 3, seed)` unchanged; `_m` is 99, 100 or 101 per copy |
| Purchase `p2` and PO `o2` | `old` unchanged despite `supId=s1` | `(99, 3, seed)` unchanged |

Only `s1` received a new stamp. `meta.rev` advanced from 7 to 8 while its stamp `(90, 2, seed)` stayed unchanged. The exact-name rewrite and first-occurrence deduplication changed raw `priceSuppliers` from `[Target, Old, Other, Old, other, Other]` to `[Target, Other, other]`; the `Other`/`other` case distinction remained.

| Product ID | Quotes before (`Old` / `Target`) | Expected quotes after | Observed quotes after |
| --- | --- | --- | --- |
| `missing-target` | 11 / absent | `Target: 11`, no `Old` | `Target: 11`, no `Old` |
| `null-target` | 12 / null | `Target: 12`, no `Old` | `Target: 12`, no `Old` |
| `existing-target` | 13 / 44 | `Target: 44`, no `Old` | `Target: 44`, no `Old` |
| `zero-target` | 14 / 0 | `Target: 0`, no `Old` | `Target: 0`, no `Old` |
| `null-old` | null / 55 | `Old: null`, `Target: 55` | `Old: null`, `Target: 55` |

Product stamps were unchanged: `missing-target` kept `(_m, 3, seed)` at the tested cutoff position, and the other products kept `(99, 3, seed)`.

**Unsent payload.** `pushedM=100` on independent copies. `priceSuppliers` was absent from every payload; the revision increase alone did not include `meta` either.

| `_m` of `o1`, `p1` and `missing-target` | Expected and observed ordered payload collection/IDs |
| --- | --- |
| 99 | `suppliers/s1` |
| 100 | `suppliers/s1` |
| 101 | `purchaseOrders/o1`, `purchases/p1`, `products/missing-target`, `suppliers/s1` |

At 101, the three dependents were already eligible before Save with the old labels and quote. After Save they carried the updated values with unchanged nested stamps `(101, 3, seed)` and matching outer envelope fields.

**Local model receiver.** On every fresh receiver, `s1` became `Target` at `(200, 3, sender)`. The raw list remained `[Target, Old, Other, Old, other, Other]`, and controls and untransmitted quote maps stayed at receiver seed values.

| Decoded input | Expected and observed dependent result for `o1`, `p1`, `missing-target` |
| --- | --- |
| Supplier only, with local dependents `(50, 3, seed)` or `(300, 2, seed)` | No replacement: labels stayed `Old`, quote stayed `Old: 11`, and local stamps stayed unchanged |
| Full payload; incoming version 3 equals local version 3 at `_m=50` | All three rejected despite incoming `_m=101`: labels and quote stayed old at `(50, 3, seed)` |
| Full payload; incoming version 3 exceeds local version 2 at `_m=300` | All three replaced despite incoming `_m=101` being older: labels became `Target`, quote became `Target: 11` with no `Old`, and stamps became `(101, 3, seed)` |

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l09_05_supplier_rename_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L09-RENAME-0e3f55b-focused](../phase2-local/target/L09-RENAME-0e3f55b-focused.log): 1 passed, 0 failed, 0 ignored.
- [L09-RENAME-0e3f55b-offline](../phase2-local/target/L09-RENAME-0e3f55b-offline.log): 401 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and offline build passed; Rust editor diagnostics timed out.

No sync request was sent. The frozen HTML remained unchanged and unserved under OPEN-008. This replay does not establish browser persistence, deployed convergence, or accounting acceptance.

#### Supplier rename on a partially received PO

**L09-05: PASS (local Rust application workflow, development only)** at `e96c4fe32be36013882cbbf498f281a890eaf8bc`. The [workflow](../phase2-local/src/confirmation/purchase_orders/supplier_prices/rename_test.rs) used the existing Rust purchase Save, receiving, supplier directory, Receive Goods, Stock Lots and price-comparison paths in a synthetic `ConfirmationFixture`, then called the [Owner-gated supplier rename](../phase2-local/src/confirmation/purchase_orders/supplier_prices/rename.rs). This is separate from the [source-model replay](#supplier-rename-snapshot-and-local-delta-merge) at `0e3f55b`. Money below is in paise.

| Readback by stable ID | Before Save | Expected and observed after Save |
| --- | --- | --- |
| Supplier `2`; controls `0`, `1` | `2=Old`, `0=New`, `1=Other` | `2=New`, `0=New`, `1=Other`; all IDs retained |
| PO `0`, dated `2025-01-02`, supplier ID `2`, product ID `1` | Stored label `Old`; Receive Goods also read `Old`. Ordered 4, received 2, outstanding 2 | Stored label rewritten to `New`; Receive Goods read `New`. Same IDs and quantities; the complete PO equaled the prior record with only `supplier_name` changed |
| PO `0`, receipt history | One receipt dated `2025-01-03`, quantity 2 at 120 per unit | Same receipt, unchanged; no receipt added by Rename |
| PO `1`, supplier ID `0` (seeded historical label) | Stored `Old`, even though supplier `0` resolves to `New` | Stored `New`; supplier ID still `0` |
| PO `2`, supplier ID `2` (seeded case variant) | Stored `old` | Entire PO unchanged: stored `old` even though supplier `2` now resolves to `New` |
| Product `1`, billing stock and FIFO | 12 on hand; opening 10 at 100 (value 1000), dated receipt 2 at 120 (value 240); total FIFO value 1240 | Same stock, both lots and total FIFO value; purchase-cost records unchanged |
| Product `1`, target quote present | `Old:120, New:90, Other:110` | `New:90, Other:110`; target wins and old key is removed |
| Product `2`, target quote missing | `Old:70, Other:75` | `Other:75, New:70`; old quote moved and old key is removed |
| Product `3`, target zero seeded directly | `Old:80, New:0` | `New:0`; stored zero wins and old key is removed |

The Manager rename returned `AccessDenied`; the entire fixture remained equal before the Owner call. After the rename, price comparison showed columns `0=New` and `1=Other` for product `1`, with quotes 90 and 110. Deduplicating the displayed name did not merge the two `New` supplier records. The stored PO label assertions, including the mismatched and case-variant controls, distinguish a write from a display name resolved from a supplier ID.

Ordinary quotes were entered through the Rust price-comparison API or generated by receiving. The zero was seeded because the edit API clears zero, although the quote store can represent it. Explicit null quotes and the legacy raw `priceSuppliers` list have no equivalent in this Rust model; they are not application passes. Legacy stamps, snapshot/delta and receiver cases remain source-model evidence only. No sync request was sent, and the frozen HTML remained unchanged and unserved under OPEN-008.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l09_05_rename -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L09-RENAME-APP-e96c4fe-focused](../phase2-local/target/L09-RENAME-APP-e96c4fe-focused.log): 1 passed, 0 failed, 0 ignored, 272 filtered out.
- [L09-RENAME-APP-e96c4fe-offline](../phase2-local/target/L09-RENAME-APP-e96c4fe-offline.log): 402 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and locked offline build passed; Rust editor diagnostics timed out.

#### Receive Payment customer selection and ledger readback

**L14-03 with scoped L14-01/02 ledger checks: PASS (development only)** at `b81c731179ab0e03b5aecd861d24db2ace516f9f`. The [offline replay](../phase2-local/tests/l14_receive_payment_replay.rs) models [focused input, suggestions, keyboard and pointer selection, and the missing-customer Save guard](../phase2-local/tests/l14_receive_payment_replay/picker.rs) from [L14-03](PHASE1_CASES.md#L393) and frozen HTML L1604–1665 and L5860–5959. With a valid amount and date, modeled Save passes the chosen typed ID directly to the existing Rust `record_customer_receipt`; the readback uses `customer_ledger` and `customer_due` on the synthetic fixture. No production code changed.

| Modeled input and Save | Expected and observed selection and outcome |
| --- | --- |
| Padded `Solo Market` | Trimmed unique exact match resolved `solo` without a pick. A valid Cash request for 310 paise submitted as Manager returned `AccessDenied` from Rust without recording a receipt or changing the ledgers. |
| Wrong-case `solo market` then Enter | `solo` was suggested, but no ID was selected. Save warned `Pick a customer`; zero receipt-writer calls. |
| Exact duplicate `Twin Market` then Enter with no highlight | `twin-east` and `twin-west` were suggested, but neither was selected. Save warned `Pick a customer`; zero receipt-writer calls. |
| Previously picked `twin-west`, then retyped padded duplicate and pressed Enter with no highlight | Typing cleared the stale selection; the same suggestions remained. Save warned `Pick a customer`; zero receipt-writer calls. |

The two successful Owner paths started from independent copies. The existing bills were dated `2025-03-14`; the standalone receipts were dated `2025-03-17`. Amounts are exact paise. Each successful Save added one receipt row with zero debit and the shown credit, without editing the existing bill row.

| Modeled pick | Expected ID / mode / credit | Observed Rust ID / mode / credit | Expected and observed closing before → after (delta) | Existing bill paid before → after |
| --- | --- | --- | --- | --- |
| Arrow Down then Enter on the first duplicate | `twin-east` / Online / 725 | `twin-east` / Online / 725 | 1675 → 950 (-725) | Invoice `1`: 325 → 325 |
| Pointer on the second duplicate | `twin-west` / Cash / 430 | `twin-west` / Cash / 430 | 1490 → 1060 (-430) | Invoice `2`: 510 → 510 |

The other duplicate and `solo` retained their complete ledger rows and closing balances in each Owner copy. All three rejected selection saves and the Manager attempt left all fixture ledger readbacks and posted bill totals unchanged.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_receive_payment_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-PAYMENT-b81c731-focused](../phase2-local/target/L14-PAYMENT-b81c731-focused.log): 3 passed, 0 failed, 0 ignored.
- [L14-PAYMENT-b81c731-offline](../phase2-local/target/L14-PAYMENT-b81c731-offline.log): 405 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unchanged and unserved under OPEN-008. Browser keyboard, pointer and toast behavior were not run; the Rust receipt writes are local fixture evidence, not hosted authorization or browser parity.

#### Customer ledger UTC opening date and estimate ordering

**L14-01 / L14-04 with L05-01 estimate comparison: PASS (development only)** at `067559bf436cae0a9026c7c7fe69913e5bddd8c7`. The [offline replay](../phase2-local/tests/l14_ledger_ordering_replay.rs) follows the [ledger-ordering case](PHASE1_CASES.md#L487) and frozen HTML L4322–4334 and L7367–7411. The test-only timestamp model converted the synthetic Asia/Kolkata creation instant `2025-02-11T00:15:00+05:30` to `2025-02-10T18:45:00Z`; the opening row was dated `2025-02-10`. With `created` absent on a separate copy, the opening date was blank. No browser timezone or host clock was used.

The synthetic account had a modeled opening debit of 2000 paise. B1 and B2 each debited 10000 paise and credited their original paid amounts of 2000 and 1000. Standalone receipts R1, R2 and R3 credited 3000, 400 and 1000 paise respectively. Transaction creation order was B1, R1, B2, R2, R3, at successive UTC minutes from `2025-02-10T19:00:00Z` through `19:04:00Z`. Model input order was B2, B1, R3, R2, R1. R3 was posted last but dated February 9, before the dated opening.

| Path | Expected and observed rows in order (`ID / document date / running paise`) |
| --- | --- |
| Source model, UTC-dated opening | `R3 / 2025-02-09 / -1000`, `opening / 2025-02-10 / 1000`, `B1 / 2025-02-10 / 9000`, `R1 / 2025-02-10 / 6000`, `B2 / 2025-02-10 / 15000`, `R2 / 2025-02-10 / 14600` |
| Source model, absent `created` | `opening / blank / 2000`, `R3 / 2025-02-09 / 1000`, `B1 / 2025-02-10 / 9000`, `R1 / 2025-02-10 / 6000`, `B2 / 2025-02-10 / 15000`, `R2 / 2025-02-10 / 14600` |
| Existing Rust `customer_ledger`, zero-start fixture | `R3 / 2025-02-09 / -1000`, `B1 / 2025-02-10 / 7000`, `R1 / 2025-02-10 / 4000`, `B2 / 2025-02-10 / 13000`, `R2 / 2025-02-10 / 12600` |

The dated opening was not pinned ahead of R3. On February 10 the modeled rows followed creation order, not input order or bill/receipt grouping. The Rust fixture posted the same transactions for `l14-customer` through existing bill confirmation and receipt APIs. B1 was draft `20` / invoice `1`; B2 was draft `10` / invoice `2`. R1/R2/R3 are fixture labels identified in Rust readback by date, mode and amount, not returned receipt IDs. Rust uses invoice and receipt posting order as tie-breakers and has no opening-row or legacy creation-timestamp input on this path.

| Reopened B2 estimate | Expected bill-date / B2 running row / latest (paise) | Observed |
| --- | --- | --- |
| Source model with opening debit, strict creation cutoff | 16000 / 15000 / 14600 | 16000 / 15000 / 14600 |
| Rust `bill_preview` modes, zero-start fixture | 14000 / 13000 / 12600 | 14000 / 13000 / 12600 |

R3 reduced the running balance before B2's row by document date but did not enter B2's bill-date estimate because it was created or posted later. Latest included both R2 and R3. The Rust readback exercised the estimate preview API, not a rendered estimate window.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_ledger_ordering_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-ORDER-067559b-focused](../phase2-local/target/L14-ORDER-067559b-focused.log): 3 passed, 0 failed, 0 ignored.
- [L14-ORDER-067559b-offline](../phase2-local/target/L14-ORDER-067559b-offline.log): 408 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unchanged and unserved under OPEN-008. Browser ordering and estimate rendering remain not run; this is not browser parity or accounting acceptance.

#### Owner opening balance through Rust account and estimate APIs

**L14-04 / L14-01 with L05-01 preview comparison: PASS (local development only)** at `fffd3ce87e87a1c60762d688d8a1761122cde4e4`. The [application replay](../phase2-local/tests/l14_opening_balance_replay/opening_actual.rs) calls `save_customer_opening`, `customer_ledger_with_opening`, `customer_due` and `bill_preview` on the `067559b` transaction fixture. The [zero-opening regression](../phase2-local/tests/l14_ledger_ordering_replay.rs) retained its prior balance assertions. The creation instant `2025-02-11T00:15:00+05:30` to `2025-02-10T18:45:00Z` conversion remains test-modeled; the application accepts an already-normalized UTC `BillDate` or no date. It uses invoice and receipt posting order, not imported `created` timestamps.

The Owner saved successive replacements by stable ID `l14-customer` with the same posted transactions. Each opening row had zero credit. The dates, IDs, debits and credits of the existing transaction rows stayed equal; no receipt was added, B2's original paid amount of 1000 paise was unchanged, and `same-name-other` retained its ledger and due. Manager saves for both a known and a missing ID returned `AccessDenied`; readbacks did not change. An overflowing Owner replacement was also rejected without changing the opening-aware ledger or Latest preview.

| Save input | Expected and observed opening debit (paise) | Expected and observed due / ledger closing (paise) |
| --- | ---: | ---: |
| Positive | 2000 | 14600 |
| Negative | -2000 | 10600 |
| Explicit zero | 0 | 12600 |
| Blank amount | 0 | 12600 |

On fresh copies with a 2000-paise opening, these ordered application rows matched the literal expectations. R1/R2/R3 are fixture receipt labels distinguished by date, mode and amount. B1 is draft `20` / invoice `1`; B2 is draft `10` / invoice `2`. All dated rows other than R3 use `2025-02-10`; R3 uses `2025-02-09`.

| Variant | Expected and observed order with running paise |
| --- | --- |
| UTC-dated opening, `2025-02-10` | `R3:-1000`, `opening:1000`, `B1:9000`, `R1:6000`, `B2:15000`, `R2:14600` |
| Opening date absent | `opening (blank):2000`, `R3:1000`, `B1:9000`, `R1:6000`, `B2:15000`, `R2:14600` |
| No opening configured (regression) | `R3:-1000`, `B1:7000`, `R1:4000`, `B2:13000`, `R2:12600` |

| B2 readback | Expected bill-date / B2 running / Latest (paise) | Observed |
| --- | --- | --- |
| 2000-paise dated or blank-date opening | 16000 / 15000 / 14600 | 16000 / 15000 / 14600 |
| No opening configured | 14000 / 13000 / 12600 | 14000 / 13000 / 12600 |

With an opening, current due and ledger closing also independently read 14600 paise. The date on the opening did not become the estimate's previous transaction date. The replay covers in-memory Rust saves and projections, not browser timestamp handling, editor stamps, ageing, durable persistence, hosted authorization or accounting acceptance. The frozen HTML remained unchanged and unserved under OPEN-008.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_ledger_ordering_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-OPENING-APP-fffd3ce-focused](../phase2-local/target/L14-OPENING-APP-fffd3ce-focused.log): 8 passed, 0 failed, 0 ignored.
- [L14-OPENING-APP-fffd3ce-offline](../phase2-local/target/L14-OPENING-APP-fffd3ce-offline.log): 413 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and locked offline build passed; Rust editor diagnostics timed out.

#### Customer ageing with saved opening balances

**L02-04 / L14-04: PASS (local Rust development)** at `22cc57bc37dc1fa59f001eed31f9a7e3d6cea6ae`. The Owner-only [ageing report](../phase2-local/src/confirmation/customer_ageing.rs) reads the existing opening-aware ledger. The [replay](../phase2-local/src/confirmation/tests/customer_ageing.rs) traces to [L02-04](PHASE1_CASES.md#L356) and frozen HTML L2455–2462 and L2516–2572. It used the explicit report date `2024-03-31`, calendar-day differences, and the local ledger's posting-order tie-breaker; browser time-zone behavior was not exercised. All amounts below are exact paise.

Customer `a` kept the same bills, receipts, and cancellation state across every opening change. Standalone receipts `+200` and `-50` provided net credit 150. Active draft/invoice `8` (total 100, paid 200) provided another 100 of credit. That overpayment was seeded in private test history, including its effect on the balance index; ordinary payment validation was unchanged and rejected an overpaid review. Cancelled draft/invoice `9` contributed no debt or credit. Same-name accounts `b` and `c` retained separate pools by ID.

| Saved opening for `a` | Expected and observed allocation | Expected and observed visible rows' sum / ledger due |
| --- | --- | ---: |
| Not configured | Pool 250 applied to oldest bill `1`, leaving 750 | 5750 / 5800 |
| +500, saved date `2024-03-30` | Pool 250 applied first to undated opening; remaining 250 visible in `Old` at age 999. Bill `1` unchanged at 1000 | 6250 / 6300 |
| +300, no saved date | Pool 250 applied first to undated opening; remaining 50 omitted. Bill `1` unchanged at 1000 | 6000 / 6100 |
| -100, no saved date | Opening increased the pool to 350; all applied to bill `1`, leaving 650 | 5650 / 5700 |

| Customer `a` draft/invoice | Document date | Expected and observed age / bucket | Remaining paise (no opening / +500 / +300 / -100) |
| --- | --- | --- | --- |
| `1` | `2024-01-30` | 61 / `Old` | 750 / 1000 / 1000 / 650 |
| `2` | `2024-01-31` | 60 / `D60` | 1000 in each variant |
| `3` | `2024-02-29` | 31 / `D60` | 1000 in each variant |
| `4` | `2024-03-01` | 30 / `D30` | 1000 in each variant |
| `5` | `2024-03-15` | 16 / `D30` | 1000 in each variant |
| `6` | `2024-03-16` | 15 / `D15` | 1000 in each variant |

Draft/invoice `7` for `a` started at 50 and never entered the debt list. Customer `b`'s draft/invoice `10` started at 100 and received 50 credit: the residual 50 stayed in ledger due but was not visible. Customer `c`'s draft/invoice `11` started at 101 and received 50 credit: the residual 51 remained visible in `D15` at age 15, and ledger due was also 51. Report-wide `D15 / D30 / D60` totals were `1051 / 2000 / 2000` throughout, with `Old` at `750 / 1250 / 1000 / 650` in opening-variant order. A separate `negative` account control showed a signed receipt pool of -60 increasing bill `1` from 100 to 160 in `D15`; ledger due was 160.

Owner report reads left the complete fixture unchanged. The Manager request returned only `AccessDenied`. The projection inherits the local opening-aware ledger's supported transaction scope. It does not establish browser parity, hosted authorization or accounting acceptance. The frozen HTML stayed unchanged and unserved under OPEN-008.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib customer_ageing -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-AGEING-22cc57b-focused](../phase2-local/target/L02-AGEING-22cc57b-focused.log): 2 passed, 0 failed, 0 ignored.
- [L02-AGEING-22cc57b-offline](../phase2-local/target/L02-AGEING-22cc57b-offline.log): 415 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and locked offline build passed; Rust editor diagnostics timed out.

#### Opening balances and ageing without sales

**L02-04 / L14-04: PASS (local Rust development)** at `a03f4daac8e745a7414b0c105ab37ec96d124d81`. The [application replay](../phase2-local/src/confirmation/tests/customer_ageing_checks.rs) registered `registered-target` and `registered-other` through the Owner API, with neither bills nor receipts. The opening save and ledger read now recognize those IDs without a sale. Ageing includes registered IDs alongside IDs already known from sales, counting an ID in both sources only once. This extends the earlier [sold-customer replay](#customer-ageing-with-saved-opening-balances) without changing its scope or the ageing threshold.

| Owner opening replacement for `registered-target` (paise) | Expected and observed exact ledger closing and current due (paise) | Expected and observed ageing |
| --- | ---: | --- |
| +51 | 51 | Exactly one undated `Old` row for `registered-target`, age 999, due 51, with no draft or invoice ID |
| +50 | 50 | No visible rows; all bucket totals zero |
| -125 | -125 (credit) | No visible rows; all bucket totals zero |

The opening-aware ledger retained the saved date `2024-03-01` and the signed debit with zero receipt credit. Ageing on `2024-03-31` treated the opening as undated. The transaction-only ledger had no entries. `registered-other` stayed at zero with an empty ledger; the saves created no sale or receipt and left billing stock and the invoice counter unchanged.

A known empty ID returned a zero ledger; the unknown ID `unknown` returned `InvalidDraft` on both ledger reads and on opening save. Manager registration, opening save, ledger and ageing calls returned `AccessDenied`, with no payload or mutation. Registration alone still did not authorize a standalone receipt. The sold-ID deduplication control returned a single row, and the previous ageing tests passed unchanged.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib customer_ageing -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-NOSALE-a03f4da-focused](../phase2-local/target/L02-NOSALE-a03f4da-focused.log): 5 passed, 0 failed, 0 ignored, 273 filtered out.
- [L02-NOSALE-a03f4da-offline](../phase2-local/target/L02-NOSALE-a03f4da-offline.log): 418 passed, 0 failed, 2 ignored. Formatting, all-target Clippy and locked offline build passed; Rust editor diagnostics timed out.

This is an in-memory, ID-only application replay, not a customer editor, durable store or hosted authorization check. The frozen HTML remained unchanged and unserved under OPEN-008; browser parity and accounting acceptance remain open.

#### Standalone Owner receipts without sales

**L02-04 / L14-01 / L15-01: PASS (local Rust development, milestone C)** at `fa8572bc72c3bcb6510aeaba896ca955d6658b1d`. The [application API replay](../phase2-local/src/confirmation/tests/customer_receipts.rs) started with two registered synthetic customers and no bills or receipts. `receipt-target` owed an undated opening debit of 1,000 paise; `receipt-control` had an empty ledger and zero balance. Before the fix the first Owner receipt reproduced `InvalidDraft`. The new guard recognizes registered IDs independently of the existing qualifying-sale path; the `a03f4da` entry above describes the prior limitation, not this build.

| Owner receipt and document date | Expected and observed ledger closing and current due (paise) | Expected and observed ageing on 2024-04-01 | Expected and observed Cash Book for receipt date (paise) |
| --- | ---: | --- | --- |
| Cash 375 on 2024-03-30 | 625 due | One undated `Old` row, age 999, due 625, no draft or invoice ID; other buckets zero | One `Receipt`; Cash 375, Online 0 |
| Online 800 on 2024-03-31 | -175 (175 credit) | No rows; all bucket totals zero | One `Receipt`; Cash 0, Online 800 |

The opening-aware ledger retained the 1,000-paise debit and showed dated credits of 375 and 800 paise in order; the transaction-only ledger showed only those receipts, with no bill entries. Cash Book counts were read after both receipts; 2024-04-01 still had zero entries and zero in both buckets. The control retained its empty ledger and zero due. Stock and FIFO catalog state were unchanged (5 packets on hand), the next invoice stayed at 1, and no sale or invoice was created. In the separate rejection replay, an unknown ID with 375 paise returned `InvalidDraft`, zero paise on a registered ID returned `InvalidAmount`, and a Manager attempt for 375 paise on a registered ID returned `AccessDenied`; the entire fixture was unchanged after each attempt.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib standalone_receipts -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-STANDALONE-fa8572b-focused](../phase2-local/target/L14-STANDALONE-fa8572b-focused.log): 2 passed, 0 failed, 0 ignored, 278 filtered out.
- [L14-STANDALONE-fa8572b-offline](../phase2-local/target/L14-STANDALONE-fa8572b-offline.log): 420 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and the locked offline build passed; Rust editor diagnostics timed out.

This evidence covers only the local in-memory application API. The frozen HTML was unchanged and remained unserved under OPEN-008. Hosted authorization (OPEN-004/006), browser parity, and accounting acceptance remain open.

#### Dashboard month-end Sales and Collected replay

**L02-02 / L02-03: PASS (local Rust development)** at `c7db74d75e0e898efd050ac7a8e3465f18963675`. The [replay](../phase2-local/src/confirmation/tests/l02_dashboard_replay.rs) froze the reporting date at 2024-02-01 and used the legacy [range and aggregate source](../ALM_Business_Manager.html#L2466) and [Collected detail source](../ALM_Business_Manager.html#L3151) as static expectations. Dashboard range selection, totals and drilldown rows are **test-only projections**, not application Dashboard output. The [Rust readbacks](../phase2-local/src/confirmation/tests/l02_dashboard_replay/readback.rs) used current sale, bill preview, customer ledger, and Cash Book day-close APIs. Dates below are inclusive document dates; amounts are exact paise. Expected and observed results matched in each row. Display rounding was not compared.

| Selection / side | Inclusive window | Sales (bill count) | Bill paid | Standalone receipts | Collected | Cash / Online |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Today / current | 2024-02-01 to 2024-02-01 | 3,603 (2) | 450 | 249 | 699 | 448 / 251 |
| Today / comparison | 2024-01-31 to 2024-01-31 | 2,402 (1) | 449 | 0 | 449 | 0 / 449 |
| 7 days / current | 2024-01-26 to 2024-02-01 | 7,206 (4) | 1,248 | 400 | 1,648 | 797 / 851 |
| 7 days / comparison | 2024-01-19 to 2024-01-25 | 3,603 (2) | 478 | 51 | 529 | 278 / 251 |
| This month / current | 2024-02-01 to 2024-02-01 | 3,603 (2) | 450 | 249 | 699 | 448 / 251 |
| This month / comparison | 2024-01-01 to 2024-01-31 | 9,608 (6) | 1,584 | 202 | 1,786 | 786 / 1,000 |

`B(draft, invoice)` identifies an actual local bill. The `r-*` IDs are replay labels bound to unique dated, mode-and-amount-matched ledger credits; neither ledger nor Cash Book provides a standalone receipt ID. All active bills in these windows are part-paid, so each Sales bill contributes exactly one bill-paid row to Collected. The comparison columns below list aggregate inputs, not a comparison modal. Expected and observed IDs matched.

| Selection / side | Sales bill inputs | Collected rows (current detail order), or comparison inputs |
| --- | --- | --- |
| Today and This month / current | `B(5,8)`, `B(81,7)` | `B(5,8)` Online 251; `r-feb01` Cash 249; `B(81,7)` Cash 199 |
| Today / comparison | `B(42,10)` | `B(42,10)` Online 449; no receipts |
| 7 days / current | `B(42,10)`, `B(5,8)`, `B(81,7)`, `B(26,6)` | `B(5,8)` Online 251; `r-feb01` Cash 249; `B(81,7)` Cash 199; `B(42,10)` Online 449; `r-jan30` Online 151; `B(26,6)` Cash 349 |
| 7 days / comparison | `B(25,5)`, `B(19,4)` | `B(25,5)` Online 251; `B(19,4)` Cash 227; `r-jan25` Cash 51 |
| This month / comparison | `B(42,10)`, `B(26,6)`, `B(25,5)`, `B(19,4)`, `B(83,3)`, `B(31,2)` | Bill-paid rows above plus `B(83,3)` Cash 159 and `B(31,2)` Online 149; receipts `r-jan30` Online 151 and `r-jan25` Cash 51 |

Boundary controls: Cash Book read back Cash 111 on 2023-12-31 outside the prior month and Online 149 on 2024-01-01 inside it. Cash 159 on Jan 18 was outside the prior week; Cash 227 on Jan 19 and Cash 51 / Online 251 on Jan 25 were inside. Cash 349 on Jan 26 started the current week. The Jan 31 bill was posted after the Feb 1 activity, but its Online 449 stayed on Jan 31; the Feb 2 Cash 811 was outside all six windows, even though it was in February. The Feb 1 detail order uses reverse document date, then reverse fixture posting order as a stand-in for the legacy `created` timestamp. No browser timestamps were exercised.

The reused `receipt-target` identity had no bill and closed at 549 paise from its 1,000-paise opening debit. Jan 30 alone showed 0 Sales and 151 Collected from `r-jan30`, all Online. The app preview exposed cancelled `B(92,9)` on Feb 1 with 1,201 total and 701 paid; neither amount leaked into active Sales or Collected. Cash Book rows matched the ledger and bill facts one for one, and reporting left the fixture unchanged.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l02_02_l02_03_dashboard_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-DASH-c7db74d-focused](../phase2-local/target/L02-DASH-c7db74d-focused.log): 1 passed, 0 failed, 0 ignored, 280 filtered out.
- [L02-DASH-c7db74d-offline](../phase2-local/target/L02-DASH-c7db74d-offline.log): 421 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML was read as text only and remained unserved under OPEN-008. Browser parity, hosted authorization, and accounting acceptance remain open.

#### Owner-gated local Dashboard API

**L02-02 / L02-03: PASS (local Rust development)** at `2c4510de39ca3b1c4afdb1838813eacb6bbb9af8`. The [Dashboard API](../phase2-local/src/confirmation/dashboard.rs) takes a reporting date and period and reads local sale, cancellation and receipt records directly. The [February 1 replay](../phase2-local/src/confirmation/tests/l02_dashboard_replay.rs) now calls this API and retains the independent window, amount and source-ID expectations documented above. The earlier `c7db74d` run remains test-only evidence.

| Period / side | Inclusive window | Sales / Collected (paise) | Cash / Online (paise) |
| --- | --- | ---: | ---: |
| Today / current | 2024-02-01 | 3,603 / 699 | 448 / 251 |
| Today / comparison | 2024-01-31 | 2,402 / 449 | 0 / 449 |
| 7 days / current | 2024-01-26 to 2024-02-01 | 7,206 / 1,648 | 797 / 851 |
| 7 days / comparison | 2024-01-19 to 2024-01-25 | 3,603 / 529 | 278 / 251 |
| This month / current | 2024-02-01 | 3,603 / 699 | 448 / 251 |
| This month / comparison | 2024-01-01 to 2024-01-31 | 9,608 / 1,786 | 786 / 1,000 |

Expected and observed values matched in all rows. Sales IDs, comparison audit inputs, and ordered current Collected rows matched the preceding replay's ID table, with current row dates also asserted. The API exposes only current drilldown rows, not comparison drilldowns. Receipt IDs are fixture-local append slots: `0` maps to `r-jan25`, `1` to `r-jan30`, and `2` to `r-feb01` in this replay. They are not persistent identifiers. The current windows exclude Feb 2, the cancelled bill contributes neither Sales nor Collected, and the Jan 30 receipt alone contributes 151 paise Online with zero Sales. Exact Cash and Online totals for both periods reconciled with independent Cash Book day-close readbacks. Manager returned `AccessDenied` with no report, and the fixture matched its snapshot after all reads.

Focused checks also covered a full leap February comparison, a checked lower date bound after the role gate, distinct identical signed receipts, and an active zero-paid bill omitted from Collected detail. This local scope returns `UnsupportedRecord` for unsupported legacy approvals, checkout or crate sales, or missing reporting facts rather than inferring amounts or modes.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib dashboard -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-DASH-API-2c4510d-focused](../phase2-local/target/L02-DASH-API-2c4510d-focused.log): 4 passed, 0 failed, 0 ignored, 280 filtered out.
- [L02-DASH-API-2c4510d-offline](../phase2-local/target/L02-DASH-API-2c4510d-offline.log): 424 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Display rounding, browser parity, hosted authorization, and accounting acceptance were not established.

#### Counter recent bills and debtor shortcut

**L02-01: PASS (local Rust development)** at `6fd9187b0d118091517503f3f4efa0be363ae353`. The [offline replay](../phase2-local/src/confirmation/tests/l02_counter_replay.rs) froze the reporting date at 2025-03-14 and posted eight synthetic bills through the Owner API, then cancelled one. Rust sale and preview readbacks supplied draft and invoice IDs, document dates, and cancellation state. Counter filtering, creation times, and navigation were modeled in the replay from the [frozen Counter source](../ALM_Business_Manager.html#L2319); no browser behavior was observed.

| Check | Expected and observed | Evidence type |
| --- | --- | --- |
| Billed today | 4 active bills by document date: `(51,1)`, `(84,3)`, `(63,5)`, `(72,7)` | Test-only count over Rust sale facts |
| Recent bills | 6 of 7 active bills, in descending modeled creation order: `(14,2)`, `(63,5)`, `(72,7)`, `(84,3)`, `(38,6)`, `(27,4)` | Test-only list over Rust sale facts |
| Recents controls | Today-dated `(51,1)` had no modeled creation time and was trimmed. Cancelled `(95,8)` had the newest modeled creation key (80) and was excluded. Backdated `(14,2)` had the newest active key (75) and led the list without counting as billed today. | Modeled creation order, not invoice order or wall-clock observations |
| Open first recent row | Modeled selection of draft `14` called the existing Owner `bill_preview`, which returned invoice `2`, dated 2025-03-12, not cancelled. Fixture unchanged; no Print, Save PDF, or WhatsApp action invoked in the local replay. | Modeled navigation; actual Rust preview readback |
| Debtor shortcut | The modeled `customers/__due` route showed 1 ID: `counter-due`. Rust ledger balances in paise: `counter-due` +1,251, `counter-zero` 0, `counter-credit` −850, `counter-sub-rupee` +49. Source-derived rounding before the positive filter produced 13, 0, −8, and 0 rupees, respectively. | Actual exact ledger readbacks; modeled rounding, route, and filter |

Bill pairs are `(draft ID, invoice number)`. Manager requests for posted invoice preview and confirmation of draft `96` both returned `AccessDenied` without mutation. The existing Manager CLI control saved and reopened provisional draft `1` in separate launches, rejected the posting command, observed no committed writes during reopen/review, and found 0 pending Owner confirmations. No access was broadened.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l02_counter_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test draft_demo -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-COUNTER-6fd9187-focused](../phase2-local/target/L02-COUNTER-6fd9187-focused.log): 1 passed, 0 failed, 0 ignored, 284 filtered out.
- [L02-COUNTER-6fd9187-manager](../phase2-local/target/L02-COUNTER-6fd9187-manager.log): 2 passed, 0 failed, 0 ignored.
- [L02-COUNTER-6fd9187-offline](../phase2-local/target/L02-COUNTER-6fd9187-offline.log): 425 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and the locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Browser behavior, including output dispatch from an actual Counter click, and hosted authorization remain unverified.

#### Owner-gated local Counter API

**L02-01: PASS (local Rust development)** at `8b76011defe3111c5e964ddf5d825bf5532965ba`. The [Counter API](../phase2-local/src/confirmation/counter.rs) reads the posted fixture directly. The [replay](../phase2-local/src/confirmation/tests/l02_counter_replay.rs) reused the literal expectations from `6fd9187`, which remains test-only evidence. Synthetic creation keys were supplied when posting and stored on first success; they are not wall-clock readings or persistent metadata across restart. No prefiltered rows were passed to the API.

| Check | Expected and observed |
| --- | --- |
| Billed today, 2025-03-14 | 4 active bills by document date: `(51,1)`, `(84,3)`, `(63,5)`, `(72,7)` |
| Recent bills | 6 of 7 active bills, by stored key descending: `(14,2)`, `(63,5)`, `(72,7)`, `(84,3)`, `(38,6)`, `(27,4)`. Keyless `(51,1)` was trimmed; cancelled `(95,8)` was excluded despite key 80. |
| Recent-row preview | Modeled selection used the API's first returned draft `14`. The existing Rust preview returned invoice `2`, dated 2025-03-12, not cancelled. The fixture was unchanged; no print, PDF, or share request was invoked. |
| Debtor IDs | Only `counter-due` qualified. Independent ledger balances and rounded rupees: `counter-due` +1,251 paise → 13; `counter-zero` 0 → 0; `counter-credit` −850 → −8; `counter-sub-rupee` +49 → 0. |
| Manager | Counter returned `AccessDenied` with no payload. Posted preview and confirmation of draft `96` were also denied without mutation. The existing CLI saved and reopened a provisional draft and found 0 pending Owner confirmations. |

Bill pairs are `(draft ID, invoice number)`. The acknowledged retry returned the original acknowledgment without replacing the stored key. After retry and cancellation/undo, recent draft IDs were `[3, 8, 7, 2]`: equal keys retained newest-first posting order, with explicit zero and missing keys tied. An undated active fixture row was eligible for recents but did not count as billed today. The legacy edit-time fallback that assigns a timestamp to a missing or zero creation value was not implemented or verified in this reporting slice.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l02_counter_replay -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test draft_demo -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-COUNTER-API-8b76011-focused](../phase2-local/target/L02-COUNTER-API-8b76011-focused.log): 3 passed, 0 failed, 0 ignored, 284 filtered out.
- [L02-COUNTER-API-8b76011-manager](../phase2-local/target/L02-COUNTER-API-8b76011-manager.log): 2 passed, 0 failed, 0 ignored.
- [L02-COUNTER-API-8b76011-offline](../phase2-local/target/L02-COUNTER-API-8b76011-offline.log): 427 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and the locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Browser navigation and hosted authorization remain unverified.

#### Counter creation keys after Owner bill edit

**L02-01 / L04-01: PASS (local Rust development)** at `f971b9977167776ea19ae7b1619be90021c4bfd5`. The [edit replay](../phase2-local/src/confirmation/tests/edit/creation_key.rs) called the controlled fixture entry point `save_edit_with_creation_key` directly; it did not exercise normal `BillEntryState::save_edit`. The supplied key stood in for `Date.now()` in the [frozen Save rule](../ALM_Business_Manager.html#L4116). It read the stored key and called the Counter API after each case. At reporting date 2024-02-29, the initial Recent bills order was `[4, 3, 5, 2, 1]` by invoice number. All expected keys and orders below matched the readbacks.

| Case | Invoice | Key before → after | Recent invoice order |
| --- | ---: | --- | --- |
| Opened and abandoned | 1 | Missing → missing | `[4, 3, 5, 2, 1]` |
| Manager save denied | 1 | Missing → missing | `[4, 3, 5, 2, 1]` |
| Owner save at controlled key 20 | 1 | Missing → 20 | `[4, 1, 3, 5, 2]` |
| Stale edit save at key 99 | 1 | 20 → 20 | `[4, 1, 3, 5, 2]` |
| Owner save at controlled key 20 | 2 | 0 → 20 | `[4, 2, 1, 3, 5]` |
| Owner save at controlled key 99 | 3 | 10 → 10 | `[4, 2, 1, 3, 5]` |
| Untouched control | 5 | Missing → missing | `[4, 2, 1, 3, 5]` |

In every row above, **Billed today** stayed `[1, 3, 4, 5]` (4 bills); invoice 2 stayed dated 2024-02-28, the others stayed dated 2024-02-29, and no invoice identity changed. Abandonment and Manager denial left the entire fixture unchanged. On fresh fixtures, a stock-shortage save left invoice 1 keyless with the initial order and no mutation, as did the no-time save for the key and order only. A deliberately missing first-post slot returned `InvalidDraft` without mutation. The separate acknowledged confirmation retry returned the original acknowledgment despite a different supplied key; after its cancellation/undo control, the recent draft order remained `[3, 8, 7, 2]`. That retry did not exercise bill edit.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::edit -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib counter_keeps_first_post_key_on_retry -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-EDIT-KEY-f971b99-focused](../phase2-local/target/L02-EDIT-KEY-f971b99-focused.log): 10 passed, 0 failed, 0 ignored, 281 filtered out.
- [L02-EDIT-KEY-f971b99-retry](../phase2-local/target/L02-EDIT-KEY-f971b99-retry.log): 1 passed, 0 failed, 0 ignored, 290 filtered out.
- [L02-EDIT-KEY-f971b99-offline](../phase2-local/target/L02-EDIT-KEY-f971b99-offline.log): 431 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and the locked offline build passed; Rust editor diagnostics timed out.

This is in-memory Rust evidence, not durable timestamp or browser parity evidence. The frozen HTML remained unserved under OPEN-008.

#### Creation keys on normal Owner bill Save

**L02-01 / L04-01: PASS (local Rust development)** at `cbc6cdb91f41a57d84e3d88189fea5ba5a3bd180`. The [normal-path replay](../phase2-local/src/confirmation/tests/edit/normal_creation_key.rs) called `BillEntryState::open_edit` then `BillEntryState::save_edit`, overriding only the clock. Default Save supplies Unix epoch milliseconds to the same transaction. The fixture consults the clock only for a missing or zero stored key, after validation and before mutation.

| Normal Save at controlled key 20 | Stored key before → after | Returned / refreshed preview invoice | Recent invoice order |
| --- | --- | --- | --- |
| Invoice 1 | Missing → 20 | 1 / 1 | `[4, 1, 3, 5, 2]` |
| Invoice 2 | 0 → 20 | 2 / 2 | `[4, 2, 1, 3, 5]` |
| Invoice 3 | 10 → 10 | 3 / 3 | `[4, 2, 1, 3, 5]` |

Expected and observed results matched. On the fixed reporting date 2024-02-29, Billed today stayed `[1, 3, 4, 5]` (4 bills). In the rejection replay, Manager denial, abandonment, stock shortage, and a failing clock each left the fixture unchanged and Recents at `[4, 3, 5, 2, 1]`; no preview was published. A nonzero key bypassed the failing clock and Save succeeded. The separate acknowledged confirmation retry control passed without exercising edit Save.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib confirmation::tests::edit -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib counter_keeps_first_post_key_on_retry -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L04-EDIT-SAVE-cbc6cdb-focused](../phase2-local/target/L04-EDIT-SAVE-cbc6cdb-focused.log): 13 passed, 0 failed, 0 ignored, 281 filtered out.
- [L04-EDIT-SAVE-cbc6cdb-retry](../phase2-local/target/L04-EDIT-SAVE-cbc6cdb-retry.log): 1 passed, 0 failed, 0 ignored, 293 filtered out.
- [L04-EDIT-SAVE-cbc6cdb-offline](../phase2-local/target/L04-EDIT-SAVE-cbc6cdb-offline.log): 434 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

The evidence covers local in-memory Rust behavior, not durable timestamps or browser parity. The frozen HTML remained unserved under OPEN-008.

#### Owner Counter attention counts

**L02-01: PASS (local Rust development)** at `200f5821afe73658959f7e0ff96d34c6c427062f`. The [purchasing replay](../phase2-local/src/confirmation/counter/attention_tests.rs) called the existing read-only Owner Counter on 2025-03-14. Its attention summary contains counts only. It uses the catalog's effective reorder levels, the purchasing status classifier, and the existing positive rounded-balance rule. Contributing IDs below were checked separately through stock, PO, and ledger readbacks.

| Checkpoint | Expected counts (low stock, open POs, debtors) | Observed counts | Contributing IDs and readbacks |
| --- | --- | --- | --- |
| Before receipt | `(1, 1, 2)` | `(1, 1, 2)` | Product `41`: 5 on hand at reorder level 5. `PO-001`: Pending, 0 received / 3 remaining. Debtors: `due-a`, `due-b`. |
| After partial receipt | `(0, 1, 2)` | `(0, 1, 2)` | Product `41`: 6 on hand, above level 5. `PO-001`: Partially Received, 1 received / 2 remaining; still open. Debtors: `due-a`, `due-b`. |
| After completion | `(0, 0, 2)` | `(0, 0, 2)` | Product `41`: 8 on hand, above level 5. `PO-001`: Completed, 3 received / 0 remaining; no longer open. Debtors: `due-a`, `due-b`. |
| All-zero control | `(0, 0, 0)` | `(0, 0, 0)` | Product `41`: 6 on hand at level 5; no contributing product, PO, or debtor IDs. |

The ledger controls were `due-a` at 50 paise and `due-b` at 151 paise (both qualify after rounding), and `under-half` at 49 paise (excluded). Manager received `AccessDenied` with no payload on the populated fixture. The fixture was unchanged after each read.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib attention_purchasing_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L02-ATTENTION-200f582-focused](../phase2-local/target/L02-ATTENTION-200f582-focused.log): 1 passed, 0 failed, 0 ignored, 294 filtered out.
- [L02-ATTENTION-200f582-offline](../phase2-local/target/L02-ATTENTION-200f582-offline.log): 435 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

This is local API evidence, not evidence of flag rendering, the “nothing needs attention” text, or browser navigation. The frozen HTML remained unserved under OPEN-008.

#### Owner Reports API: six-month P&L and all-time customers

**L16-01: PASS (local Rust development)** at `4a283d63950054355bf950c9c22979f1098ad9f8`. The [replay](../phase2-local/src/confirmation/tests/l16_monthly_reports_replay.rs) calls the read-only [Reports API](../phase2-local/src/confirmation/reporting/monthly.rs) with reporting date 2025-04-15 and the saved manual Cash Book, not filtered sales or computed totals. Expected and observed matched the literal `8f8f109` test-only expectations. The API supplies exact figures and contributing sales and Cash Book IDs; fixture receipt IDs and rupee formatting are replay-only evidence. Bill IDs below are draft IDs; receipt IDs are one-based fixture append positions.

| Month | Active bills | Saved Cash Book IDs | Receipts excluded | Sales / frozen cost / Gross Profit / Goods / Misc / Salary / Net (paise) |
| --- | --- | --- | --- | --- |
| 2024-11 | None | None | None | 0 / 0 / 0 / 0 / 0 / 0 / 0 |
| 2024-12 | None | None | None | 0 / 0 / 0 / 0 / 0 / 0 / 0 |
| 2025-01 | None | None | 8 | 0 / 0 / 0 / 0 / 0 / 0 / 0 |
| 2025-02 | 12 | 0 | 3 | 1,049 / 600 / 449 / 1,201 / 2,302 / 3,403 / −5,256 |
| 2025-03 | 36, 41, 58, 73 | None | 1, 2, 4, 5, 6, 7 | 6,145 / 3,700 / 2,445 / 0 / 0 / 0 / 2,445 |
| 2025-04 | 80 | 1 | None | 15,025 / 5,000 / 10,025 / 999 / 25 / 25 / 9,975 |

Receipt-only January stayed at zero, backdated bill 12 went to its February document month, and cancelled bill 24 did not contribute. April includes bill 80 from later in the reporting month. Net was **9,975 paise** before display rounding: `10,025 − 25 − 25`. Goods of 999 paise is separate, not deducted again. The replay formatter displays Net as ₹100; no browser formatting was observed.

| All-time customer group | Contributing draft IDs (account) | Exact total (paise) |
| --- | --- | ---: |
| Synthetic Grove | 36, 41, 73 (`grove`); 80 (`same-name`) | 19,671 |
| Synthetic Ancestor | 81 (`ancestor`, October control outside the table) | 15,025 |
| Synthetic Guest | 58 (unlinked) | 1,499 |
| Synthetic Orchard | 12 (`orchard`) | 1,049 |

The same-name group did not merge accounts: `grove` and `same-name` retained ledger/due balances of 3,849 and 14,925 paise respectively. Manager received `AccessDenied` without a payload from either read, and the sales fixture and saved Cash Book rows were unchanged. The local P&L rejects an unknown frozen cost explicitly rather than inferring one from live prices; customer ranking remains independently available.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l16_01 -- --test-threads=1 --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L16-REPORTS-API-4a283d6-focused](../phase2-local/target/L16-REPORTS-API-4a283d6-focused.log): 5 passed, 0 failed, 0 ignored, 294 filtered out.
- [L16-REPORTS-API-4a283d6-offline](../phase2-local/target/L16-REPORTS-API-4a283d6-offline.log): 439 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Browser parity and accounting acceptance remain open.

#### Owner Reports API: Dead Stock

**L16-02 through L16-05: PASS for the representable local Rust cases** at `d48980e61e1f0a503d2d081bdd4e79a33aebd8e2`. The [read-only API](../phase2-local/src/confirmation/reporting/dead_stock.rs) accepts a resolved calendar cutoff and derives the report from current catalog stock and active posted sales. The [application replay](../phase2-local/src/confirmation/reporting/dead_stock_tests.rs) uses independent expectations from the `5f3b55b` and `c6ede1f` model runs. Quantities below are whole packets; raw values are paise, before display rounding.

| Check | Expected and observed application result |
| --- | --- |
| Strict cutoff `2024-10-04` | Ordered product IDs `[4, 5, 8, 1]`: `4`, `5`, and `8` each had 4 packets and raw value 400; `1` had 3 packets and raw value 300, last sold `2024-10-03`. Product `2` was excluded at equality despite a later-posted backdated bill. Products `6` and `7` had zero stock and were excluded. |
| Cutoff `2024-10-05` | Ordered IDs `[4, 5, 8, 1, 2]`. Product `2` entered with 2 packets, raw value 200 and last sale `2024-10-04`. Products `3` and `9`, last sold October 5 and 6, stayed out. |
| Cancel and undo, cutoff `2024-10-04` | Product `1`, buy rate 400: with old bill `1` active and recent bill `2` cancelled, 4 packets, raw value 1,600 and last sale October 3. Undo restored recent activity and suppressed the row even with 2 packets still on hand (raw candidate 800). In the cancelled-only control, product `1` had 5 packets, raw value 2,000 and no last sale. |
| Retained direct and crate identities | With cutoff `2024-10-04`, each separate October 5 sale followed stored product ID `1` through renaming and suppressed it with 2 packets still on hand. In both runs only product `2` appeared, with 3 packets and raw value 300. |
| Ranking and cap | From 16 eligible products at cutoff `2024-10-04`, returned 15: IDs `1`–`12` (1 packet and 2,000 paise each), then `14` (1 / 1,075), `13` (2 / 850), `15` (1 / 0). Reversing catalog insertion reversed the first tie group and placed `16` (1 / 0) in the final slot instead of `15`. This is a distinct whole-packet fixture, not the rounded fractional model. |
| Current rate, not FIFO | Product `1`: conflicting catalog and purchasing rates of 950 and 720 used catalog 950, yielding 1,900 for 2 packets. In the price-edit control, 2 × 845 yielded 1,690 versus FIFO 200. In the goods-receipt control, 3 × 1,235 yielded 3,705 versus FIFO 1,435. |
| Empty result and permissions | An Owner got no rows with zero stock on product `1` and a cutoff-date sale on product `2` (1 packet remaining). Manager got `AccessDenied` without a payload. The read-only checks preserved fixture state, including the checked-value overflow control. |

**Model-only / not run through the application:** fractional packets and sub-paise values, negative stock, undated posting, and unresolved or name-only historical sale lines. The API tests supplied October 4 and October 5 as already-resolved `BillDate` values; they did not exercise the model's local clock, time-zone or DST conversion. Product `8` was never sold in the API cutoff fixture, not posted with a missing date. The historical helper tests were rerun separately and do not count as API passes.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib dead_stock_tests -- --nocapture
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l16_02_replay --test l16_dead_stock_replay
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L16-DEAD-API-d48980e-focused](../phase2-local/target/L16-DEAD-API-d48980e-focused.log): 9 passed, 0 failed, 0 ignored, 299 filtered out.
- [L16-DEAD-API-d48980e-model](../phase2-local/target/L16-DEAD-API-d48980e-model.log): 4 passed, 0 failed, 0 ignored (historical helpers only).
- [L16-DEAD-API-d48980e-offline](../phase2-local/target/L16-DEAD-API-d48980e-offline.log): 448 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Browser parity and accounting acceptance remain open.

#### Owner Sales history and drilldown API

**L04-03 / L04-04: PASS (local Rust development)** at `4ee9a1731f524c121a4b4b2d47d493a17102a2e6`. The [replay](../phase2-local/src/confirmation/tests/l04_sales_history_replay.rs) passes the reporting date `2025-03-15`, period, and search text to the [read-only Owner API](../phase2-local/src/confirmation/sales_history.rs). The literal expectations at `1c1cf9a` are unchanged and remain separate test-only evidence. Bill IDs below are draft IDs; receipt IDs are one-based fixture append positions. All exact amounts are paise.

| Filter | Ordered Sales rows | Active Profit and Collected bills | Matched receipts | Expected and observed Sales / bill paid / receipt paid / Collected / Est. Profit |
| --- | --- | --- | --- | --- |
| Today | 58, 24, 36 | 58, 36 | 4 | 2,548 / 149 / 151 / 300 / 998 |
| This Month | 58, 24, 36, 73, 41 | 58, 36, 73, 41 | 1, 2, 4, 5, 6, 7 | 6,145 / 447 / 499 / 946 / 2,445 |
| Custom March 1–15 | 58, 24, 36, 73 | 58, 36, 73 | 1, 2, 4, 6, 7 | 4,047 / 298 / 450 / 748 / 1,547 |
| Custom March 1–15, item `LiMe` | 58, 24, 73 | 58, 73 | None | 2,998 / 149 / 0 / 149 / 1,098 |
| March 10 only | None | None | 1, 2, 6 | 0 / 0 / 249 / 249 / 0 |

Unlike Dashboard's month-to-date window, Sales history's This Month has no upper bound: it included bill `41` dated March 25, while the inclusive March 1–15 range excluded it. Matched cancelled bill `24` stayed visible but did not enter active totals or drilldowns. A separate stored-key control produced order `[36, 41, 73, 58, 24, 12]`, independent of invoice or document-date order, with equal keys in newest-post-first order and missing keys treated as zero.

For March 1–15, the API returned Collected detail in this order: receipt `4` (151), bill `36` (149), receipts `6` (51), `2` (49), `1` (149), `7` (50), then bill `73` (149). Exact Cash / Online / Collected were `397 / 351 / 748`. Est. Profit reconciled `4,047` line revenue less `2,500` frozen cost to `1,547`. The replay's whole-rupee formatting is test-only. Manager received `AccessDenied` with no payload, and reads left the fixture unchanged.

The local projection handles dated ordinary bills; in-range checkout or crate records return `UnsupportedSalesRecord`. Unknown frozen cost makes only Est. Profit unavailable. Standalone receipts have no stored name snapshot or creation timestamp in the fixture: search resolves names from bills linked by customer ID, and detail ties use the local posting anchor and receipt slot, not browser timestamps.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l04_sales_history_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L04-HISTORY-API-4ee9a17-focused](../phase2-local/target/L04-HISTORY-API-4ee9a17-focused.log): 9 passed, 0 failed, 0 ignored, 307 filtered out.
- [L04-HISTORY-API-4ee9a17-offline](../phase2-local/target/L04-HISTORY-API-4ee9a17-offline.log): 456 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. Browser parity and accounting acceptance remain open.

#### Saved receipt names and Sales detail order

**L14-01 / L04-04: PASS (local Rust development)** at `e9c852fb601eda1416316f06641d7678ff8693ec`. The [receipt-only replay](../phase2-local/tests/receipt_metadata.rs) used the Owner receipt-save path to store the selected label `Shared Name` and a controlled creation key, while the ledger continued to use customer ID. Both registered accounts had no bills. The fixture receipt IDs below are one-based append positions, not durable identifiers.

| Document date | Receipt slot | Customer ID | Stored creation key | Mode | Exact paise |
| --- | ---: | --- | ---: | --- | ---: |
| 2024-03-30 | 1 | `first` | 20 | Cash | 375 |
| 2024-03-30 | 2 | `second` | 10 | Online | 800 |
| 2024-03-30 | 3 | `second` | 30 | Cash | 125 |

The party search `shared` matched slots `[1, 2, 3]`; Collected detail returned them in key order `[3, 1, 2]`, not append order. The item-only search `LiMe` matched no receipts and returned zero Collected. Sales and bill-paid amounts stayed at zero. Sales and Cash Book agreed exactly: 500 Cash and 800 Online, for 1,300 paise Collected. Ledger closing balances were −375 paise for `first` and −925 paise for `second`. Manager Save and Sales read both returned `AccessDenied`; the Sales read had no payload, and the fixture equality control verified no mutation.

The [mixed-order regression](../phase2-local/src/confirmation/tests/l04_sales_history_replay/controls.rs) verified saved-name precedence over bill names and stable input order for equal nonzero creation keys. Older records retain absent metadata and their prior bill-name lookup and synthetic anchor/slot order; no names or timestamps were backfilled. The earlier `4ee9a17` limitation remains historical evidence. This change only uses creation keys for Sales detail, not ledger or as-of-preview chronology.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test receipt_metadata -- --nocapture
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l04_sales_history_replay
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L04-RECEIPT-META-e9c852f-focused](../phase2-local/target/L04-RECEIPT-META-e9c852f-focused.log): 1 passed, 0 failed, 0 ignored.
- [L04-RECEIPT-META-e9c852f-l04](../phase2-local/target/L04-RECEIPT-META-e9c852f-l04.log): 10 passed, 0 failed, 0 ignored, 307 filtered out.
- [L04-RECEIPT-META-e9c852f-offline](../phase2-local/target/L04-RECEIPT-META-e9c852f-offline.log): 458 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

This is local in-memory development evidence. The frozen HTML remained unserved under OPEN-008.

#### Normal Receive Payment Save

**L14-03 / L04-04: PASS (local Rust development)** at `673e0bb357104c3230f63d330597d9f62de8fae2`. The [replay](../phase2-local/tests/l14_receive_payment_replay/receipt.rs) used modeled keyboard and pointer events, then called the library's normal [`ReceivePayment::save`](../phase2-local/src/receive_payment.rs). The replay supplied a per-instance clock, not receipt metadata. Save took the ID and name from the same selected record and captured the creation key at Save. Both registered accounts had no bill in the receipt-only replay.

| Receipt date | Fixture slot | Selection | Customer ID | Creation key | Mode | Paise |
| --- | ---: | --- | --- | ---: | --- | ---: |
| 2025-03-17 | 1 | Historical control | `twin-east` | Absent | Cash | 90 |
| 2025-03-17 | 2 | Keyboard | `twin-east` | 1700000000020 | Cash | 375 |
| 2025-03-17 | 3 | Pointer | `twin-west` | 1700000000010 | Online | 800 |
| 2025-03-17 | 4 | Pointer | `twin-west` | 1700000000030 | Cash | 125 |

Each Save credited only the chosen ID. The `tWiN` party search found the three new `Twin Market` receipts without a prior bill and returned detail order `[4, 2, 3]`, not append order. No Sales rows appeared. Searched collections were 1,300 paise; the unfiltered total was 1,390, matching Cash Book (590 Cash and 800 Online). Closing balances were −465 paise for `twin-east` and −925 for `twin-west`. Slot 1's ledger entry remained unchanged and the receipt appeared only in the unfiltered read; it was not backfilled. Slot IDs are fixture append positions, not durable identifiers.

The selection replay also verified unresolved wrong-case, ambiguous duplicate, and cleared stale picks, plus a valid Manager attempt. None sampled the clock or added a receipt. Zero amount was rejected before clock sampling; a clock error left the ledger and Sales readback unchanged. A separate smoke check bounded the default Save's Unix-millisecond key by clock readings around Save. Picker events and suggestion ordering are modeled Rust behavior, not observed browser events or collation. Equal-key Sales ordering was not changed or verified against the browser in this slice.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_receive_payment_replay --test receipt_metadata -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-SAVE-673e0bb-focused](../phase2-local/target/L14-SAVE-673e0bb-focused.log): 7 passed, 0 failed, 0 ignored (6 normal-workflow replay tests and 1 direct metadata regression).
- [L14-SAVE-673e0bb-offline](../phase2-local/target/L14-SAVE-673e0bb-offline.log): 461 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; Rust editor diagnostics timed out.

This is local in-memory development evidence. The frozen HTML remained unserved under OPEN-008.

#### Saved creation keys in the ledger and estimate

**L14-01 / L05-01: PASS (local Rust development)** at `0dab1ebe62a1604ff0aadf6f5debe6fe7709f449`. The [keyed replay](../phase2-local/tests/l14_opening_balance_replay/ledger_keyed.rs) posted drafts `10`, `20`, `30` in that order, then saved receipts with keys `40`, `30`, and `20` for `keyed-a`, a separate receipt for same-name `keyed-b`, and the metadata-free receipt for `keyed-a`. It asserts the ledger and the estimates independently against the [frozen ledger](../ALM_Business_Manager.html#L7367) and [estimate cutoff](../ALM_Business_Manager.html#L4322) rules. Observed ledger rows for `keyed-a` matched the following expected order. Amounts are exact paise.

| Document date | Ledger row | Saved key | Debit | Credit | Running balance |
| --- | --- | --- | ---: | ---: | ---: |
| 2025-02-09 | Online receipt | 20 | 0 | 1,001 | −1,001 |
| 2025-02-10 | Opening | Not applicable | 2,000 | 0 | 999 |
| 2025-02-10 | Draft 30, invoice 3 | Absent | 10,000 | 0 | 10,999 |
| 2025-02-10 | Cash receipt | Absent | 0 | 444 | 10,555 |
| 2025-02-10 | Draft 10, invoice 1 (selected) | 30 | 10,000 | 1,000 | 19,555 |
| 2025-02-10 | Cash receipt | 30 | 0 | 222 | 19,333 |
| 2025-02-10 | Online receipt | 40 | 0 | 333 | 19,000 |
| 2025-02-11 | Draft 20, invoice 2 | 10 | 10,000 | 2,000 | 27,000 |

Invoice 1's bill-date estimate included invoice 2 despite its later document date and posting position, and included the key-20 receipt saved after invoice 1. It excluded both the equal-key 222-paise receipt and the later-key 333-paise receipt. Prior balance was 18,555 paise (display date 2025-02-11); adding invoice 1's own 9,000-paise due gave **27,555 paise**. **Latest was 27,000 paise**, matching ledger closing and including both excluded receipts. The same-name account `keyed-b` closed separately at −777 paise. The estimate output was captured in memory only. Manager ledger, preview and receipt Save were denied, with the application readbacks unchanged afterward.

Missing metadata is not backfilled. For a keyed ledger the source comparison treats missing or zero transaction keys as one and preserves source tie order; for a keyed estimate missing peer keys compare as zero. A wholly metadata-free ledger and an unkeyed estimate target retain their prior posting-anchor fallback. The earlier source-model checks remain separate from this application replay.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_ledger_ordering_replay --test l14_receive_payment_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L14-CHRONOLOGY-0dab1eb-focused](../phase2-local/target/L14-CHRONOLOGY-0dab1eb-focused.log): 17 passed (11 ledger/estimate target, 6 Receive Payment target), 0 failed, 0 ignored.
- [L14-CHRONOLOGY-0dab1eb-offline](../phase2-local/target/L14-CHRONOLOGY-0dab1eb-offline.log): 464 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. This is local in-memory evidence, not browser parity or accounting acceptance.

#### Estimate prior-balance rounding correction

**L05-01 / L14-01: PASS (local Rust development)** at `edb0b0bbefafff650c3f34438eaf9763eaf71a7d`. The separate source-derived expectation is that [`custBalanceBefore`](../ALM_Business_Manager.html#L4322) rounds the qualifying prior balance to whole rupees, then [`invBalanceMode`](../ALM_Business_Manager.html#L4226) adds the selected bill total and subtracts its payment. The [keyed replay](../phase2-local/tests/l14_opening_balance_replay/ledger_keyed.rs) preserves the chronology fixture and corrects only the historical estimate projection. Amounts below are exact paise.

| Invoice 1 check | Original `0dab1eb` observation | Corrected expected and observed |
| --- | ---: | ---: |
| Exact qualifying prior before rounding | 18,555 | 18,555 |
| Prior used in the estimate | 18,555 | 18,600 |
| Selected bill remainder | 9,000 | 9,000 |
| Bill-date estimate | 27,555 | 27,600 |
| Running ledger at the selected bill row | 19,555 | 19,555 |
| Latest and closing ledger | 27,000 | 27,000 |

The strict creation-key cutoff still excludes the equal-key 222-paise receipt from the bill-date estimate and includes it in Latest. The same-name account still closes separately at −777 paise. Manager denials and unchanged readbacks remain covered. The inert estimate capture shows `₹186.00` prior and `₹276.00` due; no browser rendered it.

The [fractional-bill control](../phase2-local/tests/l14_opening_balance_replay/ledger_rounding.rs) initially failed because the prior remained 155 rather than 200 paise. The corrected run rounded 155 to 200 and added the exact 125-paise remainder, giving **325 paise**, not the 300 paise produced by rounding the final exact sum. Latest and ledger closing remained 280 paise. Signed half-rupee ties and checked overflow were also exercised.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_ledger_ordering_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L05-ROUND-edb0b0b-focused](../phase2-local/target/L05-ROUND-edb0b0b-focused.log): 14 passed, 0 failed, 0 ignored.
- [L05-ROUND-edb0b0b-offline](../phase2-local/target/L05-ROUND-edb0b0b-offline.log): 467 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. This verifies the Rust projection against a source-derived expectation, not observed browser parity or accounting acceptance.

#### Latest estimate aggregate rounding correction

**L05-01 / L14-01: PASS (local Rust development)** at `4b5d3e51ccd408969357df5c968ebd43974cea1b`. The source-derived expectation is that [`invBalanceMode`](../ALM_Business_Manager.html#L4226) uses [`custBalance`](../ALM_Business_Manager.html#L1158) for linked Latest and rounds the completed customer balance to whole rupees. The [Rust replay](../phase2-local/tests/l14_opening_balance_replay/ledger_rounding.rs) verifies the corrected projection independently of the ledger. The `edb0b0b` observation above remains unchanged.

| Fractional fixture | Original observed (paise) | Corrected expected and observed (paise) |
| --- | ---: | ---: |
| Bill-date estimate (rounded prior plus exact remainder) | 325 | 325 |
| Latest estimate | 280 | 300 |
| Exact ledger closing | 280 | 280 |

The signed controls used a 125-paise bill and a 50-paise standalone receipt. Exact ledger balances of +150 and −150 paise rounded in Latest preview to +200 and −100 paise respectively, matching the inert print and Save PDF captures (`₹2.00` and `₹-1.00`). The receipt credit stayed 50 paise. The existing chronology and walk-in fallback regressions passed; this change does not round transactions or change the historical cutoff.

```sh
cd /Users/apple/ALM && env TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test l14_ledger_ordering_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [L05-LATEST-4b5d3e5-focused](../phase2-local/target/L05-LATEST-4b5d3e5-focused.log): 15 passed, 0 failed, 0 ignored.
- [L05-LATEST-4b5d3e5-offline](../phase2-local/target/L05-LATEST-4b5d3e5-offline.log): 468 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. This is a source-derived expectation checked against local Rust output, not observed browser parity.

#### Recovered cancelled estimate Latest rounding

**L05-01 / L19-01: PASS (local Rust development)** at `250e083e69ffc416168aeae8f9e4a8ef336460c4`. The [signed recovery replay](../phase2-local/tests/milestone_d_structured/signed_recovery.rs) first reproduced the prior `InvalidArchive` rejection for a fractional balance. `Store::estimate_html` now uses the same checked rounding rule as the live estimate, applied once to the linked aggregate after summing the exact saved transactions. The [earlier recovery limitation](#milestone-d-same-store-estimate-recovery) remains unchanged as historical evidence.

| Exact linked balance (paise) | Source estimate Latest | Freshly restored and reopened estimate Latest |
| ---: | ---: | ---: |
| +150 (950 due − 800 receipt) | ₹2.00 | ₹2.00 |
| −150 (650 due − 800 receipt) | ₹-1.00 | ₹-1.00 |
| +50 (849 due − 799 receipt) | ₹1.00 | ₹1.00 |

The 849/799 control distinguishes rounding after summation from rounding each transaction. Each store was independently checked against the expected display and typed input records; the cancelled bill still displayed ₹410.00 total and ₹100.00 paid. The replay dropped the source handle, restored the saved backup to a fresh path, reopened it and regenerated from typed records without reseeding or loading cached HTML. Manager denial, invalid-link and overflow rejection, read-only disk and backup checks, and the whole-rupee ₹-50.00 recovery regression remained covered.

Retained artifacts: [positive source HTML](../phase2-local/target/structured-d-76885-1795327935313401000/positive-150-source.html), [positive regenerated HTML](../phase2-local/target/structured-d-76885-1795327935313401000/positive-150-restored.html), [positive backup](../phase2-local/target/structured-d-76885-1795327935313401000/positive-150-backup.json), [positive restored store](../phase2-local/target/structured-d-76885-1795327935313401000/positive-150-restored.json); [negative source HTML](../phase2-local/target/structured-d-76885-1795327935313401000/negative-150-source.html), [negative regenerated HTML](../phase2-local/target/structured-d-76885-1795327935313401000/negative-150-restored.html), [negative backup](../phase2-local/target/structured-d-76885-1795327935313401000/negative-150-backup.json), [negative restored store](../phase2-local/target/structured-d-76885-1795327935313401000/negative-150-restored.json). `cmp` confirmed byte equality for each HTML pair and each backup/restored JSON pair.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG ALM_STRUCTURED_RETAIN=1 TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_d_structured --test l14_ledger_ordering_replay -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --quiet
```

- [D-ESTIMATE-ROUND-250e083-focused](../phase2-local/target/D-ESTIMATE-ROUND-250e083-focused.log): 17 passed (2 structured target, 15 ledger/estimate target), 0 failed, 0 ignored.
- [D-ESTIMATE-ROUND-250e083-offline](../phase2-local/target/D-ESTIMATE-ROUND-250e083-offline.log): 468 passed, 0 failed, 2 ignored. Formatting, all-target Clippy with warnings denied, and locked offline build passed; editor diagnostics timed out.

The frozen HTML remained unserved under OPEN-008. These are local output checks, not observed browser parity or accounting acceptance.

## PC-003 replan checklist and Batch 1 billing reconciliation

**Handoff for one consolidated Supervisor review, not a completed review or acceptance.** Plan `82b15ba` ([PC-003 / DEC-026](DECISIONS.md#dec-026-pc-003-deliver-remaining-local-work-in-three-connected-workflow-batches)); tested `0347ccb`. All results below are local synthetic development. Batch 2 and Batch 3 are routed, not delivered by this handoff.

### D1: Deliver connected workflows by batch

- [x] The [replan](PRD.md#local-delivery-alongside-discovery) defines three dependency-based batches with reusable tests, integrated checks and one handoff and review per batch: billing/receipts/books; supplier order/stock/dispatch/valuation; documents/settings/export/recovery. Supplier-to-stock can start with synthetic opening stock; document recovery can use the existing fixtures. A blocked dependency doesn't stop independent work. Optional demo feedback isn't a gate.
- [x] The Batch 1 kickoff covers provisional drafts, explicit Owner simulation and retries, dated sales and receipts, estimates/GST, edit/cancel, history, ledger and Cash Book, with structured archive readback. The tests below reuse the prior controls rather than replace them. The CLI-to-Owner fixture is separate from the bill-to-books fixture; they do not prove one draft ID traveled through both. The same dated billing fixture supplies the cancelled sale and receipt to structured recovery.
- [x] Historical evidence and owner gates are preserved; the unit submitted for Supervisor evaluation is the whole batch. This finishes the owner's **replan checklist**, not the Supervisor review of Batch 1. That review remains pending.

#### Reproduce and count the saved runs

Run from the tested checkout with the existing `phase2-local/target/tmp` directory. These commands keep optional raster and artifact retention paths off.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_c_replay --test milestone_d_structured --test owner_simulation --test sqlite_restart -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target/tmp cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml
```

| Run ID at `0347ccb` | Actual Cargo summaries |
| --- | --- |
| [B1-0347ccb-focused](../phase2-local/target/B1-0347ccb-focused.log) | **11 passed, 0 failed, 1 ignored**: C 1, structured D 2 (recovery and the partial-PO setup), Owner simulation 1, SQLite restart 7 plus its ignored worker. |
| [B1-0347ccb-offline](../phase2-local/target/B1-0347ccb-offline.log) | **468 passed, 0 failed, 2 ignored**, summed across 41 result summaries, including the zero-test doc target. This includes the focused tests; don't add the totals together. |

The ignored entries are `sqlite_restart_worker` (both runs; dispatched by SQLite restart tests) and `confirmation::tests::restart::client_worker` (offline only; dispatched by confirmation restart tests). These are child-process entry points, not independent top-level passes. The [SQLite restart suite](../phase2-local/tests/sqlite_restart.rs) covers provisional draft persistence and reconnect without posting until explicit confirmation. The [Owner simulation](../phase2-local/tests/owner_simulation.rs) launches the real local `alm-draft-demo` subprocess to save the SQLite draft; the lost response and retry exercise the separate simulated authority, not a hosted call or a restarted posting server. The structured archive test drops and reopens store handles; it isn't a posting-authority restart. Formatting, all-target Clippy with warnings denied, and the locked offline build passed for the tested checkpoint; LSP diagnostics timed out, so there is no LSP pass.

#### Fixed controls and observed results

**L03/L14, provisional save and explicit retry.** Fixed control: the Manager can save and reopen but cannot post, and an explicit fresh Owner approval applies exactly once even if its first reply is lost. Observed: the SQLite draft reopened unchanged at the end as `DraftId(1)`, product `ProductId(1)` ×3, typed `Synthetic Customer`, no bill date or crate. Only the detached simulation copy was linked to the selected customer and dated `2025-02-21`. Unit price changed from 11,800 to 14,160 paise (35,400 to 42,480 total). Stale Owner review returned `StaleReview`; Manager confirm returned `AccessDenied`. Both left seven units/47,000 FIFO value, zero posted, zero sales/receipts/due and no profit record. Owner `RequestId(1)` applied with no reply: one posted invoice #1, four units/28,000 FIFO value, 42,480 sales, 20,000 received, 22,480 due and 23,480 gross profit. Identical retry returned that same receipt without another effect; reuse with 20,001 paid returned `RequestConflict` with readbacks unchanged.

**Later local follow-ups, separate from the `0347ccb` timeline.** [R56-SWITCH](#r-5r-6-development-synthetic-manager-account-switch-and-restart) checked account-scoped SQLite readbacks after switching and restarting under trusted synthetic selectors. Its separate in-memory Owner control showed no posting changes. [R56-CLI-EDIT](#r56-cli-edit-explicit-save-after-a-scoped-quantity-edit) checked that an edit stayed provisional and survived a fresh CLI launch only after explicit Save. [R56-PRICED-LINES](#r56-priced-lines-edit-numbers-in-the-priced-manager-preview) also verified that the displayed line number selected the intended line when the product appeared twice.

[B1-QTY-RECONNECT](#b1-qty-reconnect-persisted-quantity-change-invalidates-owner-review) saved the quantity edit through the scoped SQLite API, not through the CLI edit run. A fresh SQLite handle reopened the revised draft. Separately, the in-memory Owner simulation registered that draft without posting, rejected the retained review as `StaleReview` without posting effects, and posted only after fresh review and explicit Owner confirmation. Posting did not alter the SQLite draft. These runs do not form one CLI-to-posting execution and do not establish hosted authorization or posting. The later [B1-SAME-RECORD run](#b1-same-record-cli-saved-named-draft-through-simulated-owner-posting-and-books) used the CLI-saved draft as input to the Owner simulation in one local replay.

**L03-02 / L04-01 / L04-02 / L05-01 / L05-02 / L06-01 / L08-01 / L11-01 / L14-01 / L15-01 / L19-03, dated bill-to-books.** [Milestone C](../phase2-local/tests/milestone_c_replay.rs) asserts the fixed controls below; actual values matched them in the focused log. This distinct fixture uses `milestone-c-buyer` (`Synthetic Buyer`), `DraftId(21)`, invoice #1, document date `2025-02-21`. Amounts are exact paise unless shown with ₹. Cash Book cells give cash/online and entry count for the named day.

| Checkpoint | Fixed control | Observed (matched) |
| --- | --- | --- |
| Receipts and pre-posting | Backdated receipt keeps its own date/rate; no bill or cash effects before Owner confirm. | Entered `2025-02-20` first: product 1, 3 × 7,000; product 2, 2 × 2,500; `PartiallyReceived`. Entered product 1, 1 × 6,000 dated `2025-02-19` second: `Completed`. Stored receipt order stayed as entered; FIFO put Feb 19 first, with 4 and 2 units worth 32,000. Balance zero, ledger `InvalidDraft`, both days empty. Manager confirm `AccessDenied`, posted count zero. |
| Reopen and confirm the named draft | Manager saves draft 21 in SQLite. Reopen on a fresh handle; stale terms must not post. | The reopened draft supplied the Owner review: 9,440 → 11,800 per unit, 18,880 → 23,600 total. Old review rejected. After explicit confirmation the reply was discarded; identical retry returned the original receipt and changing paid to 10,001 under the same request returned `RequestConflict`. Neither retry changed the posted effects or Manager draft. |
| Owner post, Feb 21 | Two units at 11,800, 10,000 Cash on bill; deduct oldest lots, post on bill date only. | Bill debit 23,600, credit 10,000, stored due/current balance 13,600. FIFO 19,000 (2 × 7,000 plus 2 × 2,500). Feb 21 Cash Book 10,000/0 (1); Mar 1 0/0 (0). Sales CSV recorded product 1, qty 2, total 23,600, paid 10,000. Estimate AsOnBillDate/Latest both ₹136.00 due. |
| Separate Online receipt, Mar 1 | Apply 5,000 against live balance only; don't rewrite bill-paid, bill-date due, CSV, GST or stock. | Manager receipt `AccessDenied`, Owner readbacks unchanged. Owner's `2025-03-01` receipt credited 5,000 on its own ledger row; closing 8,600. Feb 21 stayed 10,000/0 (1); Mar 1 became 0/5,000 (1), displayed as ₹0/₹50. Stored bill total/paid/due/balance remained 23,600/10,000/13,600/13,600; estimate AsOnBillDate ₹136.00 vs Latest ₹86.00. FIFO stayed 19,000. |
| Edit same bill | Keep ID, number, date, original Cash payment and independent receipt; recalculate lines, stock and ledger. | Product 1: 2 × 17,700; product 2: 1 × 5,600. Total 41,000, paid 10,000, bill-date due 31,000, current/stored-at-edit balance 26,000. Estimate ₹310.00 AsOnBillDate vs ₹260.00 Latest. Both Cash Book days unchanged; FIFO 16,500 (2 × 7,000 plus 1 × 2,500). CSV put total/paid on the first line only. |
| Cancel same bill | Retain edited record/number and historical output, remove bill from active books and stock, retain standalone receipt. | Both CSV rows `CANCELLED`; saved total/paid/due/balance remained 41,000/10,000/31,000/26,000. Feb 21 Cash Book 0/0 (0); Mar 1 stayed 0/5,000 (1). Ledger contained only the Mar 1 Online credit, closing −5,000. FIFO restored to 32,000. Cancelled estimate retained ₹410.00 total and ₹100.00 paid; AsOnBillDate ₹310.00 vs Latest ₹-50.00. Undo not part of this joined timeline. |

The ordinary GST control at post and after receipt was HSN `22029920` at 18%: taxable 20,000, tax 3,600 (CGST/SGST 1,800 each, IGST 0), gross 23,600. The edit matched taxable 35,000 and tax 6,000 (CGST/SGST 3,000 each, IGST 0), gross 41,000: `22029920` 30,000 taxable/5,400 tax and `21069099` at 12%, 5,000 taxable/600 tax. Cancel retained those amounts and set the flag. This is ordinary-sale renderer/readback evidence, not a standalone GST lifecycle or operator action. Estimate routes matched `_print` `OnLoad` and `_pdf` `AfterLoad(350ms)` at each stage, not an actual print or saved PDF.

**L05-01 / L06-01 / L18-01 / L18-04 / L19-01 / L19-03, linked archive readback.** [Structured D](../phase2-local/tests/milestone_d_structured.rs) linked `sale-cancelled-id` (Feb 21, #1) and `receipt-standalone-id` (Mar 1, Online 5,000) to the buyer account; the active `sale-active-id` control (Jan 1, #99; 1,100 total, 300 paid) was linked elsewhere. Expected and asserted on source and freshly restored/reopened typed records: estimate #1 dated Feb 21, `CANCELLED`, ₹410.00/₹100.00/₹-50.00 (total/paid/Latest as of Mar 1); escaped FSSAI shown and GSTIN hidden. Receipt of 7,000 on an independent copy gave ₹-70.00; linking the active control to the buyer instead gave ₹-42.00. Reorder default 5 to 13 persisted. Backup and regenerated estimate, ordinary GST, PO documents, Sales CSV and SpreadsheetML matched originals and the fixture assertions; no cached rendering or reseed. Bad JSON, wrong version, invalid date and existing-target restore failed closed. Manager couldn't write the setting, back up or restore, or obtain restricted estimate/GST/PO documents; reopened CSV and workbook returned `AccessDenied`. The scratch outputs weren't retained by this run. This is read-model recovery only.

The [existing signed recovery test](../phase2-local/tests/milestone_d_structured/signed_recovery.rs) ran inside `structured_exports_survive_fresh_recovery`, not as another counted test. Its independent expected displays matched on source and restored data: +150 paise (950−800) → ₹2.00; −150 (650−800) → ₹-1.00; +50 (849−799) → ₹1.00. The last control distinguishes summing exact transactions before rounding from rounding each transaction; missing links and overflow fail closed. This reuses the `250e083` rule and tests; the preceding historical result and artifacts remain intact.

**Related PO fixture, not Batch 2 completion.** The focused setup asserted Feb 10 planned quantities/rates 12 × 100 and 9 × 180 (total 2,820), no stock, receipts or register rows on Save. Feb 12 receipts 5 × 130 and 4 × 210 left 7/5 outstanding and FIFO 1,490; the Feb 11 backdated receipts 3 × 110 and 1 × 190 left 4/4 and FIFO 2,010. Both stages were `PartiallyReceived`; this setup stops before Close Remaining and doesn't join crate dispatch or physical count.

**Sales drilldown and saved closes (same C timeline).** The bill collection was keyed by draft 21, the independent Online collection by fixture-local `SalesReceiptId(1)` (not a persistent receipt identifier). Exact-day queries separated the two. Combined collections went 10,000 → 15,000 → 15,000 → 5,000 paise. Owner copied system figures into separate dated manual closes before cancellation. After cancellation the saved Feb 21 close still held ₹100 Cash while live Cash was ₹0 (₹100 difference); both saved and live Mar 1 still held ₹50 Online (zero difference). Manager ledger, Sales history, live close, copy, save, saved-row read and comparison were denied. No manual close was rewritten to hide the difference.

#### Inventory routing and remaining actions

Use the [source inventory](PHASE1_DISCOVERY.md#source-inventory-and-parity-cases), [case matrix and source-order branches](PHASE1_CASES.md), and [existing evidence by case](MILESTONE_D_COVERAGE.md). Routing includes secondary controls, guard branches and helper-only variants; it isn't a pass. Preserve named historical results and offline test outcomes at their own scope. Other action variants below are not run in the joined billing timeline.

| Group / action | Route and disposition |
| --- | --- |
| L01 shell, startup, arbitration, recovery and upgrades | Batch 3 for synthetic restore/storage analogues; frozen startup, shortcuts, resources, mirror/IndexedDB and schema-upgrade walkthroughs wait for OPEN-008 (L01 first), deployment dependencies OPEN-001; real migration OPEN-002/003/007. |
| L02 Counter/Dashboard, L03 entry, L04 history | Batch 1: navigation, sales versus collections ranges/drilldowns and ageing; draft guards, resume/discard, walk-in/mixed-unit and numbering controls; history search/filter, edit isolation, cancel reason/undo and KPI branches. C covers only the joined checkpoints above. |
| L05 estimate, L06 GST | Batch 1 for saved-vs-live due and ordinary GST before/after edit/cancel. Batch 3 for remaining estimate output/routing, preference controls, ordinary renderer variants and standalone save/view/edit/cancel/delete, GSTIN/state, popup and pagination. Actual output and legacy operator paths wait for OPEN-005/008. |
| L07 PO actions, L08 receiving | Batch 2 for paste/save/validation, receipt progress, rate/quantity guards, close/decline, edit/delete, fallback/quote and receiving-form variants; Batch 3 for supplier-safe documents, print/share and recipient routing. Invalid calendar paste divergence L07-04 waits for OPEN-009; `BillDate` and both mismatch thresholds stay unchanged. |
| L09 catalog/suppliers, L10 crates, L11 stock/FIFO, L12 Godown, L13 reorder/planner | Batch 2: identity, quote and historical reference changes, templates/component dispatch, lot ordering/shortage/conversion/cutoffs, adjustment and fridge, manual Godown versus derived register, threshold/add/copy/checkout. Batch 3 for supplier contact intent and clipboard sink handling. Don't count the partial-PO setup as the connected stock reconciliation. |
| L14 customers/udhaar, L15 Cash Book, L16 reports | Batch 1: receipt/identity/opening/delete and manual close/copy/delete/expense branches; sales/P&L, collections and customer rankings. Batch 2: supplier buys, dead-stock cutoffs, cancellation, buy-rate valuation and identity. Batch 3 for reminder output intents. Joined C doesn't establish manual Cash Book or Reports parity. |
| L17 rate list, L18 settings, L19 backup/restore/export, L20 sync | Batch 3: selection/filter and outputs, business identity/preferences/privacy/modal/activity/clear, folder handle/permissions and save fan-out, export projections and restore checks, local-only cloud/Sheets guards, merges, cursors, snapshots, tombstones, scheduling, readback/conflicts and navigation stubs. Batch 1 uses only the needed sales projections and archive checks above. Real integrations wait for OPEN-002/006; browser/device actions wait for OPEN-005/008. |

### D2: Cadence only; permissions and evidence gates unchanged

- [x] `OPEN.md` and `CLAUDE.md` are unchanged. No model, effort or Bridge configuration change in PC-003. Local SHA-256 of `bridge.toml` is `e2a53f33d79e120f6676d6db11e8df95d6fb7d24407149bc4070d47850625b4b`, matching [DEC-025](DECISIONS.md#dec-025-engines-changed-by-the-owner).
- [x] Reversible local synthetic work only. Manager stays provisional: no invoice, payment, stock reservation/dispatch or posting on reconnect; deny restricted operations and data at the boundary, not just in UI. Owner posting here is explicit simulation, not approval of the production role/data or stale-term authority (OPEN-004).
- [ ] Legacy runtime **not run**: frozen HTML remains unserved under OPEN-008 until the positive control and OS-level deny evidence pass; baseline dependency capture OPEN-001 remains open. No inference of browser parity from renderer or sink results.
- [ ] Protected metadata/real records and hosted tests **blocked** pending separate OPEN-002 and OPEN-006 authorization. Source precedence, invoice and GST/accounting reconciliation remain OPEN-003; no hosted grants, cross-device cache/sync, account or concurrency acceptance from these subprocesses.
- [ ] Installed Windows/macOS/Android workflows, actual print/PDF/clipboard/WhatsApp and device parity **not run**, pending OPEN-005. Migration rehearsal, rollback, accounting/owner sign-off and production cutover remain separately gated by OPEN-002/003/007, including invoice continuity, preservation of post-switch sales, one writable path and distinct cutover approval. No formal phase exit is claimed.

## PC-003 Batch 2: Supplier order through stock, dispatch and valuation reconciliation

**One handoff for Supervisor review.** [PC-003 / DEC-026](DECISIONS.md#dec-026-pc-003-deliver-remaining-local-work-in-three-connected-workflow-batches), plan `82b15ba`; tested `657cc7f` (purchasing `cbbbce0`). Local synthetic development evidence only. The [joined replay](../phase2-local/tests/milestone_b_replay.rs) reuses the original shared [plan](../phase2-local/tests/common/partial_po/plan.rs) and [partial receipt](../phase2-local/tests/common/partial_po/receipts.rs) controls via [purchasing](../phase2-local/tests/milestone_b_replay/purchasing.rs).

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test milestone_b_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

| Saved run | Actual Cargo results |
| --- | --- |
| [B2-657cc7f-focused](../phase2-local/target/B2-657cc7f-focused.log) | **3 passed, 0 failed, 0 ignored**: joined reconciliation, Close Remaining control, L07-03 supplier output control. |
| [B2-657cc7f-offline](../phase2-local/target/B2-657cc7f-offline.log) | **469 passed, 0 failed, 2 ignored** across 41 summaries including the zero-test doc target; includes the focused tests. |

Ignored: `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`, both subprocess entry points dispatched by restart tests, not independent passes. Formatting, all-target Clippy with warnings denied, and locked offline build passed. LSP diagnostics timed out; no LSP pass.

Fixed assertions matched the replay below. A/B are Synthetic A/B (`ProductId(1/2)`); money is in minor units and stock is in packets unless noted. Dates are February 2025 unless specified.

| Inventory route / checkpoint | Fixed values and matched result |
| --- | --- |
| L09/L13/L07, supplier quote to Feb 10 PO Save | Winning supplier quotes A 200 → 100 and B 280 → 180 beat the other supplier's 160/260. Live plan A 12 × 100, B 9 × 180 totaled 2,820. `PO-001` saved Pending at stock 0/0 and FIFO 0, with no receipts or Feb 10 register rows. |
| L08/L11, backdated partial receipts and close | Feb 12 posted first: A 5 × 130, B 4 × 210; stock 5/4, outstanding 7/5, FIFO 1,490. Feb 11 posted second: A 3 × 110, B 1 × 190; stock 8/5, outstanding 4/4, FIFO 2,010 (980/1,030), Feb 11 layers first. Both were PartiallyReceived. Manager close was denied and Owner decline preserved progress; Owner Close Remaining completed the PO with `(received, cancelled, remaining)` A `(8,4,0)`, B `(5,4,0)` without changing receipts, movements, stock, FIFO or ledgers. |
| L10/L11/L12, Feb 13 crate dispatch | Two mixed crates expanded to A 4 and B 2 packets. One Owner post recorded six packets and 1,000 in both sales and received ledgers. Oldest-first depletion was 860; only Feb 12 layers remained, A 4 × 130 = 520 and B 3 × 210 = 630, stock 4/3 and FIFO 1,150. Register closings Feb 11/12/13/14 were 3/1, 8/5, 4/3, 4/3; receipts fell on their own dates and dispatch only on Feb 13. |
| L12, manual Godown | Owner saved and reopened A at 31 cases, edited and reopened the single row at 47 (`back rack`). Manager read/save denied. Billing, stock, FIFO, register and closed PO stayed unchanged; the later physical count also left the 47-case row intact. |
| L11/L12/L13, Feb 15 physical count and reorder | No reorder rows before dispatch; after dispatch both met their thresholds (A 4, suggest 8; B 3, suggest 6). Owner counted B 3 → 5, fridge 0, reason `CountCorrection`, note `two loose packets found`; A stayed 4 and only A remained on reorder. Feb 15 B register was opening 3, received 0, dispatched 0, adjustment +2, displayed received 2, closing 5; Feb 16 carried 5 forward without movement. B kept 630 known FIFO value plus **2 uncosted packets** dated Feb 15, so B total was unknown, not zero; A stayed 520. |
| L16, valuation and cutoffs | [Dead Stock](../phase2-local/tests/milestone_b_replay/count_adjustment.rs) uses last sale strictly before cutoff, not stock as of cutoff: Feb 12/13 empty, Feb 14 and 16 matched current stock at each replay stage. Feb 14 valuation went 1,010 → 1,390 (A 4 × 110 = 440, B 3 → 5 × 190 = 570 → 950), not FIFO. At the Jan 31 report anchor all six months had no bills or revenue/cost; February held the one bill at revenue 1,000, frozen cost 860 and gross 140, unchanged between Feb 14 and 16 report anchors. |

**Crate valuation scope.** The mixed-crate FIFO result above stands as local development evidence for that fixture. The separate [repeated-product L10-01 replay](#pc-003-batch-2-addendum-crate-fifo-and-dead-stock-valuation) matched FIFO depletion but recorded a report valuation parity **MISS** against the source-derived calculation, not a frozen-runtime observation. [OPEN-010](OPEN.md#open-010-repeated-product-crate-valuation-l10-01) remains owner-blocked; [DEC-027](DECISIONS.md#dec-027-defer-repeated-product-crate-valuation-l10-01) defers release costing and report rounding. Neither costing rule is approved for release.

**Lot identity and Manager boundary.** Stock Lots asserts dated active layer order, remaining quantity, unit cost and value; rows are not stable lot IDs, receipt links or original quantities. The local Manager draft check is separate from the inventory fixture: reopened draft 2, dated Feb 16, had A ×1/B ×2, unassigned customer and no crate. Its Rust debug payload was checked for absence of cost, profit, buy-rate, locked-value, supplier and money markers. This is not serialized client, device cache or hosted isolation evidence. The later [B2-MANAGER-SQLITE run](#b2-manager-sqlite-scoped-draft-readback-from-the-batch-2-inventory-replay) inspected the scoped SQLite store directly; the original check did not inspect its stored rows. Manager reads of the posted sale, Stock Lots, register, reorder, physical count, product entry, purchase cost, Dead Stock and monthly/total profit were denied, as were count submit and crate loading.

**Disposition.** [L07-03](../phase2-local/tests/milestone_b_replay/l07_03.rs) ran separately: Pending/partial/closed views and inert print/handoff controls preserved stock, FIFO and ledgers; Manager was denied before sinks. Synthetic routing bytes do not prove PNG rendering or delivery. No test failures in either saved run. L07-04 invalid calendar parity remains blocked on OPEN-009; protected data/hosted tests remain blocked on OPEN-002/006. Frozen browser walkthrough and isolation verification (OPEN-008), installed-device and actual output actions (OPEN-005) were not run. Batch 3 documents/settings/export/recovery was pending when this handoff was written; see the subsequent [Batch 3 development handoff](#pc-003-batch-3-documents-settings-export-and-recovery). Original instructions and gates remain unchanged; no acceptance or phase exit claimed.

## PC-003 Batch 3: Documents, settings, export and recovery

**One Supervisor handoff, local synthetic development only.** [PC-003 / DEC-026](DECISIONS.md#dec-026-pc-003-deliver-remaining-local-work-in-three-connected-workflow-batches), tested revision `eb3e5b7`.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target ALM_STRUCTURED_RETAIN=1 cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test milestone_d_structured --test milestone_d_replay --test preference_replay --test rate_list_replay --test folder_backup_replay --test clear_restore_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [B3-eb3e5b7-focused](../phase2-local/target/B3-eb3e5b7-focused.log): **29 passed, 0 failed, 0 ignored** — structured D 2, replay D 9, preferences 1, rate list 4, folder backup 11, clear/restore 2.
- [B3-eb3e5b7-offline](../phase2-local/target/B3-eb3e5b7-offline.log): **469 passed, 0 failed, 2 ignored** across 41 result summaries including doctests; includes the focused tests. `confirmation::tests::restart::client_worker` and `sqlite_restart_worker` are dispatched subprocess entry points, not independent passes. Formatting, all-target Clippy with warnings denied, and locked offline build passed; LSP diagnostics timed out.

### Retained artifact manifest

The retained file links below are from `structured-d-3511-1795333227465565000`, the directory printed by the original **focused** run. Local byte comparisons matched all 12 output pairs and the archive triplet. The [structured replay](../phase2-local/tests/milestone_d_structured.rs) dropped the source fixture/handle, restored the saved JSON to a fresh path, reopened it, and regenerated from stored records, not saved markup. This is a typed read model, not a full legacy database or posting-authority restore. Later local checks link to their own saved results and logs, not to additional files in this retained directory. HTML files and captured markup are not printed output or PDFs.

| Case / artifact | Source | Restored or regenerated |
| --- | --- | --- |
| L19-01 typed archive | [source.json](../phase2-local/target/structured-d-3511-1795333227465565000/source.json) · [backup.json](../phase2-local/target/structured-d-3511-1795333227465565000/backup.json) | [restored.json](../phase2-local/target/structured-d-3511-1795333227465565000/restored.json) |
| L05-01 estimate markup | [estimate.html](../phase2-local/target/structured-d-3511-1795333227465565000/estimate.html) | [regenerated-estimate.html](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-estimate.html) |
| L05 bill SVG model | [bill.svg](../phase2-local/target/structured-d-3511-1795333227465565000/bill.svg) | [regenerated-bill.svg](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-bill.svg) |
| L06-01 ordinary GST projection | [gst.json](../phase2-local/target/structured-d-3511-1795333227465565000/gst.json) | [regenerated-gst.json](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-gst.json) |
| L06-02 standalone GST recovery | [L06 rounding fixture](#pc-003-batch-3-addendum-standalone-gst-rounding-and-initial-backup-write-rejection); source store and backup JSON written to scratch disk | [L06-STANDALONE-RECOVERY](#l06-standalone-recovery-regenerate-the-same-standalone-gst-bill-after-restore): restored JSON written to a fresh path and reopened; typed invoices matched fixed expectations and originals. Inert Print and Save PDF substitutes captured matching HTML, not physical prints or PDF files. |
| L06-02 / L18-04 standalone GST archive guards and profile recovery | Valid standalone archive and Owner profile stored in scratch JSON | [L06-DUPLICATE-ID](#l06-duplicate-id-reject-duplicate-standalone-gst-ids-on-restore): no fresh file and occupied store unchanged; original bills readable after reopen. [L06-PROFILE-RESTORE](#l06-profile-restore-preserve-standalone-gst-bills-after-an-owner-profile-save): reopened the rewritten source before backup and reopened the fresh restore; changed profile and original bills matched. |
| L07-03 supplier print-route markup | [purchase-order.html](../phase2-local/target/structured-d-3511-1795333227465565000/purchase-order.html) | [regenerated-purchase-order.html](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-purchase-order.html) |
| L07-03 internal PO progress | [purchase-order-readback.txt](../phase2-local/target/structured-d-3511-1795333227465565000/purchase-order-readback.txt) | [regenerated-purchase-order-readback.txt](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-purchase-order-readback.txt) |
| L17 preview | [rate-list-preview.html](../phase2-local/target/structured-d-3511-1795333227465565000/rate-list-preview.html) | [regenerated-rate-list-preview.html](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-rate-list-preview.html) |
| L17 Print | [rate-list-print.html](../phase2-local/target/structured-d-3511-1795333227465565000/rate-list-print.html) | [regenerated-rate-list-print.html](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-rate-list-print.html) |
| L17 Save PDF route | [rate-list-pdf-print.html](../phase2-local/target/structured-d-3511-1795333227465565000/rate-list-pdf-print.html) | [regenerated-rate-list-pdf-print.html](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-rate-list-pdf-print.html) |
| L17 WhatsApp text | [rate-list-whatsapp.txt](../phase2-local/target/structured-d-3511-1795333227465565000/rate-list-whatsapp.txt) | [regenerated-rate-list-whatsapp.txt](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-rate-list-whatsapp.txt) |
| L17 WhatsApp URI | [rate-list-whatsapp-uri.txt](../phase2-local/target/structured-d-3511-1795333227465565000/rate-list-whatsapp-uri.txt) | [regenerated-rate-list-whatsapp-uri.txt](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-rate-list-whatsapp-uri.txt) |
| L19-03 Sales CSV | [sales.csv](../phase2-local/target/structured-d-3511-1795333227465565000/sales.csv) | [regenerated-sales.csv](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-sales.csv) |
| L19-03 SpreadsheetML (XML, not native Excel readback) | [workbook.xls](../phase2-local/target/structured-d-3511-1795333227465565000/workbook.xls) | [regenerated-workbook.xls](../phase2-local/target/structured-d-3511-1795333227465565000/regenerated-workbook.xls) |
| L19-02 / L19-08 partial folder backup | [Initial write rejection and success control](#pc-003-batch-3-addendum-standalone-gst-rounding-and-initial-backup-write-rejection); [earlier Connect and retry](#folder-backup-scheduling-and-reconnect) | [L19-LATE-RESTORE](#l19-late-restore-recover-the-current-copy-after-a-partial-folder-backup): Manual Save reported failure after injected dated publication failure. The current JSON was written and read back, the dated copy kept its old bytes, and the current payload restored to a fresh file and reopened. The local filesystem returned `AlreadyExists` at the occupied path; neither backup changed during recovery. |

**Matched controls and limits.** The cancelled Feb 21, 2025 bill #1 is from the C fixture; the Mar 1 Online receipt of ₹50 is a separate linked record. As of Mar 1, Latest shows ₹−50.00, not the ₹310.00 bill-date due; historical total/paid remain ₹410.00/₹100.00. The active control belongs to another account. Exact signed and aggregate-first rounding controls used separate copied archives at fixed cutoffs, not arbitrary-date or live-clock evidence. CSV and SpreadsheetML have different Sales schemas/order and preserve first-line-only bill totals; the JSON retains nested crate components, links and the standalone receipt. The SVG is generated model output, not a native bill image or layout acceptance. The retained `gst.json` pair contains cancelled ordinary-sale tax projections; the standalone GST evidence comes from the separate runs linked above. The archived Feb 10 `PO-001` comes from the shared partial-PO fixture, not the completed Batch 2 order: received 8/5, outstanding 4/4. Supplier HTML shows original quantities and MRPs, not buy rates, receipt progress or total; the internal readback retains progress. PO print intent is delayed 350 ms. Rate-list print/PDF routes record two `_rl` popup attempts (`width=820,height=900`) and identical inert HTML, not PDFs. The filtered Alpha selection persisted after being hidden; picker ₹123 versus escaped preview/text ₹123.46, with no buy cost or unselected rows. The text and percent-encoded `wa.me` URI were captured, not opened or sent.

**Settings, restore and access (L18-01/04, L19-01/03).** Reorder default 5 → 13 survived reopen and restore. The primary estimate shows escaped FSSAI and hides GSTIN. A separate two-directory simulation switched explicit visibility to GSTIN on/FSSAI off; its [origin estimate](../phase2-local/target/structured-d-3511-1795333227465565000/device-recovery/origin/estimate.html) and [destination estimate](../phase2-local/target/structured-d-3511-1795333227465565000/device-recovery/destination/estimate.html) matched, and both business files matched the [scenario backup](../phase2-local/target/structured-d-3511-1795333227465565000/device-recovery/backup.json). Bill body, records and exports were unchanged. Origin dark/privacy on/Latest and destination light/privacy off/AsOnBillDate stayed local, absent from the business archive. Malformed JSON, version 2 and invalid Feb 31 did not create a fresh destination; valid restore could not overwrite an existing destination. The two-directory invalid attempts preserved both business and preference state. Manager setting/profile mutations, restricted documents (estimate/bill, GST, PO and Rate List), backup and restore were denied where exercised; CSV and SpreadsheetML were denied on both source and reopened store. These are local API checks, not device isolation.

### Companion checks and dispositions

The companion targets run their own fixtures; they do not jointly operate on the retained archive.

| Saved focused target / case | Observed scope |
| --- | --- |
| `milestone_d_replay` — L05-02–05, L06-01, L07-03, L13-03, L19-01 | Dated billing/SQLite readback with inert estimate `_print` on load and `_pdf` after 350 ms, share/clipboard requests and copied CSV (not regenerated there). Separate tests exercised active Sales-row contact routing, cancelled history reopen/text fallback and Manager denial before callbacks. PNG helper used fixture bytes for blob/data-URL branches; null did not retry the helper, estimate used its separate canvas fallback, PO used text without a second render. The logged scratch report directory is not retained; no native image or output delivery claim. |
| Shared partial-PO setup in both D targets | Each target counts its setup test once; the Feb 12/11 receipts stop at PartiallyReceived, before Close Remaining. Neither adds a Batch 2 dispatch/count run. |
| `preference_replay` — L18 presentation/privacy | Successful/failed saves and read failure checked current versus reopened theme, masking and balance mode, with business bytes unchanged. Fixed Mar 1 Latest ₹90 versus bill-date ₹150 belongs to this fixture. Privacy on/off did not change Manager denials or provisional draft save/reopen. |
| `rate_list_replay` — L17 | Independent selection/session, multi-brand sort with catalog order within groups, exact inert outputs with restricted fields excluded, and empty/blocked-popup cases. |
| `folder_backup_replay` — L19-02/05/06/07/08 | Real scratch JSON files with simulated folder handles, permissions, and failure injection: same-day preservation and rollover, burst timer replacement and execution-time data/permission, no prompting on auto/restore, manual permission and reconnect, token reopen/false-store/denied-connect, picker cancel/failure, and dated publication failure after current close with retry. See the later partial-backup restore evidence in the manifest above. No browser folder handles or installed-device durability. |
| `clear_restore_replay` — L01 arbitration / L18 clear / L19 restore | Typed subset and simulated slots: decline, both writes, either split write, highest revision, mirror on equal revisions even with different data, and imported revision 3 → 4. Mirror-only clear allowed primary revision 9 to win; follow-up wrote revision 10 to both, assuming success. No browser persistence, transport, watermarks or folder handles. |

**Not run / blocked.** Actual print/PDF generation, native image/layout checks, clipboard/share/WhatsApp actions, Excel opening and installed-device workflows were not run (OPEN-005). Frozen runtime and browser isolation verification were not run (OPEN-008). L20-01–04 guards/merge/rebuild, L20-05/06/10/14/18 Sheets push/readback/navigation, L20-07/08 pricing snapshots/deltas, and L20-09/11/12/13/15/16/17 cloud scheduling/tombstones/mirror/pull were not established by these runs: local slot arbitration and folder scheduling above are not sync transports or convergence tests. Hosted/protected-data evidence remains blocked (OPEN-002/006). See [case dispositions](MILESTONE_D_COVERAGE.md) for earlier scoped results and remaining variants. No owner acceptance or phase exit claimed.

## PC-003 Batch 3 addendum: L20 sync replay reconciliation

**Separate Supervisor follow-up at `289a1f5`, development evidence only.** The prior Batch 3 runs and artifact manifest remain valid at their recorded scope. This addendum maps the saved runs to the [L20 case matrix and source-order audit](PHASE1_CASES.md).

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test l20_cloud_replay --test l20_records_replay --test l20_mirror_replay --test l20_sheets_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [B3-L20-289a1f5-focused](../phase2-local/target/B3-L20-289a1f5-focused.log): **47 passed, 0 failed, 0 ignored** — cloud 16, records 9, mirror 5, Sheets 17.
- [B3-L20-289a1f5-offline](../phase2-local/target/B3-L20-289a1f5-offline.log): **516 passed, 0 failed, 2 ignored** across 45 summaries including the zero-test doc target; includes the focused tests. Individually ignored: `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`, subprocess entry points dispatched by their restart tests, not independent passes.
- Formatting, all-target Clippy with warnings denied, and locked offline build passed at the tested checkpoint; LSP diagnostics timed out. The commands above document the saved runs, not new executions for this addendum.

**Evidence boundaries.** [Cloud](../phase2-local/tests/l20_cloud_replay.rs), [records](../phase2-local/tests/l20_records_replay.rs), [mirror](../phase2-local/tests/l20_mirror_replay.rs) and [Sheets](../phase2-local/tests/l20_sheets_replay.rs) are four source-derived Rust models under `tests/`, not shipping sync code or executions of the frozen HTML. RPC/POST/JSONP/navigation entries are captured in process, with scripted replies and clock steps; they are not network traffic. Merge, timers, callback and UI flags are modeled in memory. Where checked, reopened copies, progress/stamp checkpoints and serialized payloads are scratch files; modeled write failures are injected, not OS failure tests. A file readback is not IndexedDB, localStorage, or deployed-service durability.

| Case | Observed local disposition | Remaining scope |
| --- | --- | --- |
| L20-01 | With both integrations off, **zero requests** and the guarded save in both reopened DB copies. Separately exercised cloud disabled and each missing URL/key/token, plus missing Sheets URL. | No browser storage, OS egress positive/deny control or installed-device save. |
| L20-02 | Captured 100+1 pushes and paged pulls; sent timestamps advanced `pushed`, echoes and older/equal versions were skipped, versioned meta/stock preserved local fields. A later **push** rejection left the stale-conflict winner in RAM only: progress stayed at pushed 10/seq 70 and both files at baseline; retry resent earlier peers. A later **pull** rejection left file-backed seq 80 ahead of DB rev 40, with applied data not durable; successful comparison reloaded rev 41 at seq 80. | No deployed ordering, transaction or convergence proof. Tombstone and busy-view controls are separate below. |
| L20-03 | Scripted revoked/401/403 stopped cloud locally; ordinary failures warned on the third silent failure and the next pull recovered. Optional mirror/snapshot rejection did not undo the completed record save or advance optional success timestamps. | No actual credential revocation, reconnect or hosted permissions test. |
| L20-04 | First upload rewound the push watermark while preserving the pull cursor, then saved even when the explicit snapshot rejected. Daily snapshot used the strict time/idle gate. Confirmed rebuild split safety copy, replacement and catch-up; checked absent/malformed/migration/RPC failures and split write outcomes against reload. A success notice did not guarantee the replacement won reload. | No deployed RPC schema, real migration pipeline, interruption recovery or cross-device convergence evidence. |
| L20-05 | Captured immutable full-DB POST body with device/time stamp. Opaque POST alone did not confirm; matching stamped readback at callback advanced confirmation, mismatch/failure did not. Frozen-clock trailing checks captured the stamp at fire time and overlapping confirmations used their own stamps out of order. | No browser fetch/opaque-response behavior, Apps Script execution or live workbook readback. |
| L20-06 | New unseen foreign stamp blocked normal push; Later kept conflict, confirmed Force bypassed precheck, and Pull Latest waited for confirmation. Older/equal/same-device/unreadable prechecks, missing/failed/malformed pull, and sidebar precedence/stale click were modeled. Valid pull replacement, seen-stamp checkpoint, primary completion and reload selection were checked separately; success feedback did not prove durability. | No real dialogs, multi-device conflict handling, workbook authority or reconciliation decision (OPEN-002/003). |
| L20-07 | Shared pricing helper modeled both editor effects, contact fallback and quoted-contact column retention. Files verified raw order and quote maps for full copies; JSON restore rewound pushed watermark, rebuild set its cursor before separate catch-up, and Sheets replacement preserved its cursor. Missing/non-array raw lists migrated to empty without moving quotes. | Actual editor entry points, full legacy DB migration and service-sourced snapshots not exercised. The three replacement routes are independent typed fixtures. |
| L20-08 | Captured ordinary envelopes carried stamped contacts and product quotes but no outgoing raw `priceSuppliers`; divergent receiver kept its raw list, new contact preceded contact-only fallbacks, quote alone added no column and contact tombstone did not run local retention. File serialization/readback is scoped to the model. | Generic unsolicited inbound raw-list collection was not established; no service filtering or convergence claim. |
| L20-09 | Modeled the sync timers, **not** the folder backup timer: 3,000 ms cloud debounce, missing prerequisite checks, and no dispatch or automatic retry on disabled/busy/missing DB at fire. Separately stepped the 15,000 ms interval with strict >55,000 ms gate and hidden/visible paths. With both configured, Sheets fired before cloud. | No actual browser timer/visibility callbacks or elapsed-time measurements; no full interval-by-visibility-by-entry-guard cross-product. |
| L20-10 | Replaced 2,500 ms Sheets timer on burst; callback used current URL (added/removed), recent direct POST versus stale precheck, and silent rejected POST without extra requests or file changes. Silent conflict behavior is separately scoped under L20-06. | No live timer, browser network, or full combined scheduling/conflict/storage-failure matrix. |
| L20-11 | Repeated GST helper deletion refreshed the same marker, advanced version/time/device, and enforced strict outgoing watermark. Equal/older/newer marker replay and independent row removal checked, with sender/receiver file readback. | Second helper call is not a second UI delete; no hosted retention or replay. |
| L20-12 | Both update/delete orders ended with the ordinary row absent and marker retained, with the same-ID other collection unchanged; checked serialized final states. | Not a meta/stock merge or proof of server ordering. |
| L20-13 | Local 4,000-mark boundary retained array order; refresh did not move slot; exceeding cap kept last 3,000. Inbound append did not trim. Retained marker blocked an otherwise applicable update; trimmed marker did not, with fixture file readback. | No service retention or actual resurrection inference. |
| L20-14 | Conditional Open Sheet captured configured URL plus literal `?action=open`, target `_blank`; absent URL gave no navigation request. | No browser Settings rendering, popup, navigation, workbook access or alternate URL-shape check. |
| L20-15 | Captured five derived tabs (Day Summary, Sales, Udhaar, Stock, Payments) with 45-day cutoff and per-tab rounding; not record envelopes, a full snapshot or a stamped Sheets POST. Strict >15-minute dispatch, completion timestamp, rejection/retry and failed checkpoint file write were distinguished; separate daily snapshot gate remained independent. | No actual remote tab materialization/persistence, live timezone behavior or authority claim. |
| L20-16 | Empty terminal pull took 2 calls (seq 72), cap took 200 (seq 270); both kept DB copies at rev 40. A failed progress write did not become the next durable starting cursor. | Empty-page cap fixture is not a loaded/mixed-page service run; no browser cursor storage. |
| L20-17 | Applied pull saved even when modal, current bill/GST draft or INPUT/SELECT/TEXTAREA suppressed redraw. Idle and off-screen bill/GST drafts allowed redraw in the recorded view. | No actual DOM focus, active editing preservation or full redraw screen matrix. |
| L20-18 | Captured modeled script/callback registration and cleanup for success, load error and no callback; no DOM or script execution. | No actual script load, browser failure/timing integration or remote endpoint behavior. |

**Prerequisites still open.** The source-only gaps in the table are not local test failures. Actual frozen-browser and OS-level egress evidence was **not run**: OPEN-008 requires the positive control and OS deny evidence before serving the frozen baseline, with L01 first. Installed-device checks remain unrun (OPEN-005). Hosted schema/permissions, real data, cross-device persistence and remote acceptance remain **blocked** pending separate authorization (OPEN-002/006); source authority/reconciliation remains OPEN-003. No credentials or external services were used, no artifacts were rebuilt, and no parity, acceptance or phase exit is claimed.

## PC-003 Batch 1 addendum: Named-customer undo of an edited invoice

**Local synthetic development at `5aa66d2`.** [L04-02](PHASE1_CASES.md#counter-checkout-edit-and-outputs) and linked estimate, ledger, Cash Book and stock checks. The [joined replay](../phase2-local/tests/milestone_c_replay.rs#L200-L221) uses [undo readback](../phase2-local/tests/milestone_c_replay/undo.rs) and [dated books and saved-close checks](../phase2-local/tests/milestone_c_replay/books.rs).

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test milestone_c_replay -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [B1-UNDO-5aa66d2-focused](../phase2-local/target/B1-UNDO-5aa66d2-focused.log): **1 passed, 0 failed, 0 ignored**. Undo and books are assertions within that one test.
- [B1-UNDO-5aa66d2-offline](../phase2-local/target/B1-UNDO-5aa66d2-offline.log): **516 passed, 0 failed, 2 ignored** across 45 summaries, including doctests. The ignored entries are subprocess workers `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`. Formatting, Clippy and build passed; LSP diagnostics timed out.

Amounts are paise. The fixed identity was `DraftId(21)`, invoice #1, dated 2025-02-21, for `milestone-c-buyer` (Synthetic Buyer). The fixed undo control was equality to the **edited** readback, not the pre-edit sale. Observations matched:

| Checkpoint | Fixed control and observed readback |
| --- | --- |
| Before edit, after independent receipt | Original bill A 2 × 11,800, total 23,600, Cash 10,000; bill-date due 13,600 and Latest 8,600 after the separate 2025-03-01 Online receipt of 5,000. FIFO remaining value 19,000. |
| Edited | A 2 × 17,700 plus B 1 × 5,600 = 41,000. Same Cash payment, bill-date due 31,000, Latest and ledger closing 26,000. FIFO remaining A/B 2/1 worth 16,500; February sales/cost/profit 41,000/15,500/25,500. CSV totals/paid only on the first line. |
| Cancelled | Edited record and 31,000 bill-date due retained; both CSV rows marked `CANCELLED`. Active February sales/cost/profit and live bill Cash were zero; FIFO returned to 4/2 worth 32,000. The sole ledger collection was the March Online receipt; Latest and ledger closing were −5,000. Manager undo returned `AccessDenied` with the cancelled readback unchanged. |
| Owner undo | Same edited review/receipt, posted count, lots, previews, CSV and report readback as before cancellation; no new invoice or duplicate payment. Both CSV flags cleared and ordinary GST matched the edited active projection. Bill-date/Latest estimates returned to ₹310.00/₹260.00. Exactly one Feb 21 bill ledger debit 41,000 and Cash credit 10,000, plus one Mar 1 Online credit 5,000; combined collections 15,000 and ledger closing 26,000. Sales drilldown identified the separate receipt as fixture-local `SalesReceiptId(1)`, not a durable receipt ID. |

**Read-only close comparison.** The same in-memory `ManualCashBook` BTreeMap supplied both saved rows by their original, distinct row IDs, with no resave. Cancellation left the saved Feb 21 ₹100 Cash intact against live ₹0; undo restored live ₹100 and zero difference. Mar 1 remained ₹50 Online with zero difference throughout. Manager ledger, history, live close, copy, save, row read and comparison were denied in the linked controls.

**Storage boundary.** [SQLite setup](../phase2-local/tests/milestone_c_replay/start.rs#L22-L42) persisted only the original Manager provisional draft in `synthetic-drafts.sqlite3`: draft 21, selected buyer, Feb 21 date and A ×2. A fresh handle reopened it without reseeding and supplied it to the Owner fixture; it reopened unchanged again after the initial post/retry checks. `RequestId(1)` lost-reply/exact-retry and changed-payment conflict were simulated in that in-memory fixture, not a restarted posting authority. The posted and edited invoice, payment/ledger effects, cancellation/undo, FIFO and reports, and saved manual closes were not persisted or reopened from SQLite. No undo or saved-close durability is established. Formal phase gates are unchanged; no acceptance or phase exit claimed.

## PC-003 Batch 2 addendum: Crate FIFO and Dead Stock valuation

**Local synthetic development at `137407e` (crate `46f0d0f`).** Follow-up to the crate and Dead Stock scope limits at [line 490](#L490) and [line 2148](#L2148); prior results and criteria stand.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test l10_crate_fifo_replay --test l16_dead_stock_replay -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --lib dead_stock -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [B2-STOCK-137407e-focused](../phase2-local/target/B2-STOCK-137407e-focused.log): **18 passed, 0 failed, 0 ignored** (crate 2, Dead Stock model 4, filtered library 12; library filter excluded 308).
- [B2-STOCK-137407e-offline](../phase2-local/target/B2-STOCK-137407e-offline.log): **522 passed, 0 failed, 2 ignored** across 46 summaries, including the zero-test doctest target. Ignored: `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`, dispatched subprocess entry points. Formatting, all-target Clippy with warnings denied, and locked offline build passed; LSP diagnostics timed out.

**L10-01 — FIFO matched; report parity MISS.** The [crate replay](../phase2-local/tests/l10_crate_fifo_replay.rs) received Feb 12 first (5 × 275 paise), then backdated Feb 11 (3 × 125), for 8 packets worth 1,750. Two crates of the same product dispatched on Feb 13, at revenue 1,000. Review did not dispatch, and Manager review/confirm were denied. The fixed values below matched Rust lots/register/monthly report and, separately, the [source-derived calculation](../phase2-local/tests/l10_crate_fifo_replay/source.rs), not a frozen-runtime execution. Costs are paise unless marked ₹.

| Component packet demands | Rust dispatch → remaining Feb 12 layer | Rust FIFO/report cost; gross | Source-derived report cost; display | Sequential per-crate rounding / separate component rounding controls |
| --- | --- | --- | --- | --- |
| `[3,2]` | 5 → 3 × 275 = 825 | 925; 75 | 626 (₹3.13 per crate); ₹6 | 926 / 926 |
| `[3,1]` | 4 → 4 × 275 = 1,100 | 650; 350 | 500 (₹2.50 per crate); ₹5 | 650 / 652 |

The source calculation reuses the oldest cost for the second component before advancing its offset, then rounds per crate before extending and rounding the display. The controls separate allocation from rounding; passing the differential assertions does not make either case a parity pass. Rust accepted 6 pieces per crate at pack size 4 because two crates yield a whole 3-packet component demand. Two separate half-packet demands (62.5 paise each in the source model) were rejected as `InvalidAmount` even though together they make one packet; a ₹1.125 receipt rate is not representable as integer `Money`. Repeated demands exceeding stock returned `InsufficientStock`. Rejections left stock, movements, posted count and ledger unchanged.

**L16-02–05 — Dead Stock scopes remain separate.** The [library tests](../phase2-local/src/confirmation/reporting/dead_stock_tests.rs) exercise the Rust report; the [integration model](../phase2-local/tests/l16_dead_stock_replay.rs) is source-derived only.

- **Action-created Rust sale:** ID 1 sold Oct 4, 2024; Oct 4 cutoff excluded equality, and Oct 5/6/7 retained Oct 4 as last sale with 4 packets, despite a separately seeded stale ID 91 sale on Oct 6 with the same label. Direct and crate sale rename controls followed the retained ID. Cancellation/undo moved actual stock and changed report membership; positive current stock, stable ties/cap, overflow and Manager denial were checked separately.
- **Private seeded Rust history:** an undated sale still depleted stock but did not supply a last-sale date. Undated-only left 4 packets/last `None`; with an older dated sale, 3 packets remained/last Oct 3. Public posting rejected missing date (`MissingBillDate`) and unknown product (`InvalidDraft`); seeded history is not an alternate public posting route.
- **Name-only helper, not Rust posting:** exact current label resolved the unkeyed line; case mismatch fell back to a separate name key, stale explicit ID stayed stale, and retained ID survived a label change. Oct 4 equality was excluded and Oct 3 qualified. The source model also allowed fractional stock/value: 2.5 packets gave raw ₹10.625, displayed ₹11, versus modeled FIFO ₹65; raw-value order was independent of equal rounded display. No Rust ingestion of name-only history, fractional stock, or sub-paise money was shown.
- **Buy-rate estimate is not FIFO:** ID 1's 4 × 325 = 1,300 versus 500 FIFO; the mixed undated/dated seed gave 975 versus 420. Catalog buy won 950 over a registered 720; a buy edit gave 1,690 versus unchanged FIFO 200, and receipt-updated buy gave 3,705 versus FIFO 1,435. Cutoffs filter last sale against current stock, not stock as of the cutoff.

No frozen runtime, hosted or production evidence. The parity miss records a difference, not an approved change to valuation or an accounting rule. Formal gates remain unchanged; no acceptance or phase exit claimed.

## PC-003 Batch 3 addendum: Standalone GST rounding and initial backup write rejection

**Local synthetic development at `f52d549` (GST `6ee53ed`).** An interim GST test failed and its retry timed out during uncommitted parallel development; no cause was established. The final saved runs below are separate from those attempts.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test gst_preview_replay --test folder_backup_replay -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [B3-GST-BACKUP-f52d549-focused](../phase2-local/target/B3-GST-BACKUP-f52d549-focused.log): **18 passed, 0 failed, 0 ignored** (GST 5, folder backup 13).
- [B3-GST-BACKUP-f52d549-offline](../phase2-local/target/B3-GST-BACKUP-f52d549-offline.log): **525 passed, 0 failed, 2 ignored** across 46 summaries, including the zero-test doctest target. The ignored entries are dispatched restart workers `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`.
- Formatting passed. Lint and build are tracked separately from these test logs; LSP diagnostics timed out.

**L06-02 — ₹105 inclusive at 18%.** The [standalone action replay](../phase2-local/tests/gst_preview_replay/rounding.rs) used Owner form, Save & View, and saved-record readback/reprint for intra-state `GstBillId(91)`, invoice #47 dated 2025-01-02. Per line, the source-derived raw taxable amount was ₹5250/59, tax ₹945/59, and each half ₹945/118. The fixed values and observed saved/readback values are in paise, ordered taxable, tax, CGST, SGST, IGST, total:

| Fixture | Fixed expected | Observed |
| --- | --- | --- |
| One ₹105 line | `[8898, 1602, 801, 801, 0, 10500]` | `[8898, 1602, 801, 801, 0, 10500]` |
| Two ₹105 lines | `[17797, 3203, 1602, 1602, 0, 21000]` | `[17797, 3203, 1602, 1602, 0, 21000]` |

The multiline summary rounds raw aggregates independently: taxable ₹177.97, tax ₹32.03, CGST and SGST ₹16.02 each, grand total ₹210.00; it neither sums the displayed ₹88.98 line values nor forces the rounded halves to equal the rounded tax. No Round Off row. Manager save/reprint denied before sinks; stock, movement, ordinary posting, ledgers and customer due remained unchanged. Print/Save PDF captured equal HTML; companion popup and 12/13/20/32/33-row pagination checks were inert. This is standalone fixture evidence, not disk restart, ordinary-sale GST, rendered PDF, or accounting approval.

**L19-08 — initial current write rejection.** The [connection replay](../phase2-local/tests/folder_backup_replay/connection.rs) seeded two occupied files with distinct raw JSON bytes: `ALM_data.json` (`old current`, `last_file_backup:41`) and `ALM_backup_2024-05-01.json` (`old dated`, `last_file_backup:37`), both with `backup_folder:"new"`. The attempted payload was `{"records":["initial connect"],"meta":{"backup_folder":"new","last_file_backup":7}}`. As fixed, the injected current-write rejection occurred **before accepting bytes**, with trace `query → current-write-failed`: both files read back their own unchanged old bytes, with no current close or dated attempt; modeled last backup stayed 7 and daily unset. “Backup folder set” still appeared and the modeled token reopened as `new`. On a fresh equivalent sandbox, the success control traced `query → current-closed → dated-staged → dated-closed`; both existing destinations read back the exact new payload, with modeled last backup 100 and daily `2024-05-01`. This is distinct from the companion later dated-publication failure after current close. It proves neither crash/OS atomicity nor browser file-handle durability.

The prior [`d6ac8d9` crate parity miss](#pc-003-batch-2-addendum-crate-fifo-and-dead-stock-valuation) and [`OPEN-010`](OPEN.md#open-010-repeated-product-crate-valuation-l10-01) / [`DEC-027`](DECISIONS.md#dec-027-defer-repeated-product-crate-valuation-l10-01) deferral at `c20d0d3` are unchanged: neither source-derived saved cost nor depleted-lot cost is approved for release. Frozen runtime and formal acceptance gates remain unchanged; no phase exit claimed.

## PC-003 Batch 3 addendum: L20 inbound pricing, cloud callbacks and mixed pull cap

**Test-only local development at `7cde982`.** Fixed assertions matched the observations below; recorded requests are in-process, not network calls. No frozen browser or hosted service was exercised.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test l20_records_replay --test l20_sheets_replay --test l20_cloud_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [B3-SYNC-7cde982-focused](../phase2-local/target/B3-SYNC-7cde982-focused.log): **46 passed, 0 failed, 0 ignored** (records 10, Sheets 19, cloud 17).
- [B3-SYNC-7cde982-offline](../phase2-local/target/B3-SYNC-7cde982-offline.log): **529 passed, 0 failed, 2 ignored** across 46 summaries. Ignored subprocess entry points: `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`. Formatting, all-target Clippy with warnings denied, and build passed; LSP diagnostics timed out.

**L20-08 — inbound is not outgoing.** The [delta replay](../phase2-local/tests/l20_records_replay/pricing_deltas.rs) captured a pull from seq 41, limit 500, for `synthetic-receiver`. Scripted input was `priceSuppliers/ps-inbound` v2, m70, from `synthetic-sender`, with name `Existing Contact` and `extra.synthetic=true`. It applied once; cursor became seq 42 with pushed watermark still 9. Reopened JSON kept the object intact ahead of the strings `Receiver Raw` and `ps-inbound`; the modeled visible headers were `[object Object]`, `Receiver Raw`, `ps-inbound`, `Existing Contact`. The ordinary outgoing envelope list contained only product `p-quote` v3/m10 with quote 630 for `Existing Contact`, not the raw list or inbound object. This is a generic inbound model branch, not evidence that a service sends or accepts it.

**L20-09 — callback, entry and dispatch are separate.** The [clock-driven matrix](../phase2-local/tests/l20_sheets_replay/cloud_schedule_cases.rs) checks cloud sync, not the folder timer:

| Trigger | Fixed and observed |
| --- | --- |
| Save | Disabled or missing URL/key/token called kick without arming. Two eligible saves 500 ms apart replaced the 3,000 ms timeout (due at +3,500 ms). The replacement fired and entered sync for ready, disabled, missing-token, busy and missing-DB states; only ready captured `sync_pull`. No self-retry. Both files retained the two saves at rev 42, separate from dispatch. |
| Interval | At the 15,000 ms tick, visible/ready at ages 54,999 or 55,000 ms did not enter; 55,001 ms entered and dispatched. Disabled, missing token or hidden stopped before entry; busy and missing DB entered without dispatch. No file writes. |
| Visibility | Hidden event did not kick; visible event kicked without an age check and replaced the pending timeout when configured. Disabled configuration did not arm. Becoming hidden before the replacement fired did not stop entry; across the same five entry states only ready dispatched. No file writes. |

**L20-16 — mixed cap and continuation.** The [cap fixture](../phase2-local/tests/l20_cloud_replay/pull_cap_tests.rs) asserted all 200 pulls (`since` 70 through 269, limit 500), all pages `more=true`, and a separate successful checkpoint per page. It applied Products/1 v3, Customers/7 v1 then v2, and Stock/20 v1 on the capped tail. It skipped local echo Products/9 v9, equal and older Products/1 v3/v2, and tombstoned Products/8 v99. Durable seq reached 270; mirror had rev 41 before the pending primary settled. After settlement both independently reopened copies matched **rev 41**: Stock/20 v1, Customers/7 v2, Products/1 v3, Deleted/8 v4. The next invocation used `since=270` then `275` (limit 500); it added Products/21 v1 and upgraded Stock/20 to v2, skipping equal Customers/7 v2 and echo Products/9 v10. At durable seq 280 both reopened copies matched **rev 42**: Products/21 v1, Stock/20 v2, Customers/7 v2, Products/1 v3, Deleted/8 v4. File readback after modeled settlement is not browser or service durability.

No network, production, parity acceptance or phase exit claim. [DEC-027](DECISIONS.md#dec-027-defer-repeated-product-crate-valuation-l10-01) and [OPEN-010](OPEN.md#open-010-repeated-product-crate-valuation-l10-01) remain unchanged.

## Development reconciliation: PO receipt identity and delta selection

**Tested `cef20dc`.** Follow-up to the [receipt identity case](PHASE1_CASES.md#bounded-receipt-cost-and-supplier-quote-helpers-not-run) and [SRC-STK / SRC-PRODUCT crosswalk](PHASE1_DISCOVERY.md#per-record-source-crosswalk). The legacy-shaped records replay and the public Rust receiving replay are independent synthetic fixtures; matching IDs or document numbers do not link them.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test l08_public_receiving_replay --test l20_records_replay -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [PO-IDENTITY-cef20dc-focused](../phase2-local/target/PO-IDENTITY-cef20dc-focused.log): **13 passed, 0 failed, 0 ignored** (public receiving 2, records 11).
- [PO-IDENTITY-cef20dc-offline](../phase2-local/target/PO-IDENTITY-cef20dc-offline.log): **532 passed, 0 failed, 2 ignored** across 47 summaries. Ignored subprocess workers: `confirmation::tests::restart::client_worker` and `sqlite_restart_worker`. Formatting, build and Clippy passed; LSP timed out.

**Legacy-shaped records model (L08-01 / L20-02).** In both [receipt controls](../phase2-local/tests/l20_records_replay/receipt_cases.rs), fixed expectations matched before, after and on reopen. Catalog order is ID `1` then `2`. Parent `po-receipt` (`PO-001`, dated 2025-02-11, `created=90`, supplier `Synthetic Supplier` / `s-receipt`, note `Synthetic receipt fixture`, not cancelled) retains those fields. Line index 0 retains PID `2`, item `Synthetic B` in the unique case or `Synthetic A` in the seeded exact-duplicate case, ordered 2 and cancelled 0. It changes from received 0, rate ₹2, no receipt array, to received 2, rate ₹3, and receipt ordinal 1 (index 0): 2025-02-12, 2 packets at ₹3. Parent stamp changes from `(1,99,synthetic-before)` to `(2,110,synthetic-receiver)`.

Money below is **rupees in legacy JSON**; value tuples are `(avgCost, buyRate, margin, sellRate, quote)`, with quote key `Synthetic Supplier` throughout. Stamp tuples are `(_v,_m,_d)`; `_m` is a synthetic clock tick, not the receipt document date. Both products start at stamp `(1,100,synthetic-before)`.

| Control / product | Exact name | Before → after values | After stamp |
| --- | --- | --- | --- |
| Unique / `1` | Synthetic A | `(1,1,4,5,1)` unchanged | `(1,100,synthetic-before)` |
| Unique / `2` | Synthetic B | `(2,2,3,5,2)` → `(2.5,3,2,5,3)` | `(2,110,synthetic-receiver)` |
| Duplicate / `1` | Synthetic A | `(1,1,4,5,1)` → `(2,3,2,5,3)` | `(1,100,synthetic-before)` |
| Duplicate / `2` | Synthetic A | `(2,2,3,5,2)` unchanged | `(2,110,synthetic-receiver)` |

The duplicate model mutates the first exact-name product but stamps the PID-resolved second product. ID-based on-hand moves from `[2,2]` to `[2,4]` in both cases; name-based reads show `[2,2]` after receipt in the duplicate case versus `[2,4]` in the unique case. Opening slots stay unchanged. The model revision goes 4 → 5 and adds `grn` activity `lg-receipt` at stamp `(1,110,synthetic-receiver)`.

**Selection versus full-copy readback.** At the same synthetic clock boundary, strict `_m > pushedM` selects nothing before receipt at `pushedM=100`. After receipt, watermarks 100 and 109 both select, in order, `purchaseOrders/po-receipt`, `products/2`, and `log/lg-receipt`, with their exact post-state payloads; 110 selects nothing. The duplicate's mutated `products/1` is excluded at equality with 100, not because its content is unchanged. The test wrote `receipt-full.json`, dropped the model and reopened it, verifying both products, the nested receipt, ID-based stock and the asserted selection at 100 and 110. Selection is not sending, acknowledgment or receiver persistence; the reopened scratch JSON is not a hosted or browser write. An absent delta proves neither prior upload nor data loss nor source authority.

**Public Rust receiving and catalog guard (L08-01 / L09-01).** The [public replay](../phase2-local/tests/l08_public_receiving_replay.rs) independently exercised unique registered purchase names and trusted registration of the same purchase name for both IDs. Public catalog creation/edit rejected an exact duplicate and the padded case-variant edit; the two catalog rows remained `Synthetic A` / `Synthetic B`. In both receiving controls, the same PO ID, supplier and note survived: `PO-001` dated 2025-02-10 went Pending → Completed. Its sole line retained PID 2 and ordered 2, with received 0 → 2, remaining 2 → 0, rate 200 → 300 **paise**, and receipt ordinal 1 dated 2025-02-12 for 2 at 300 paise. Line text followed the registered metadata. In paise, PID 1 stayed `(100,100,400,500,100)` at stock 2; PID 2 changed `(200,200,300,500,200)` → `(250,300,200,500,300)` and stock 2 → 4, with quote keyed to `Synthetic Supplier`. Trusted duplicate purchase metadata is not a bypass demonstrated through public catalog Save. This fixture exposes neither legacy stamps nor `pushedM`, and does not establish restart durability.

Development evidence only. OPEN-002/003/008 are unchanged; no protected-source comparison, frozen-runtime pass or phase exit.

## DISC-WORKFLOW-SEED: Offline fixture validation

**Development — offline assertions passed.** Fixture commit `8252d93`; artifact [phase1-workflow-seed.json](phase1-workflow-seed.json); SHA-256 `03c9c8ef6021ec352dbee0e972ba325856dcf44ae339b61a479f60c59252959a`, matching the [fixture manifest](PHASE1_DISCOVERY.md#l02l19-shared-workflow-fixture-manifest-not-run).

The prior Python check parsed the JSON with decimal arithmetic, checked the byte hash against the manifest, confirmed the blank sync URL and product ID links in stock, sales and POs, and asserted line arithmetic, subtotal plus loading, buyer balance arithmetic, date-sorted receipt quantities/rates, the two FIFO value calculations, GST taxable arithmetic and the duplicate-name receipt blend. These were offline checks of fixture data and calculations; the manifest clock, balances and readbacks are expected controls, not runtime observations. No replay was run. **OPEN-008 remains NOT RUN:** use a supported disposable guest and pass the full inert gate before serving the candidate, then run synthetic L01 first.

## DISC-L01-UPGRADE-INPUT: Offline L01-12/13 recipe check

**Development — offline input check passed.** Recipe commit `ceca28b`: [L01-12/13 differential upgrade recipes](PHASE1_DISCOVERY.md#l01-12--l01-13-differential-upgrade-recipes-not-run). The prior Python check constructed the synthetic schema variants and supplier-order controls from `baseDB` and verified JSON serialization round-trip. Migration was not executed: safety-copy contents, generated IDs and links, and post-save reload were not observed.

**OPEN-008 remains NOT RUN.** Keep the HTML unserved until the full inert gate passes in a supported disposable guest, then run synthetic L01 first.

## DISC-L01-15-PADDING: Offline cutoff measurement

**Development — in-memory Node assertions passed.** The [reproduction command](PHASE1_DISCOVERY.md#l01-15-mirror-cutoff-padding-recipe-not-run-in-browser) verified the unchanged [seed](phase1-storage-arbitration.json) SHA-256 `88abb98959688a8ea702a0146cdeec4c3179b526fbcebe9b665ae98938bdf559`. Independent copies used numeric revision 9 before padding measurement and 10 in the post-increment copy. Native `JSON.stringify(...).length` measured 644 UTF-16 units at revision 10 with the empty pad field.

| ASCII `A` count in `syntheticPad` | Measured rev 9 length | Measured rev 10 length | Expected legacy write attempts, not observed |
| ---: | ---: | ---: | --- |
| 4,499,355 | 4,499,998 | 4,499,999 | Mirror and IndexedDB |
| 4,499,356 | 4,499,999 | 4,500,000 | IndexedDB only |

No expanded payload was written, and no storage operation, mock, browser or replay ran. **OPEN-008 remains NOT RUN**; a supported guest must pass the full inert gate before serving the candidate and running synthetic L01 first.

## R-5/R-6 development: Synthetic Manager account switch and restart

**Tested `be3f1c9` (implementation `a284c35`).** One disposable device root, two trusted synthetic selectors, and the same `DraftId(21)` in both. The [switch replay](../phase2-local/tests/account_switch_restart.rs) selected A → B → A → B in one writer process, then launched independent `reopen-a` and `reopen-b` processes without reseeding. Each fresh selection initially returned no draft 21 before its first save; in particular B could not see A's saved 21. A's edit left B unchanged. Both restart reads matched their own payload, returned no draft 99, and showed no other-account marker.

| Selector / checkpoint | Fixed payload, matched by Manager and SQLite readback |
| --- | --- |
| `synthetic-manager-a`, initial | Selected `SYNTHETIC-A-buyer` / `SYNTHETIC-A First's Shop`, 2025-02-11. Ordered lines PID 7 ×2, PID 9 ×4. Two crates, components PID 7 ×3 Piece then PID 9 ×1 Case. |
| `synthetic-manager-a`, edited and reopened | Same buyer ID, `SYNTHETIC-A Revised's Shop`, 2025-02-12. Lines PID 9 ×3, PID 7 ×1. One crate, components PID 9 ×2 Case then PID 7 ×4 Piece. SQLite crate definition `1;9,2,1;7,4,0`. |
| `synthetic-manager-b`, saved and reopened | Selected `SYNTHETIC-B-buyer` / `SYNTHETIC-B Second's Shop`, 2025-03-01. Lines PID 7 ×5, PID 9 ×2. Three crates, components PID 9 ×6 Piece then PID 7 ×2 Case. SQLite crate definition `3;9,6,0;7,2,1`. |

All crates were unpriced. [Read-only SQLite inspection](../phase2-local/tests/account_switch_restart/sqlite_evidence.rs) found exactly two stores. It matched the account binding and exact table/view column allowlist: `manager_account_scope(account_hex)` and only the provisional draft ID, customer, date, ordered lines and crate definition tables. The inspected dumps lacked the other account's marker/binding and the checked cost, margin, profit, invoice, payment and stock markers. Reopen workers added no store and left both logical snapshots unchanged.

**Independent posting controls.** In the writer, both reopened Manager drafts received `AccessDenied` on reconnect review in a separate in-memory Owner fixture; draft 21 never appeared as a posted sale. The full Owner readbacks stayed equal after saves, switches and denied reviews. That nonzero baseline (paise) was one invoice #1 on draft 5, sales 3,200, bill Cash 1,100, due 2,100 and gross profit 1,800; PID 7 had 10 left worth 7,000, PID 9 had 11 with unknown cost. B's independent Mar 1 Online receipt of 400 remained, with ledger closing −400; Feb 12 Cash Book stayed empty. The separate legacy CLI probe rejected `post` as unknown and found zero pending Owner confirmations; its two-launch save/review and the SQLite restart controls are not account-switch or shared-authority tests.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test account_switch_restart --test draft_demo --test sqlite_restart -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [R56-SWITCH-be3f1c9-focused](../phase2-local/target/R56-SWITCH-be3f1c9-focused.log): **10 passed, 0 failed, 2 ignored** — account switch 1, CLI 2, SQLite restart 7. The three dispatched switch-worker successes are not additional top-level passes.
- [R56-SWITCH-be3f1c9-offline](../phase2-local/target/R56-SWITCH-be3f1c9-offline.log): **537 passed, 0 failed, 3 ignored** across 48 summaries. Ignored worker entry points: `account_switch_restart_worker` and `sqlite_restart_worker` (both runs), plus `confirmation::tests::restart::client_worker` (offline). Formatting, strict Clippy and build passed; LSP timed out.

**CLI boundary.** [Scoped launch example](../phase2-local/README.md), not a command run for this handoff, using the existing target directory as a trusted root:

```sh
cd /Users/apple/ALM && cargo run --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --bin alm-draft-demo -- --device-root /Users/apple/ALM/phase2-local/target --account synthetic-manager-a
```

Select B by changing only `--account`. The scoped API derives the SQLite pathname and checks its binding; manual DB paths were not used to select accounts. `--db` remains the legacy single-account demo, not a scoped selector. This establishes local draft separation under trusted inputs, not authentication, authorization, revocation, shared posting or OS isolation. OPEN-004/006/008 remain unchanged; no phase exit claimed.

### R56-CLI: Scoped Manager CLI launches

**Development, PASS.** At `fda0b41` (CLI code unchanged from `be3f1c9`), run `R56-CLI.eMnBZF` used one fresh device root and five independent CLI launches. [Full stdout transcript](../phase2-local/target/R56-CLI.eMnBZF/transcript.log). Reproduce with zsh; each `demo` call below starts and exits a new process:

```sh
cd /Users/apple/ALM && root=$(mktemp -d /Users/apple/ALM/phase2-local/target/R56-CLI.XXXXXX)
cd /Users/apple/ALM && demo() { cargo run --quiet --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --bin alm-draft-demo -- --device-root "$root" --account "$1"; }
cd /Users/apple/ALM && demo demo-a <<< $'new\nSynthetic Customer\n1\n3\nsave\nquit'
cd /Users/apple/ALM && demo demo-b <<< $'open\n1\nquit'
cd /Users/apple/ALM && demo demo-b <<< $'new\nSynthetic Customer\n1\n5\nsave\nquit'
cd /Users/apple/ALM && demo demo-a <<< $'open\n1\nreview\nquit'
cd /Users/apple/ALM && demo demo-b <<< $'open\n1\nreview\nquit'
```

All launches printed `Storage: account-scoped local drafts.` Both saves printed `Saved draft 1: PROVISIONAL — NOT POSTED.` Between the saves, B printed `Draft 1 was not found.` Both final reviews printed `PROVISIONAL — NOT POSTED`, `Draft ID: 1`, and `State: SAVED`. A showed `Item: Synthetic Lime | Quantity: 3` and `Inclusive total: ₹354.00`; B showed `Item: Synthetic Lime | Quantity: 5` and `Inclusive total: ₹590.00`. Neither review contained the other's quantity or total. An earlier setup attempt on a separate scratch root used an unsupported customer label and ended without saving; the measured run used the CLI's supported `Synthetic Customer` and distinguished the drafts by quantity.

This checks CLI routing and displayed provisional contents under trusted local selectors. The accepted SQLite evidence above was reused, not rerun. Authentication, hosted authorization, revocation, installed-device isolation, and formal phase exits remain open.

### R56-CLI-EDIT: Explicit save after a scoped quantity edit

**Development, PASS.** The runs tested the quantity-edit changes in the worktree based on `c20d7b4`; the base commit alone does not contain the edit. The reviewed implementation and tests were subsequently committed unchanged as `b21bc6a`. This extends the R-6 reopen/edit control using the R-5 account-scoped selector. `edit` takes a one-based ordinary line number and a positive whole quantity. A changed quantity marks the draft unsaved without writing it; `save` uses the existing provisional store and draft ID. Crate rows are outside the command's scope.

The [fresh-process regression](../phase2-local/tests/draft_demo/scoped_edit.rs) seeded draft ID `1` for each selector on one device root. A started with quantities `(2, 3)` and B with `(4, 5)`. A's edit to `(2, 7)` printed `Edited draft 1: UNSAVED.` and reviewed as `State: UNSAVED` and `PROVISIONAL — NOT POSTED`. Ending input without Save reported that the draft was not saved; a new launch reopened `(2, 3)`. Repeating the edit and issuing `save` made `(2, 7)` survive a new launch with the same ID and `State: SAVED`. B still reopened `(4, 5)`. Whole-draft readbacks matched the expected customer ID/name, bill date, and ordered lines; only the selected quantity changed. The focused run also verified that `post` remains unsupported.

A separate direct CLI smoke used one fresh root and the same draft ID for both selectors: after A edited and saved, fresh launches showed A at quantity 7 (₹826.00 preview total) and B unchanged at quantity 5 (₹590.00). A's review before Save showed `UNSAVED`; both final reviews showed `PROVISIONAL — NOT POSTED`.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --bin alm-draft-demo --test draft_demo --test account_switch_restart -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [R56-CLI-EDIT-focused](../phase2-local/target/R56-CLI-EDIT-focused.log): **6 passed, 0 failed, 1 ignored** at top level. The ignored entry is the dispatched account-switch worker.
- [R56-CLI-EDIT-offline](../phase2-local/target/R56-CLI-EDIT-offline.log): **539 passed, 0 failed, 3 ignored** at top level. The ignored entries are the existing confirmation restart, SQLite restart, and account-switch workers. Formatting, all-target Clippy with warnings denied, and the locked-offline build passed. Editor diagnostics timed out.

This is local provisional storage evidence under trusted synthetic selectors, not authentication, hosted authorization, or installed-device isolation. The frozen HTML stayed unserved, and formal gates are unchanged.

### B1-QTY-RECONNECT: Persisted quantity change invalidates Owner review

**Development, PASS (R-6/R-7).** The earlier reconnect replay covered a price change, and R56-CLI-EDIT covered explicit save and restart without an Owner review. This [test-only handoff](../phase2-local/tests/owner_simulation/quantity_reconnect.rs), run in the worktree based on `76dd3ae`, connects the missing steps without changing the CLI or posting implementation.

The scoped Manager SQLite store supplied draft ID `1` to the separate in-memory Owner simulation. The retained Owner review was for 3 units at 11,800 paise each (35,400 total). The Manager-side edit explicitly saved 4 units under the same ID, and a fresh SQLite handle reopened the revised draft, preserving customer, bill date, and crate state. Manager reconnect returned `AccessDenied`; Owner reconnect registered the reopened edit without posting. Confirming the retained review returned `StaleReview`. Stock remained at 7 units valued at 47,000 paise; there was no invoice, payment, or ledger entry, and the sales, received and customer-due totals were unchanged at zero. Sales History and Cash Book readbacks were unchanged too.

At the same unit price, the fresh Owner review showed 4 units and 47,200 paise total. Manager confirmation returned `AccessDenied` with no side effects. Explicit Owner confirmation, using the request ID from the rejected attempt, posted invoice #1 for 4 units with 20,000 paise Cash paid on the bill and 27,200 due. FIFO stock fell to 3 units worth 21,000 paise. Invoice, Sales History, Cash Book, and customer ledger readbacks matched; posting did not change the revised SQLite draft.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test owner_simulation -- --nocapture
```

[B1-QTY-RECONNECT-focused](../phase2-local/target/B1-QTY-RECONNECT-focused.log): **2 passed, 0 failed, 0 ignored**, including the existing Owner response-loss control. This run tested the worktree based on `76dd3ae`, before the reconnect test and its registration were committed. Editor diagnostics timed out.

[B1-QTY-RECONNECT-b8cfe8f-offline](../phase2-local/target/B1-QTY-RECONNECT-b8cfe8f-offline.log): **Development, PASS.** The full locked-offline suite tested a clean snapshot extracted with `git archive b8cfe8f`, excluding unrelated worktree changes. It recorded **540 passed, 0 failed, 3 ignored** across 48 result summaries, summed at the top level; the reconnect test passed. The ignored entries were the confirmation restart, account-switch, and SQLite restart subprocess workers. Command used for the saved run:

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/target/B1-QTY-RECONNECT-b8cfe8f.dizpoS/phase2-local/Cargo.toml --locked --offline
```

No separate CLI replay was run. Both results are development evidence only: SQLite stores drafts, and the posting effects are synthetic in-memory effects, not hosted authorization or a formal phase exit. The frozen HTML stayed unserved.

### R56-CRATE-REVIEW: Read-only Manager CLI crate contents

**Development, PASS (R-5/R-6; L10-01 structural readback only).** Both runs tested the crate-review changes in the worktree based on `79f2fa9`, not the base commit alone. The reviewed implementation and regression were subsequently committed unchanged as `9947cfc`. The [fresh-process regression](../phase2-local/tests/account_switch_restart/crate_review.rs) saved the existing synthetic `B_SAVED` fixture through the scoped SQLite interface, then launched the actual Manager CLI with that selector and ran `open`, `21`, `review`, `quit`.

The review matched the stored draft: `PROVISIONAL — NOT POSTED`, `State: SAVED`, ordinary line quantities 5 then 2, crate quantity 3, and components in stored order: product ID 9, quantity per crate 6, `Piece`; then product ID 7, quantity per crate 2, `Case`. The complete review contained no price, tax, partial total, or cost output and ended with `Bill preview unavailable: UnsupportedCrateRow`. The read-only SQLite snapshot and the full draft reopened after CLI exit both matched their pre-review values. Pricing and the OPEN-010 / DEC-027 valuation deferral were not changed.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --bin alm-draft-demo --test account_switch_restart --test draft_demo -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [R56-CRATE-REVIEW-focused](../phase2-local/target/R56-CRATE-REVIEW-focused.log): **10 passed, 0 failed, 1 ignored** at top level; the ignored entry is the dispatched account-switch worker.
- [R56-CRATE-REVIEW-offline](../phase2-local/target/R56-CRATE-REVIEW-offline.log): **541 passed, 0 failed, 3 ignored** at top level; the ignored entries are the existing confirmation restart, account-switch, and SQLite restart workers. Formatting, all-target Clippy with warnings denied, and the locked-offline build passed. Editor diagnostics timed out.

This checks local review under a trusted synthetic selector only. The frozen HTML stayed unserved; no hosted authorization, installed-device isolation, or formal phase exit is established.

### R56-LINE-REVIEW: Edit numbers in the unavailable Manager preview

**Development, PASS (R-5/R-6, local CLI only).** Both the focused and locked-offline runs tested the line-review changes in the worktree based on `bb12e56`, not the base commit alone. The tested renderer and regression were subsequently committed unchanged as `55a13b4`. Before the renderer change, both scoped assertions failed because the ordinary rows displayed `Unrecognized item` instead of their edit numbers and stored product IDs ([red run](../phase2-local/target/R56-LINE-REVIEW-red.log)).

On the existing scoped synthetic `B_SAVED` draft, the fresh-process review displayed `Line 1: Product ID 7 | Quantity: 5` and `Line 2: Product ID 9 | Quantity: 2` in saved order. The full transcript had no invented ordinary product names or monetary values, and the read-only SQLite snapshot and reopened draft were unchanged after review alone. The edit regression took the displayed number for product 9, entered it in `edit`, and explicitly saved quantity 8. Reopening matched the full expected draft with only product 9's quantity changed; product 7 stayed at 5.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --bin alm-draft-demo --test account_switch_restart --test draft_demo -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [Focused](../phase2-local/target/R56-LINE-REVIEW-focused.log): **8 passed, 0 failed, 1 ignored** at top level. The account-switch test dispatched its ignored worker separately; all three child invocations passed.
- [Locked offline](../phase2-local/target/R56-LINE-REVIEW-offline.log): **542 passed, 0 failed, 3 ignored** at top level (the existing confirmation restart, account-switch, and SQLite restart workers). Formatting and locked-offline all-target Clippy with warnings denied passed; editor diagnostics timed out.

The closed crate check remains closed. Pricing, valuation, OPEN-010, and formal phase exits are unchanged. No frozen browser, hosted service, or installed-device acceptance check ran.

### R56-PRICED-LINES: Edit numbers in the priced Manager preview

**Development, PASS (R-5/R-6, local CLI only).** Both the focused and locked-offline runs tested the modified worktree based on `8924cbb`, not the base commit alone. The tested renderer and regression were subsequently committed unchanged as `194324c`. The existing [scoped CLI regression](../phase2-local/tests/draft_demo/scoped_edit.rs) first failed on the missing priced line number ([red run](../phase2-local/target/R56-PRICED-LINES-red.log)).

The two ordinary lines for Synthetic Lime displayed edit numbers 1 and 2 with initial quantities 2 and 3. The test fed the displayed second-line number back to `edit`: only line 2 changed to 7, and review showed `UNSAVED` and `PROVISIONAL — NOT POSTED`. Reopening after EOF without Save restored quantities 2 and 3; reopening after an explicit Save showed 2 and 7, still provisional. The independent scoped account stayed at quantities 4 and 5. Fixed amount assertions confirmed a unit price of ₹118.00 and an initial line total of ₹236.00 then ₹354.00, with taxable ₹500.00, CGST and SGST ₹45.00 each, and inclusive total ₹590.00. After the quantity edit, the line totals were ₹236.00 and ₹826.00, with taxable ₹900.00, CGST and SGST ₹81.00 each, and inclusive total ₹1062.00. Only the line label changed in production code.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --bin alm-draft-demo --test draft_demo -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [Focused](../phase2-local/target/R56-PRICED-LINES-focused.log): **5 passed, 0 failed, 0 ignored**.
- [Locked offline](../phase2-local/target/R56-PRICED-LINES-offline.log): **542 passed, 0 failed, 3 ignored** at top level (the existing confirmation restart, account-switch, and SQLite restart workers). Formatting, all-target Clippy with warnings denied, and the locked-offline CLI build passed; editor diagnostics timed out.

The unavailable-preview and crate checks remain closed. No pricing, tax, valuation, OPEN-010, or formal phase exit changed.

### L19-LATE-RESTORE: Recover the current copy after a partial folder backup

**Development, PASS (L19-02/L19-08, synthetic, local Mac).** Both the focused and locked-offline runs tested the modified worktree based on `47078ec`, not the base commit alone. The tested regression was subsequently committed unchanged as `5d04242`. The earlier [D-FOLDER-d1ea4e5 run](#folder-backup-scheduling-and-reconnect) covers Connect reporting “Backup folder set” despite a late dated-publication failure, followed by successful retry. The [new regression](../phase2-local/tests/folder_backup_replay/connection.rs) adds the missing manual Save-to-restore check before retry; no production code changed.

Manual Save reported “Could not write.” The trace showed current close before dated staging and injected publication failure. `ALM_data.json` on disk contained the new synthetic archive payload; `ALM_backup_2024-05-01.json` retained its distinct old bytes, and no dated stage remained. The modeled last backup timestamp stayed at 7 and the daily marker remained unset. Using the payload extracted from the actual current file, typed restore to a fresh path succeeded and reopened with the expected records (`reorder_default: 23`). Restore to the occupied dated path instead received an actual local `AlreadyExists` error; both backup files stayed byte-for-byte unchanged by the recovery attempts.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test folder_backup_replay --test clear_restore_replay -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [Focused](../phase2-local/target/L19-LATE-RESTORE-focused.log): **16 passed, 0 failed, 0 ignored** (14 folder backup and 2 clear/restore).
- [Locked offline](../phase2-local/target/L19-LATE-RESTORE-offline.log): **543 passed, 0 failed, 3 ignored** at top level (the existing confirmation restart, account-switch, and SQLite restart subprocess workers). Formatting passed; Rust editor diagnostics timed out.

The dated-publication error was injected, not an observed filesystem write failure. `AlreadyExists` was observed during restore to an intentionally occupied local path. The folder replay envelope carries the typed archive only for this test; direct legacy-format import, crash durability, browser behavior, and installed-device parity were not verified. The priced-line check remains closed, and OPEN-010 and formal phase exits are unchanged.

### L06-STANDALONE-RECOVERY: Regenerate the same standalone GST bill after restore

**Development, PASS (L06-02, synthetic local Mac).** Both completed runs tested the modified worktree based on `ea39a90`, not the base commit alone. The tested implementation and regression were subsequently committed unchanged as `61bb825`. The earlier standalone rounding replay re-emitted from the live fixture; the structured GST replay used an ordinary sale. The [extended rounding replay](../phase2-local/tests/gst_preview_replay/rounding.rs) now archives the typed record from the existing standalone Save & View action, writes the backup to disk, drops both the source store and live fixture, restores to a fresh path, drops the restore handle, then reopens and emits by the original bill ID. Neither cached markup nor an ordinary sale supplies the regenerated output.

Both isolated cases recovered bill ID 91, invoice 47 dated 2025-01-02, not cancelled, for the original buyer. Full invoice equality checked the saved record and totals; regenerated inert markup matched the original byte for byte. In paise, ordered taxable, tax, CGST, SGST, IGST, total, the fixed and observed arrays both matched `[8898, 1602, 801, 801, 0, 10500]` for one line and `[17797, 3203, 1602, 1602, 0, 21000]` for two lines. The existing standalone projector supplies the rounding. Manager and unknown-ID requests emitted nothing and returned `AccessDenied` and `NotFound`, respectively.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test gst_preview_replay --test milestone_d_structured -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [Focused](../phase2-local/target/L06-STANDALONE-RECOVERY-focused.log): **7 passed, 0 failed, 0 ignored**.
- [Locked offline](../phase2-local/target/L06-STANDALONE-RECOVERY-complete.log): **543 passed, 0 failed, 3 ignored** (existing confirmation restart, account-switch, and SQLite restart workers). An earlier invocation hit the shell timeout and was not counted. Formatting passed; editor diagnostics timed out.

This covers typed standalone bill recovery and inert markup only. No browser, actual printing, PDF creation, installed-device parity, or formal phase exit was verified. The folder-backup check remains closed.

### L06-DUPLICATE-ID: Reject duplicate standalone GST IDs on restore

**Development, PASS (L06-02 archive guard, synthetic local Mac).** Both the focused and locked-offline runs tested the modified worktree based on `f77fd4e`, not the base commit alone. The tested [regression](../phase2-local/tests/gst_preview_replay/archive_restore.rs) and its registration were subsequently committed unchanged as `cc9862f`. A valid backup with internal IDs 91 and 92 and displayed invoice numbers 47 and 48 restored successfully to seed the occupied store. Changing only internal ID 92 to 91 made the archive invalid; the displayed invoice numbers remained distinct. This test establishes no rule about displayed invoice numbers.

Restore returned `InvalidArchive` at both destinations. No file was created at the fresh path, and the occupied store was byte-for-byte unchanged. Reopening the occupied store and emitting by the original internal IDs yielded both original standalone records and totals.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test gst_preview_replay duplicate_standalone -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [Focused](../phase2-local/target/L06-DUPLICATE-ID-focused.log): **1 passed, 0 failed, 0 ignored** (5 filtered out).
- [Locked offline](../phase2-local/target/L06-DUPLICATE-ID-offline.log): **544 passed, 0 failed, 3 ignored** (existing confirmation restart, account-switch, and SQLite restart workers). Formatting passed; editor diagnostics timed out.

No production code, invoicing, or rounding rule changed. The successful recovery check remains closed; this result does not establish browser or installed-device parity or a formal phase exit.

### L06-PROFILE-RESTORE: Preserve standalone GST bills after an Owner profile save

**Development, PASS (L06-02 / L18-04, synthetic local Mac).** Both the focused and locked-offline runs tested the modified worktree based on `e926fc5`, not the base commit alone. The tested regression was subsequently committed unchanged as `bbcb748`. The [new regression](../phase2-local/tests/gst_preview_replay/archive_restore.rs) captured the full invoices for internal IDs 91 and 92 before saving a changed Owner business profile. It dropped and reopened the same source file before backing it up, restored to a fresh path, then dropped the restore handle and reopened the destination.

The changed profile, including its version, timestamp, and device, matched on both disk reopens. Both original bills were emitted by internal ID from the restored store; their full records and tax totals matched the pre-save invoices.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline --test gst_preview_replay owner_profile_rewrite -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --locked --offline
```

- [Focused](../phase2-local/target/L06-PROFILE-RESTORE-focused.log): **1 passed, 0 failed, 0 ignored** (6 filtered out).
- [Locked offline](../phase2-local/target/L06-PROFILE-RESTORE-offline.log): **545 passed, 0 failed, 3 ignored**. Formatting passed; Rust editor diagnostics timed out.

No production code, numbering, or rounding rule changed. The duplicate-ID check remains closed. This is local development evidence only, not installed-device parity or a formal phase exit.

### B1-SAME-RECORD: CLI-saved named draft through simulated Owner posting and books

**Development, PASS (synthetic local Mac).** Both the focused and locked-offline runs tested the modified worktree based on `4e0966f`, not the base commit alone. The tested replay was subsequently committed unchanged as `72ebd44`. The [Milestone C replay](../phase2-local/tests/milestone_c_replay.rs) now takes its posting input from the [scoped Manager CLI and SQLite handoff](../phase2-local/tests/milestone_c_replay/start.rs). The historical Batch 1 handoff describes its earlier runs at their original scope. No production code changed.

| Checkpoint | Fixed expectations matched by the joined run |
| --- | --- |
| Manager draft and fresh reopen | Seeded a provisional draft for `milestone-c-buyer` (`Synthetic Buyer`), `DraftId(21)`, dated 2025-02-21, product 1 ×1. The real scoped CLI changed the quantity to 2, displayed `UNSAVED` and `PROVISIONAL — NOT POSTED`, and explicitly saved. A fresh CLI process reopened it as `SAVED` and still provisional. The typed SQLite readback matched the expected ID, buyer, date, ordered line and no crate; only that readback went to the Owner simulation. |
| Changed terms and explicit confirmation | Simulated unit price changed from 9,440 to 11,800 paise (review total 18,880 → 23,600). Old approval returned `StaleReview` and Manager review/confirmation were denied with no posting effects. Explicit Owner confirmation applied before the reply was discarded. Identical retry returned the same invoice #1 without another effect; reusing the request with paid changed to 10,001 returned `RequestConflict` without changing readbacks. |
| Feb 21 invoice #1 | Exact total/paid/due: 23,600/10,000/13,600 paise. Feb 21 Cash Book showed 10,000 Cash, FIFO remaining value was 19,000, and ordinary GST taxable/tax was 20,000/3,600 with CGST and SGST 1,800 each and zero IGST. Estimate AsOnBillDate and Latest both displayed ₹136.00 due. |
| Mar 1 independent receipt | Owner's separate Online receipt of 5,000 paise reduced the ledger balance to 8,600 and appeared on Mar 1 only. Manager receipt was denied. Invoice #1 and its original 10,000 paid and 13,600 bill due were unchanged; estimate AsOnBillDate remained ₹136.00, while Latest showed ₹86.00. |
| Edit invoice #1 | Same invoice, buyer and bill date; total/paid/bill-date due/current balance became 41,000/10,000/31,000/26,000 paise. Estimate AsOnBillDate/Latest displayed ₹310.00/₹260.00. GST taxable/tax was 35,000/6,000, with CGST and SGST 3,000 each and zero IGST. FIFO remaining value was 16,500. Sales History, CSV, ledger and both Cash Book dates were checked against the edited bill and the separate receipt. |
| Cancel invoice #1 | Historical edited total, paid and bill-date due stayed 41,000/10,000/31,000 paise; CSV and GST were marked cancelled. Feb 21 live bill Cash fell to zero; the saved manual close kept its ₹100 Cash. Mar 1 still held the 5,000-paise receipt, leaving the ledger at −5,000 paise and estimate Latest at ₹-50.00 versus historical due ₹310.00. FIFO returned to 32,000. The existing undo control restored the edited figures after a Manager undo denial; final SQLite readback still matched the CLI-saved provisional draft. |

The focused run also reused the independent live ledger and [recovered `Latest` rounding controls](../phase2-local/tests/milestone_d_structured/signed_recovery.rs). From reopened typed records, +150 and −150 paise displayed ₹2.00 and ₹-1.00; the sum-before-rounding control `849 − 799` paise displayed ₹1.00. These are separate rounding fixtures, not extra transactions on invoice #1. No rounding rule or fixed expectation changed.

```sh
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_c_replay --test l14_opening_balance_replay --test milestone_d_structured -- --nocapture
cd /Users/apple/ALM && env -u ALM_REPLAY_QUICKLOOK_PNG -u ALM_L07_03_PNG -u ALM_STRUCTURED_RETAIN TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml
```

- [Focused](../phase2-local/target/B1-SAME-RECORD-focused.log): **7 passed, 0 failed, 0 ignored** (joined C 1, L14 4, structured D 2 including its companion PO setup).
- [Locked offline](../phase2-local/target/B1-SAME-RECORD-offline.log): **545 passed, 0 failed, 3 ignored** (existing confirmation restart, account-switch and SQLite restart workers). Formatting and focused Clippy with warnings denied passed; editor diagnostics timed out.

The Manager CLI is provisional-only; posting and reply loss were exercised only in a separate in-memory Owner simulation. No hosted authorization, frozen-browser execution, actual print or PDF output, installed-device acceptance, or formal phase exit is established.

### B2-MANAGER-SQLITE: Scoped draft readback from the Batch 2 inventory replay

**Development, PASS (synthetic local Mac).** Both the focused and locked-offline runs tested the modified worktree based on `756019c`, not the base commit alone. The tested changes were subsequently committed unchanged as `d19f5b9`. The [Batch 2 count checkpoint](../phase2-local/tests/milestone_b_replay/count_adjustment.rs) saved only the provisional draft in a disposable account-scoped SQLite store and reopened it through a fresh handle. The original Batch 2 handoff describes the earlier debug-only check; the account-switch replay's disk evidence was from a different fixture.

The reopened draft matched draft ID `2`, date `2025-02-16`, and ordered lines product `1` ×1 and product `2` ×2, with no customer or crate. The [shared read-only SQLite inspector](../phase2-local/tests/common/manager_sqlite.rs) found exactly one scoped database with the expected account binding, the exact draft-only schema allowlist, and only the expected draft header, date, and line rows. Its logical dump contained none of the checked purchase cost, FIFO, margin, profit, or Owner fixture markers.

The populated Owner fixture remained separate and supplied the existing purchase-cost, FIFO, and monthly profit comparisons; no Owner inventory or financial records were copied to the Manager store. The original valuation assertions were not changed. This inspects the local draft store's logical contents, not hosted authorization, installed-device isolation, or release costing. OPEN-010 and formal phase exits are unchanged.

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test milestone_b_replay --test account_switch_restart -- --nocapture --test-threads=1
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml
```

- [Focused](../phase2-local/target/B2-MANAGER-SQLITE-focused.log): **6 passed, 0 failed, 1 ignored** at top level; the account-switch test dispatched the ignored worker in three child invocations, which passed separately.
- [Locked offline](../phase2-local/target/B2-MANAGER-SQLITE-offline.log): **545 passed, 0 failed, 3 ignored** (existing confirmation restart, account-switch, and SQLite restart workers). Formatting and focused Clippy with warnings denied passed; editor diagnostics timed out.

### LOCAL-CLEAN-eed9f6e: Combined local regression from a committed snapshot

**Development, PASS (local macOS, synthetic fixtures).** No equivalent clean run was recorded. The earlier `b8cfe8f` archive predates these source and test changes, and the Batch 2 full run used a modified worktree. This run extracted `eed9f6e0fe63c86cbeb97d3b507f1133166f0793` with `git archive` into a new scratch directory. No unrelated working-tree files or prebuilt target artifacts were copied. Cargo ran from the extracted root with the existing offline dependency cache, a fresh build directory and a run-local `TMPDIR`; optional Quick Look PNG and artifact-retention overrides were unset.

Run `local-clean-eed9f6e.yifcL3`, started `2026-11-22T20:18:24Z`, Cargo and rustc `1.98.0`. The single `cargo test --locked --offline` invocation used the [archived manifest](../phase2-local/target/local-clean-eed9f6e.yifcL3/snapshot/phase2-local/Cargo.toml). The [saved log](../phase2-local/target/local-clean-eed9f6e.yifcL3/locked-offline.log) recorded exit status **0** and **545 passed, 0 failed, 3 ignored** across 48 top-level summaries. The ignored entries were the confirmation restart, account-switch, and SQLite restart subprocess workers, not additional top-level passes. The joined Batch 1, Batch 2 inventory and Manager SQLite, and structured recovery tests passed at this checkpoint. The frozen HTML remained unserved. This is reproducibility evidence for the committed local suite, not release acceptance or a formal phase exit.

**Consolidated disposition.** The local handoffs stand at their recorded scope. Under [D1](PRD.md#local-delivery-alongside-discovery), the builder can continue [the static record crosswalk](PHASE1_DISCOVERY.md#per-record-source-crosswalk) without assigning source precedence, and can extend the existing monthly Reports fixture for [L16-06 chart inputs](PHASE1_CASES.md#canvas-chart-inputs-and-drawing-not-run): compare the synthetic Sales and Gross Profit series with the P&L inputs at month rollover and after cancellation. Such a check would be local and source-derived, not chart rendering or browser parity. Neither task requires reopening the handoffs or changing a business rule.

The [existing owner checklist](OPEN.md#consolidated-owner-checklist) governs the remaining gates: Phase 1 deployed dependency capture and protected metadata need OPEN-001/002; frozen runtime waits for verified OPEN-008 containment. Hosted roles, sync, and posting need OPEN-004/006; actual device and output parity needs OPEN-005 and the prerequisite discovery and shared-data evidence. Migration rehearsal needs authorized protected copies and reconciled source rules (OPEN-002/003); production cutover follows rehearsal and parity sign-off and needs separate OPEN-007 authorization. OPEN-009 remains a separate unresolved paste-date decision. [OPEN-010](OPEN.md#open-010-repeated-product-crate-valuation-l10-01) remains owner-blocked under DEC-027 pending containment, frozen L10-01 evidence, and a written costing and rounding decision. Neither costing rule is approved. No checklist or phase status changed.

### L16-06-CHART: Reports chart inputs across rollover and cancellation

**Synthetic local development: focused PASS; locked-offline suite FAILED, incomplete.** Both runs tested the modified worktree based on `e7caa31` with the Reports replay subsequently committed as `abaed07`, before the GST sandbox fix. Before execution, the [test-only replay](../phase2-local/src/confirmation/tests/l16_reports_chart_replay.rs) pinned expected values from the frozen [P&L calculation](../ALM_Business_Manager.html#L8756), [chart callback and month keys](../ALM_Business_Manager.html#L8947), and [gross-profit calculation](../ALM_Business_Manager.html#L3029). The callback retains the render-time month keys but rereads active sales when invoked. Its Rust model reads sale records independently of the monthly P&L API; the existing Reports fixture supplies both.

| Checkpoint | Fixed expectation and observed result, raw paise (Sales, Gross Profit) |
| --- | --- |
| Apr 30, 2025, before cancellation | November–April chart inputs and P&L inputs agreed. Nonzero pairs: November (15,025, 10,025), February (1,049, 449), March (6,145, 2,445), April (15,025, 10,025). |
| Apr 30 callback released after the modeled May 1 rollover and cancellation of bill 80 | The callback still used November–April. Only April differed from the already-emitted P&L: the chart input became (0, 0), a delta of (−15,025, −10,025). The table was not recomputed at this checkpoint. |
| Fresh May 1 render after cancellation | Both inputs used December–May and agreed. November dropped out, April stayed (0, 0), and May entered at (0, 0). February and March were unchanged. |

```sh
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --lib l16_ -- --nocapture
cd /Users/apple/ALM && TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml
```

- [Focused](../phase2-local/target/L16-06-CHART-focused.log): **10 passed, 0 failed, 0 ignored** (317 filtered out), including L16-06. Formatting passed; Rust editor diagnostics timed out.
- [Locked offline](../phase2-local/target/L16-06-CHART-offline.log): **358 passed, 1 failed, 2 ignored** across the summaries emitted before Cargo stopped. `archive_restore::owner_profile_rewrite_preserves_standalone_gst_bills_through_backup_and_restore` failed during scratch setup at `tests/gst_preview_replay/artifacts.rs:21` with `AlreadyExists`, before its restore assertions. The ignored entries were the confirmation restart and account-switch workers; targets after the failure were not run. No retry or scratch-helper change was made.

Frozen HTML remained unserved. Browser rendering and actual canvas/timer behavior are **NOT RUN**. No production Reports logic, OPEN-010, or formal phase exit changed.

### GST-SANDBOX-RETRY: Exclusive allocation under normal parallelism

**Development, PASS (local macOS, synthetic fixtures).** The earlier L16-06 locked-offline attempt remains a failure with **358 passed, 1 failed, 2 ignored**; later targets did not run. Its log establishes that directory creation returned `AlreadyExists` before the GST restore assertions, not which process or test created the occupied path.

Both new runs tested the modified worktree based on `e7caa31`. The successful full suite included both the L16-06 replay and the [GST test sandbox fix](../phase2-local/tests/gst_preview_replay/artifacts.rs), subsequently committed as `abaed07` and `4af3888`, respectively. Allocation now uses the process ID and an atomic sequence, claims each candidate with exclusive `create_dir`, and retries only `AlreadyExists` with a different candidate. The regression verified that the occupied candidate's sentinel survived, cleanup removed only the newly claimed directory, and two live sandboxes had distinct paths. The exact `ALM_GST_PREVIEW_ARTIFACTS=1` opt-in and retention branch remain intact. No existing GST or Reports assertions were weakened.

```sh
cd /Users/apple/ALM && env -u RUST_TEST_THREADS -u ALM_GST_PREVIEW_ARTIFACTS TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml --test gst_preview_replay
cd /Users/apple/ALM && env -u RUST_TEST_THREADS -u ALM_GST_PREVIEW_ARTIFACTS TMPDIR=/Users/apple/ALM/phase2-local/target cargo test --locked --offline --manifest-path /Users/apple/ALM/phase2-local/Cargo.toml
```

- [GST-SANDBOX-RETRY-focused](../phase2-local/target/GST-SANDBOX-RETRY-focused.log): **10 passed, 0 failed, 0 ignored**.
- [GST-SANDBOX-RETRY-offline](../phase2-local/target/GST-SANDBOX-RETRY-offline.log): **549 passed, 0 failed, 3 ignored** across 48 top-level summaries. The ignored entries were the existing confirmation restart, account-switch, and SQLite restart subprocess workers. Formatting passed; editor diagnostics timed out.

Frozen HTML stayed unserved; browser rendering remains **NOT RUN**. OPEN-010 and formal phase exits are unchanged.

## Final consolidated regression at 6240541

| Result ID | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| FINAL-6240541-offline | development | `cargo test --locked --offline` on `phase2-local`, synthetic fixtures, HEAD `6240541` | All tests pass | **549 passed, 0 failed, 3 ignored** (sum of per-target summaries; the ignored entries are the existing subprocess workers). `cargo fmt --check` exit 0; `cargo clippy --all-targets --locked --offline -- -D warnings` finished with no warnings | Pass; development evidence only, not owner acceptance | [log](../phase2-local/target/FINAL-6240541-offline.log), run id `FINAL-6240541-offline`, commit `6240541` |

## Baseline digest recheck

| Result ID | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| DISC-DEPLOY-RECHECK | development | Local `shasum -a 256` of the untracked `ALM_Business_Manager.html`; no browser, no serving | SHA-256 `cd2887712e8a5a7e2fb9d45299d9034614cb4f9ec640a08ab1670acc42dd0043` | `cd2887712e8a5a7e2fb9d45299d9034614cb4f9ec640a08ab1670acc42dd0043`, **match**. `git ls-files --error-unmatch` fails and `git status --porcelain` shows `??`: the file is untracked | Match; not committed (see [OPEN-011](OPEN.md#open-011-unattributed-working-tree-files)) | Command output at HEAD `40fcbff` |

## D1 embedded SQLite driver and D2 workspace split

Development evidence only, not acceptance. Synthetic fixtures, local macOS, `--locked --offline` after the single authorized `cargo fetch` for `rusqlite =0.43.0` (`bundled`). Counts are sums of the per-target `test result` lines.

| Result ID | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| D1-BASELINE | development | `cargo test --locked --offline --workspace` on `phase2-local`, HEAD `ba376f4`, sqlite3 CLI store | Baseline record | **549 passed, 0 failed, 3 ignored** across 48 summaries (the ignored entries are the confirmation restart, account-switch and SQLite restart subprocess workers) | Baseline | [summary](../phase2-local/target/D1-BASELINE-ba376f4-summary.log), commit `ba376f4` |
| D1-89f87af-offline | development | Same command, commit `89f87af` (rusqlite store, bound parameters, `TransactionBehavior::Immediate`, `foreign_keys = ON`, `synchronous = FULL`, busy timeout 0 as with the CLI) | ≥ baseline, 0 failed | **551 passed, 0 failed, 3 ignored**. The +2 are the new `sqlite::tests::legacy_cli_database_opens_and_round_trips_with_the_embedded_driver` and `sqlite::tests::scoped_cli_database_opens_for_its_bound_account_only`, which build files with the CLI path's frozen DDL and hex-cast rows. `cargo fmt --check` exit 0; `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` exit 0. `grep -rn '"sqlite3"' src tests` returned nothing | Pass | [log](../phase2-local/target/D1-89f87af-offline.log), commit `89f87af` |
| D1-WAL-PROBE | development | Same suite with `journal_mode = WAL` added to the connection setup (not committed) | All restart and recovery tests pass | **FAILED**: `manager_account_tests::case_distinct_accounts_with_same_draft_id_use_independent_databases` found 6 entries under `manager-accounts/` instead of 2 because of the persistent `-wal`/`-shm` sidecars; the lib target stopped at 327 passed, 1 failed | WAL **not enabled**; rollback journal kept | Local probe output, not retained |
| D2-ae31789-offline | development | `cargo test --locked --offline --workspace` on the virtual workspace (`alm-core`, `alm-store`, `alm-sync`, `alm-cli`), commit `ae31789`, crate scratch `target/` directories removed first | ≥ baseline, 0 failed | **551 passed, 0 failed, 3 ignored** across 53 summaries; the same 554 test function names as D1, only module paths changed (moves to `alm-store/tests/confirmation_restart`, case-ID module renames). Each extraction commit (`ceae51c`, `2ca90b0`, `649a540`, `51cf750`) was also 551/0/3 with fmt and clippy clean. `cargo fmt --all --check` exit 0; clippy exit 0. `cargo tree -p alm-core` lists only serde/serde_json and their macro deps; `grep -rn 'std::process\|std::fs' crates/alm-core/src` returned nothing | Pass | [log](../phase2-local/target/D2-ae31789-offline.log), [clippy](../phase2-local/target/D2-ae31789-clippy.log), commit `ae31789` |

## Standalone GST bill parity (G1-G4)

| Result ID | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| GST-PARITY-4c75de4-offline | development | `cargo test --locked --offline --workspace`, synthetic fixtures, commits `7fbba84` (checked transactions, `&mut self` writes), `033e9cc` (G1-G3 core), `4c75de4` (G4 store and archive); crate scratch `target/` directories removed first | > 551 passed, 0 failed, 3 ignored | **565 passed, 0 failed, 3 ignored** across 54 summaries (+9 core tests under `confirmation::tests::standalone_gst::{parity,print}`, +5 in the new `alm-store` target `gst_bill_store`). `cargo fmt --all --check` exit 0; clippy `-D warnings` exit 0; `cargo tree -p alm-core` lists only serde/serde_json; `grep -rn 'std::process\|std::fs' crates/alm-core/src` empty | Pass; parity is **source-derived only**: the HTML runtime remains **NOT RUN** (OPEN-008). Known limitation: GST numbering is per device, so two devices can issue the same number, as the HTML can; shared numbering belongs to the later Supabase/sync work | [log](../phase2-local/target/GST-PARITY-4c75de4-offline.log), [clippy](../phase2-local/target/GST-PARITY-4c75de4-clippy.log) |

## Storage cleanup, Tauri one-screen trial and local Supabase schema

Development evidence only, not acceptance. The HTML runtime remains **NOT RUN** (OPEN-008). Toolchain: Rust 1.98.0, Tauri CLI 2.12.6 with `tauri =2.12.7` / `tauri-build =2.7.6`, OpenJDK 17.0.21.1, Android SDK platform 35, build-tools 35.0.0, NDK 28.2.13676358 (r28c), emulator image `android-35;google_apis;arm64-v8a` on a `pixel_tablet` AVD, Supabase CLI 3.3.0.

| Result ID | Kind | Environment / fixture | Expected | Observed | Disposition | Evidence |
| --- | --- | --- | --- | --- | --- | --- |
| CLEANUP-b82fdc5-offline | development | `cargo test --locked --offline --workspace` after the WAL (5 s busy timeout), error move, accessor and re-export commits (`7ad32e7`..`b82fdc5`) | ≥ 565 passed, 0 failed | **565 passed, 0 failed, 3 ignored**; fmt and clippy clean; `alm-core` depends only on serde/serde_json | Pass | Local run output |
| TAURI-MACOS-bd5dcb1 | development | `cargo run -p alm-app` on macOS 27.0.1, driven through the accessibility tree | Draft create, quantity edit, save, reopen after restart; Owner review; GST invoice view; print / save as PDF | All passed: draft #1 at quantity 3 reopened SAVED (₹354.00) after a restart; Owner review ₹354.00 and Manager denied; invoice matches the ported template (₹385.00, CGST/SGST 42.50); the native print sheet showed the invoice alone, 1 page, with the PDF menu. `window.print()` is a no-op in Tauri's WKWebView, so printing calls `WebviewWindow::print()` | Pass | Screenshots, not retained |
| TAURI-ANDROID-bd5dcb1 | development | `cargo tauri android build --debug --apk --target aarch64`, installed on the Android 15 tablet emulator | Bundled SQLite cross-compiles; app-data path; the same workflow; print/PDF and share | Built with no rusqlite changes; the database is created under `/data/user/0/in.alm.trial/manager-accounts/` in WAL mode; the draft saved at quantity 4 reopened SAVED (₹472.00) after a force-stop; Owner review and invoice render. The Kotlin `PrintManager` bridge saved `GST-Invoice-25-26-1.pdf` (1 page, 106,129 bytes) to Downloads, and `ACTION_SEND` opened the share sheet. Found and fixed: synchronous Tauri commands ran on the UI thread and caused an **ANR** under SQLite fsync, so commands are now `async`. Open: content runs under the status bar (no safe-area padding) | Pass with one layout finding | Screenshots and pulled PDF, not retained |
| TAURI-WINDOWS | development | `.github/workflows/alm-app-windows.yml` (windows-latest: tests, clippy, release build) | Build passes | **NOT RUN**: the workflow runs only once pushed. Even when green it proves the build, not a launched window | Pending | — |
| SUPABASE-LOCAL | development | `supabase start` with `supabase/config.toml` | Local stack starts | **Blocked**: Docker Desktop reports a missing containerd snapshot for a base layer shared with the in-use `pgvector/pgvector:pg18` image; re-pulling the Supabase images did not help | Needs a Docker Desktop restart or image cleanup (owner decision) | Local `supabase start` output |
| SUPABASE-SQL-PG18 | development | Migration `20261123000000_local_sales_core.sql` plus pgTAP on a throwaway `pgvector/pgvector:pg18` container (Postgres 18, pgTAP from apt, Supabase roles created by hand) | Migration applies; replays pass | Migration applied; `post_sale.test.sql` **17/17** and `gst_numbers.test.sql` **8/8** passed. Concurrency checks: 100 allocations from two concurrent sessions gave 100 distinct GST numbers (1-100); the same request ID posted from two sessions at once returned identical receipts with one sale and one stock movement | Pass on plain Postgres; not yet on the Supabase image | Local run output |

## Local billing screen ports and replay client (partial batch)

| Step | Tested changes / platform | Result and limits |
|---|---|---|
| 0. Supabase restart | macOS, Docker Engine 29.7.2, Supabase CLI 3.3.0 | Restarted Desktop. Both starts failed on containerd snapshot 3203, including the single retry after removing only Supabase images. `supabase test db` got connection refused: 17 sale and 8 GST assertions **NOT RUN**. `supabase stop` completed. The saved running-container list was empty; none needed restarting. |
| 1. Android safe area | `c35005d`, four inset paddings in app.css | Linked and packaged; visual verification **NOT RUN**. |
| 2. Replay client | `83bbad6`, postgres 0.19.14; macOS locked offline workspace: 570 passed, 0 failed, 3 ignored | Four opt-in tests returned early without `ALM_PG_URL`. Live Rust replay, SQLSTATE and GST allocation checks and DB resets **NOT RUN**; local stack unavailable. |
| 3. Billing screens | `8a3d9fa` view split, `7f17c1c` Sales history and explicit simulated posting, `2559906` Receive Payment; 574 passed, 0 failed, 3 ignored | Sales has macOS window capture (`phase2-local/target/batch1-sales-smoke.png`); Receive Payment macOS smoke not verified. Separate receipt after cancellation covered in Rust. Owner posting is a local simulation, not hosted authorization. OPEN-004: Manager access to Sales or receiving payments is not approved. Estimate/udhaar/Cash Book integration and batch 2 **NOT RUN**. |
| 4. Android trial | arm64 debug APK, Android 15 `alm-trial` | Built locked/offline, installed and launched. A persistent Android **System UI** not-responding dialog prevented verification and screenshots of the two new screens. Emulator shut down via `adb emu kill`. |
| 5. Regression evidence | macOS workspace, implementation through `2559906` | fmt and clippy `-D warnings` passed; 574 passed, 0 failed, 3 ignored (baseline 566/0/3; four of the eight additions were database opt-ins without a connection). Windows and frozen HTML runtime **NOT RUN** (OPEN-008). No batch acceptance claimed. |

## Billing corrections and New Bill: live development checks

| Scope | Commit / platform | Observed result |
|---|---|---|
| Replay client | `4c113a0`, disposable PostgreSQL 17.12 on Linux ARM64, loopback only | PostgreSQL is a dev-dependency; `alm-sync` has no normal dependency edges. Four Rust replays executed with `ALM_PG_URL`; pgTAP `post_sale` 17/17 and `gst_numbers` 8/8 passed. This is **not** the Supabase CLI stack, a REST implementation, or hosted authorization. Shared `pgvector` image/volumes were not removed; unrelated filingqa remained stopped. |
| Payment entry and review | `41eab02`, `91f67b4`, macOS | Both payment forms take exact decimal rupees, including `.5`. Zero is permitted for bill payment, not a standalone receipt. Core validates the review serial and customer identity. Actual JS handler tests passed 4/4 for IDs above 2^53 through `u64::MAX`; Rust rejects malformed IPC IDs. |
| Android system bars | `c4b962d`, windowed Android 15 tablet, host GPU, cold boot | Sales and Receive Payment headings moved from y=20–60 to 68–108; footer from y=1542–1574 to 1478–1510. Both now clear the status bar (ends at 48) and navigation bar (starts at 1536); keyboard input and dismissal checked. [Measurements](../phase2-local/target/alm-android-windowed-after-bounds.txt). |
| New Bill | `0b9df46`, macOS and Android | Selected Synthetic Market and Synthetic Soda by fixture IDs; one packet saved/reopened at ₹59.00. macOS exercised explicit local Owner confirmation and Manager denial; Android retained the provisional draft after app restart, without posting. [macOS](../phase2-local/target/alm-new-bill-reopened.png), [Android](../phase2-local/target/new-bill-android-reopened.png). Native pickers replace autocomplete. Crates, rate edits, notes, MRP/pack columns, delivery charges and balance shortcuts are not ported. Payment remains at Owner review. |
| Regression / remaining work | Through `0b9df46`, locked offline workspace on macOS **with a live database** | **586 passed, 0 failed, 3 ignored** (574/0/3 previously); all four PostgreSQL tests exercised the migrated DB in this run. fmt and clippy clean. [Workspace log](../phase2-local/target/new-bill-workspace-live.log). Counter, Customers, Cash Book/expenses, dashboard, full batch-1 reconciliation and batch 2 remain outstanding. OPEN-004 unchanged; Manager provisional-only. Frozen HTML runtime **NOT RUN** (OPEN-008); Windows **NOT RUN**. |

## Review fixes, batch 1 book screens, batch 1 integrated check and partial batch 2

Development evidence only, synthetic fixture (`alm-core` feature `demo-fixture`), Owner posting a local simulation, Manager provisional-only. Every commit passed `cargo fmt --check`, `cargo clippy --locked --offline --workspace --all-targets -D warnings` and `cargo test --locked --offline --workspace` (no live database: the four PostgreSQL replays return early). Baseline **586/0/3**; final **604 passed, 0 failed, 3 ignored**. JS transport tests 4/4 (`node --test tests/glue-transport.test.cjs`).

| Step | Commits / tests | Platforms | Result, unported sub-actions and limits |
|---|---|---|---|
| 1a. Review arithmetic | `edfe7dd`; 588/0/3 | macOS (Owner review in smoke) | Review lines/total come from core `owner_billing::priced_draft`; test ties rendered rupees to core and to `Review::amounts`. |
| 1b. Rupee parser | `55b2e4f`; 588/0/3 | — | `Money::parse_rupees` (+ `RupeesError`), boundary tests moved. Manual cash book `from_rupees` kept: it converts rounded whole-rupee i64 system figures, not typed text. |
| 1c. trial_billing split | `6657ffa`; 588/0/3 | macOS, Android (device date shown) | Rules in `confirmation::owner_billing` (+ `BillingDirectory`); seed in `confirmation::demo_fixture` behind `demo-fixture` (alm-app only). `DAY` removed: `start` command carries the device's local date; tests use 2025-04-30. Receive Payment now picks a directory customer. |
| 1d. README | `032571e` | — | Platform notes: safe-area/print/share live in `gen/android/.../MainActivity.kt`; reapply after `tauri android init`. |
| 2. Counter | `1f1d995`; 590/0/3 | macOS smoke (AX), Android | Core `counter_recents` (Cash/Online/Credit tag, no amounts). Unported: greeting by hour, Rate List action, Stock/PO tiles, clickable low-stock/open-PO flags, bill time, invoice reopen (links to Sales), dDisp dates. |
| 2. Customers | `8dec556`; 595/0/3 | macOS smoke, Android | Core `customer_book` (L14 closing balances, receivable/advances, Counter debtor rule, filter, `BalanceSide`), opening balance via `save_customer_opening`. Unported: add/edit/delete customer, WhatsApp remind, mobile search, prefilled New Bill, invoice link, negative opening entry, mobile/address columns. Departure: Only Due uses the rounded-rupee debtor rule. |
| 2. Cash Book | `28f9d8a`, `423a91f`; 597→598/0/3 | macOS smoke, Android | Month KPIs, rows, inline Add/Edit with L15 day close, differences, Use system figures, Check, confirmed Delete. Core `ManualCashBook::rows/find`, `ManualCashBookId::value`, `Money::to_rupee_text`. In memory only. Unported: goods/misc note text, live recompute on typing (Check button), modal. Smoke fixed "+₹20" → "₹20". |
| 2. Dashboard | `05a2024`; 598/0/3 | macOS smoke (Today/7 days/This month), Android | Hero, Profit (sales_history window), Collected, Receivables, payment mix, top debtors (core `top_debtors`), ageing bands. Unported: delta chips, average/collection-rate/margin %, Packets Sold, 14-day chart, donut, top products/customers, bar widths and drill-downs, breakdown modals, WhatsApp, onboarding card. |
| 3. Batch 1 integrated check | `f6b3454`; 599/0/3 | Rust (`bill_entry::batch1`) | Draft saved/reopened after restart (0 posted) → Owner review ₹241.00 → Manager denied → confirm ₹50 cash, lost-response retry returns identical receipt → Sales → 2025-05-02 ₹30.50 online receipt → balance 16,050 paise (₹161) → Cash Book closed for both dates → cancel: receipt survives (-3,050 paise, ₹31 adv), 04-30 close empties, saved entry shows +₹50 → Dashboard prior/current windows → Counter → Manager denied on all book screens. Not covered: estimate `Latest` balance, edited-bill flow, conflicting request reuse. |
| 4. Batch 2 (partial) | `a9d7484` Reorder, `2daed25` Stock, `af92847` Godown; 600→604/0/3 | macOS smoke each; Android | Reorder from `open_reorder_planner`/`copy_reorder_list`; Stock from new core `stock_list` + `open_stock_lots`; Godown from new core `manual_godown_list`. Manager tests assert no ₹/cost/FIFO value. Unported: clipboard write, New PO buttons, Purchased/Sold/Fridge columns, Adjust and Adjust Log, lot source/bought qty, Movement Register, godown Copy List/edit/remove/Updated. **NOT DONE:** products, suppliers, order, purchases, crates, ratelist. OPEN-009/OPEN-010 untouched. |
| 5. Android | Debug APK `-- --locked --offline`, aarch64; AVD `alm-trial` (Android 15 tablet), windowed, `-gpu host -no-snapshot` | Android | Installed and launched twice (before and after Godown); Counter, Cash Book, Customers, Stock, Reorder, Dashboard, Godown each opened by tap and captured with `adb exec-out screencap` (`phase2-local/target/android-batch/`). No ANR. Only empty fixture states were viewed; no Android posting. Emulator stopped with `adb emu kill`. |
| macOS evidence | `cargo run -p alm-app`, AX tree + AXPress, window-only captures in `phase2-local/target/batch1-smoke/` | macOS | Fresh draft → Owner review ₹120.50 → confirmed ₹20 cash on 2026-11-23 → Counter/Customers/Cash Book/Dashboard values checked. Customers/Cash Book smokes were blocked while the login session was locked and run after unlock. |
| NOT RUN | — | — | Windows; Supabase CLI stack; hosted REST; frozen HTML runtime (OPEN-008); live PostgreSQL replays in this pass. |

OPEN-004 questions recorded, not decided (core currently denies the Manager on each): Counter (HTML shows it to all, no amounts); Customers balances and ledger; Cash Book; Dashboard; Reorder (HTML shows costs to all); Stock quantities without values; manual Godown list; Receive Payment and Sales (unchanged).

## Batch 1 completion, GST Sales, batch 2 screens and check, Reports

Development evidence only on the synthetic fixture (`demo-fixture`; batch 2 screens also use the app-only `seed_purchasing` quotes). Owner posting is a local simulation; Manager stays provisional-only and is denied every new screen. Every commit passed `cargo fmt --check`, clippy `-D warnings` and `cargo test --locked --offline --workspace` (PostgreSQL replays returned early without `ALM_PG_URL`). Baseline **604/0/3**; final **626 passed, 0 failed, 3 ignored**. JS transport tests 4/4.

| Step | Commits / tests | Platforms | Result, unported sub-actions, departures |
|---|---|---|---|
| 1. Leftovers | `8a06713`; 607/0/3 | — | Core `parse_cash_book_amount` (blank = 0, as `+input.value \|\| 0`), `CashBookAmounts::ZERO`, `Money::is_zero`, `SalesRow::is_credit`; Sales balance uses `BalanceSide` (no negation in alm-app). |
| 2. Batch 1 check, second half | `2bade42`; 608/0/3 | Rust (`bill_entry::batch1_edit`) | Same request ID with different terms → `RequestConflict`, no effects; Manager denied `begin_edit`; Owner edit (milestone C shape) → 42,850 / due 37,849, stock 48/37, Sales ₹429/₹378, 04-30 close unchanged; ₹30.99 receipt: AsOnBillDate 42,850/5,001/37,849, Latest = ledger 34,750 summed then rounded once → 34,800 (₹348, signed_recovery aggregate-first); second edit refused. **Departure:** core edits append a line rather than change a line's quantity. |
| 3. GST Sales | `9e51d07`; 611/0/3 | macOS smoke, Android | List (newest created first, cancelled dimmed), all G3 fields, item lines, Fill from items, Cancel, Delete, View/print/PDF/share via the existing invoice view; save/cancel/delete persist through `GstBillDatabase`. Core `GstBillFields/GstLineFields`, `gst_bill_list`, `next_gst_bill_id`, `gst_line_input`, `parse_gst_percent`, `fill_gst_lines`, `gst_line_amount`. Tests: numbering, cancel keeps number, deletion marker survives restart, `without_gst_bills` unchanged, Manager denied. Unported: customer/item autocomplete, live GSTIN/e-way warnings and state inference, live totals. |
| 4. Products | `bf5235c`; 614/0/3 | macOS smoke, Android | Core `product_list` (margin % as toFixed(1)), `next_product_id`, `ProductEntry::apply_text`. Unported: Compare from row, pack/MRP/avg-cost, GST/cess/HSN overrides, delete. **Departure:** buy and sell submit together; typed sell wins over live "buy keeps margin". |
| 4. Suppliers | `d4ecf65`; 616/0/3 | macOS smoke, Android | Core `supplier_book`, `parse_quote`, `PurchaseSupplierId::index`; comparison matrix with highlight and best; demo `seed_purchasing`. Unported: mobile/note, edit/delete supplier, WhatsApp. |
| 4. Order Planner | `b1c5ae3`; 617/0/3 | macOS smoke, Android | Planner rows, Low/out, cart, checkout draft, sheet paste with warnings, save via `save_order_plan` (no stock). OPEN-009 unchanged. Unported: Copy Plan, Add All by brand, search, PO line edits, PO print/WhatsApp. |
| 4. Purchase Orders | `2d31058`; 619/0/3 | macOS smoke (run later), Android | Core `purchase_order_list`, `ReceiveFormRow::line_from_text`, `PurchaseOrderId::index`; dated receipts, close remaining. Unported: New PO outside planner, edit/cancel PO, PO outputs. Close-remaining disclosure not reachable via macOS AX (Rust-tested). |
| 4. Crates | `26ab8f5`; 621/0/3 | macOS smoke (run later), Android | Core `crate_template_list`, `crate_component_from_text`, `CrateTemplateId::value`. Unported: Piece MRP entry, loading a crate into New Bill (crate checkout exercised in step 5). OPEN-010 unchanged. |
| 4. Rate List | `adccfd0`; 623/0/3 | macOS smoke, Android | New core `confirmation::rate_list` ported from the L17 replay model (first-seen ticked, filters, group toggle, WhatsApp text/link). Unported: print/PDF, opening WhatsApp, pack/MRP columns. |
| 5. Batch 2 integrated check | `439b382`; 624/0/3 | Rust (`alm-app::batch2`) | Quote ₹37→₹35 makes Wholesale best; plan → PO-001, no stock; receipts 05-01 (Lime 4@69, Soda 3@35) and 05-03 (Soda 4@37.50); close remainder → Completed 16/11/0; 2 crates on 05-04 draw FIFO (Soda 3@37.50 = 11,250; Lime 2@69 = 13,800), movement register 4/0/2/2 and 7/0/4/3; count to 2 Soda → 7,500; reorder Lime, Soda; godown 9 cases separate from stock 2; Stock ₹213; Manager denied on all nine batch 2 screens with no ₹/rates/supplier names. |
| 6. Reports (batch 3 start) | `fbcf3d3`; 626/0/3 | macOS smoke, Android | P&L by month and dead stock with core `dead_stock_cutoff` (today − 30). **Departure:** Misc and Salary columns instead of a summed "Other Expenses". Unported: Sales CSV, charts, supplier-wise/outstanding/customer cards. **Settings NOT DONE** this round. |
| 7. Android | Debug APK `-- --locked --offline` aarch64; AVD `alm-trial`, windowed, `-gpu host -no-snapshot` | Android 15 tablet | Opened GST Sales (seed bill ₹385), Products, Suppliers, Order Planner, Purchase Orders (PO-001 created and received in-app: Completed 1/1 ₹36), Crates (Party Crate saved via native select), Godown (12 cases saved), Rate List (text), Reports (dead stock), Stock (₹5,056); captures in `phase2-local/target/android-batch2/`; no ANR; `adb emu kill`. |
| macOS evidence | AX tree + AXPress, window-only captures in `phase2-local/target/batch1-smoke/` | macOS | The session locked during Purchase Orders and Crates; both were smoked after unlock (PO received 4/10, stock 44; Party Crate ₹400 / ₹241). |
| NOT RUN | — | — | Windows; Supabase CLI stack; hosted REST; live PostgreSQL replays; frozen HTML runtime (OPEN-008); Settings, backup/restore and export UI. |

OPEN-004 questions recorded, not decided (core denies the Manager on each): GST Sales; Products (HTML shows buy rates and margins to all); Suppliers names without rates; Order Planner; Purchase Orders and receiving; Crates; Rate List (sell rates only); Reports.

## OPEN-013 fixes, generic glue, bill image, Settings, backup/restore, exports and batch 3 check

Development evidence only, synthetic fixture. Owner posting is a local simulation; Manager stays provisional-only. Every commit passed `cargo fmt --check`, clippy `-D warnings` and `cargo test --locked --offline --workspace` (PostgreSQL replays returned early without `ALM_PG_URL`). Baseline **626/0/3**; final **651 passed, 0 failed, 3 ignored**. JS glue tests **9/9** (`node --test tests/glue-*.test.cjs`). New dependencies (pre-approved, one `cargo fetch`, exact workspace pins): `tiny-skia =0.12.0`, `ab_glyph =0.2.32` (lock adds ab_glyph_rasterizer, owned_ttf_parser, ttf-parser, arrayref, arrayvec, strict-num, tiny-skia-path); bundled font Noto Sans Regular with `assets/fonts/OFL.txt`.

| Step | Commits / tests | Platforms | Result, unported sub-actions, departures |
|---|---|---|---|
| 1a. In-place bill edit | `e30d689`; 630/0/3 | Rust; Android (Edit Bill modal opened, save not completed) | Core `edit_posted_lines`: each line's qty and rate replaced in place; stock/lots follow (extra oldest lot first, fewer back to the line's newest lots), balance, ledger and Sales follow, paid / Cash Book unchanged, frozen unit cost (`Math.round(cost/qty,2)`) × new qty; repeat edits allowed. Batch 1 check extended (2 → 3 at ₹118: stock 47, 35,400, due 30,399). Append-only core edit kept. |
| 1b. Reports Other Expenses | `d14e643`; 631/0/3 | Rust | Core `MonthlyProfit::other_expenses` (misc + salary); one column, Goods "—" when zero. |
| 1c. Products margin preview | `d360914`; 633/0/3 | Rust, JS | Core `ProductEntry::preview_prices` (buy/margin → sell, sell → margin; negative margin allowed). Live via `product_preview`. Android: not exercised (input focus lost). |
| 1d. Display dates | `3eb971a`; 635/0/3 | Rust; Android (24-Nov-2026 shown) | Core `BillDate::display` (dDisp), `month_label` (monthName "Apr 25"), `first_of_month`; every screen's dates use them; inputs stay ISO. |
| 2. Generic glue | `2d95cf3`, `2f03c7d`; 640/0/3 | Rust, JS 9/9, Android | Modal template (customer ledger, Cash Book entry, stock lots, Edit Bill), `data-live` (Cash Book difference, New Bill quantities, Products margin), `data-search` (New Bill customer/item, Receive Payment with balances, GST item lines, Godown item), `data-copy` (Reorder, Rate List, Godown). Core `search_customers/search_products`, `product_suggestions`, `manual_godown_copy_text`. Android found and fixed: clipped item list, click-race on pick (now `pointerdown`), list not closing on blur. Android limit: New Bill item suggestions open under the on-screen keyboard until it is dismissed. |
| 3. Bill image (R-3) | `73f692d`; 644/0/3 | Rust; Android (share sheet "Sharing image" via FileProvider) | Core `bill_image` / `bill_image_layout` display list (billImageCanvas L4490–4760); golden list; PNG 1520×854, deterministic bytes, Manager denied. Desktop saves to app-data/outputs and reveals; Android `AlmAndroid.shareFile` ACTION_SEND. Rate List Print/Save PDF (core `rate_list_html`) and WhatsApp (`open_url` / `AlmAndroid.openUrl`, wa.me only). **Departures:** invoiceImagePNG (HTML→PNG) not ported, canvas layout used; pack, MRP-savings box, customer mobile/address blank; bold/italic synthesized from one font. |
| 4. Settings | `e044804`; 647/0/3 | Rust; Android (Dark/Light applied) | Device-local: theme, balance mode, privacy (alm-store Preferences, `SettingScope::DeviceLocal`). Shared: GSTIN, FSSAI, show flags, default reorder in app-data/shop.json archive. Core `archive_records`, `parse_reorder_default`, `BusinessProfile::shows`. Unported: name/tagline/owner/mobile/address/loading fields, Match-device theme, privacy blurring, cloud sync. |
| 4. Backup & Restore | `1ac7dd8`; 649/0/3 | Rust; Android (backup created, restored to `restored/…-restored-1.json`, invalid archive rejected, shop.json SHA-256 unchanged) | Core `ReadModel::backup_with`. Backups in app-data/backups (create-new, listed); restore validates and opens at a fresh path. **Departure:** restore does not replace the live in-memory billing state (no archive→fixture path). Unported: external file import, folder auto-save, mirror, Google Sheet. |
| 4. Exports | `f84505d`; 650/0/3 | Rust | Sales CSV and Excel workbook from the read model over live records; Owner-only; output folder + reveal/share. |
| 5. Batch 3 check | `4a4772e`; 651/0/3 | Rust (`alm-app::batch3`) | Bill image, estimate, GST invoice ALM/25-26/1, PO-001 print and rate list produced with fixed expectations; shared setting + device-local preferences changed; backed up; trial dropped; restored on a fresh device at a fresh path; all five outputs regenerated from the reopened archive alone (core `latest_estimate`, `rate_list_html_from_records`, archived PO capture): **PNG bytes and every HTML equal**; device B keeps its own preferences; Manager denied archive, backup, regeneration and exports; truncated archive rejected without data loss. |
| 6. Android | Debug APK `-- --locked --offline`, AVD `alm-trial`, windowed, `-gpu host -no-snapshot` | Android 15 tablet | Search pick, live totals, draft save, Owner confirm, Sales, Edit modal, bill-image share sheet, customer ledger modal, Cash Book live difference (+₹5) and save, Reorder "Copied ✓", Settings theme, backup, restore, invalid restore. Captures in `phase2-local/target/android-batch3/`. Not exercised on Android: Products live margin, Edit Bill save, GST item search, estimate/PO print views, Rate List print/WhatsApp. `adb emu kill`. |
| NOT RUN | — | — | Windows; Supabase CLI stack; hosted REST; live PostgreSQL replays; real WhatsApp handoff (only the share/intent sheet); frozen HTML runtime (OPEN-008); **macOS smokes for this round** (login session locked throughout). |

**Closed from OPEN-013:** inline modals; ISO dates; Cash Book difference on Check; Reorder Copy box; bill edit adds a line; Products typed sell wins over buy-keeps-margin; Reports split Misc/Salary; native pickers / "Fill from items" (New Bill, Receive Payment, GST items, Godown); Rate List print/PDF/WhatsApp.

**Still open:** Customers "Only Due" debtor rule; negative opening balances; Dashboard deltas/charts/top lists; Purchase Orders "Close remaining" not pressed in any smoke; GST customer autocomplete; bill image uses the canvas layout (no HTML-to-PNG) with blank pack/MRP/contact; restore doesn't replace live billing state; Settings profile fields beyond GSTIN/FSSAI; New Bill item suggestions under the Android keyboard.

**New OPEN-004 questions (core denies the Manager on each):** Settings (including device-local appearance); Backup & Restore; bill image share; estimate and PO print views.

## Module split, OPEN-013 closures, device data layer and batch 4 check

Development evidence only, synthetic fixture; `LocalAuthority` is a journaled development simulation of the sales authority, not a server. Manager stays provisional-only. Every commit passed `cargo fmt`, clippy `-D warnings` (`--all-targets`) and `cargo test --locked --offline --workspace` (PostgreSQL tests returned early without `ALM_PG_URL`). Baseline **651/0/3**; final **677 passed, 0 failed, 3 ignored**. JS glue **10/10**. No new external dependencies; `Cargo.lock` changed only by the internal edges alm-sync→alm-core and alm-app→alm-sync. Bundled `NotoSans-Bold.ttf` (same 2.015 release as Regular, OFL, `assets/fonts/OFL.txt`).

| Step | Commits / tests | Platforms | Result |
|---|---|---|---|
| 1. Split alm-app | `ca3e303`; 651/0/3 | Rust | lib.rs → trial/render/commands; outputs → export/platform/purchase/regen; gst_print → format/parts; bill_entry/commands; views → nav/widgets. Registration stays in `run()`. Only test files remain over 250 lines. |
| 2a. Only Due | `8a32b12`; 652 | Rust | `CustomerFilter::Due` = raw balance > 0; debtor count/top debtors keep the Counter rule. |
| 2b. Advances | `15b1e55`; 654 | Rust | Core `Money::parse_signed_rupees`, `OpeningBalance::parse_amount`; "-5" now saves a ₹5 advance (the old test asserted rejection; replaced, malformed signs still rejected). |
| 2c. Settings | `6fca920`; 656 | Rust | Name, tagline, owner, mobile, address, GSTIN, FSSAI, show flags, loading ₹/pkt, reorder (shared archive, core `BusinessProfile::with_input`); Match device theme (device-local); Supabase, Sheets, folder, activity log, Clear All shown inert. Bill image header uses the profile. |
| 2d. Bill image | `0d5a500`; 657 | Rust | PACK text, "You saved ₹N on MRP!" box (`mrpSavings`), customer mobile/address; Bold/SemiBold drawn with the bundled bold face. Expected PNG height 854→974 and CSV Pack "600 mlCrate" (HTML concatenation) follow from the seeded contact/MRP. |
| 2e. Dashboard | `2870530`, `a52b1c5`; 659 | Rust; Android | Core `dashboard_insights`: delta chips, avg, collection rate, margin (Owner), Packets Sold, top products/customers, 14-day line and payment donut geometry; inline SVG only. |
| 2f. GST customer | `a239b04`; 660 | Rust | "Pick customer" via `data-search` → core `fill_gst_customer`. |
| 2g. Keyboard | `4147961`, `a52b1c5`; 660 | JS 10/10; Android | Glue scrolls the box into view and opens the list upward when needed; the fix that worked on the tablet is the platform adapter: `MainActivity.kt` pads the content view by the IME inset so the WebView ends at the keyboard. |
| 3a. SalesAuthority | `d20122f`; 669 | Rust | Trait: submit/status/GST number/pull + post_sale, cancel/restore, edit, receipt, cash day. `LocalAuthority` (journal replay, atomic rollback, lost-response hook). Core role-filtered `projection()` and screen models. Opt-in `postgres_authority` test (post_sale replay/conflict/stale/already-posted, GST idempotency) — NOT RUN. |
| 3b/3c. Outbox, projection | `ace87b6`; 672 | Rust | `Outbox` (pending→unknown on reopen, conflicting reuse refused); `ProjectionStore` per account+role, checkpoint in the same transaction, older batches rejected, rebuild via clear; Manager file refuses owner values; file bytes contain no cost/margin/fifo/profit/buy. |
| 3d/3e. App wiring | `cbd6a55`; 676 | Rust | Sales, Customers, Stock render from the projection with "Posted data as of … UTC · checkpoint"; post/cancel/restore/edit/receipt/Cash Book go through outbox + authority; unknown intents shown with Check status / Retry; reconnect only looks up status; restore validates, replaces shop settings (staged rename) and rebuilds the projection; account switch closes drafts, GST, outbox and projection and clears screen state. |
| 4. Batch 4 check | `c68e652`; 677 | Rust (`alm-app::batch4`) | Manager draft → Owner post with lost response → retry (same request) → restart → sale from device file → receipt → Cash Book close → restart (journal replay) → backup → restore at fresh path → bill PNG byte-identical; Manager projection file has no cost fields. Regeneration is for the Latest balance mode (as batch 3). |
| 5. Smokes | — | Android 15 tablet AVD `alm-trial`, `-gpu host -no-snapshot` | Debug APK `-- --locked --offline`. Item suggestions above the keyboard (after the inset fix), draft, review, post, force-stop + relaunch: sale still shown (checkpoint 1), Dashboard SVG line + donut, Purchase Orders **Close remaining pressed** (PO-001 Completed). Captures `phase2-local/target/android-batch4/`. `adb emu kill`. |
| NOT RUN | — | — | **macOS smoke** (session locked: window capture refused, AX exposed only the menu bar); Windows; Supabase CLI stack; hosted REST; live PostgreSQL (`ALM_PG_URL` unset); real WhatsApp handoff; frozen HTML runtime (OPEN-008). |

**Closed from OPEN-013:** Only Due rule; negative opening balances; Settings fields; bill image pack/MRP/contact and imitated bold; Dashboard deltas/charts/top lists; GST customer autocomplete; Android suggestions under the keyboard; "Close remaining" never pressed (pressed on Android, not macOS); restore no longer read-only.

**Still open:** bill image uses the canvas layout (no HTML-to-PNG), italic still slanted from Regular; archive bill-image regeneration only for the Latest balance; Cash Book screen, ledger and stock-lots modals still read the simulation, not the projection; products, POs, crates, openings, godown and GST saves are not routed through `SalesAuthority` (unjournaled, lost on restart) and GST saves do not use `allocate_gst_number`; loading charge stored but not applied on New Bill; hosted sync, activity log and Clear All inert; Customers list shows no mobile/address.

**New OPEN-004 questions (core denies the Manager on each):** what a Manager projection may hold (now catalog only: no sales, balances or stock); who may check status or retry an unknown intent; whether an unknown intent of one account may be resolved after switching accounts; Manager visibility of freshness/outbox.

## Feature-gated simulation, complete device data layer, conformance suite and SQL authority

Development evidence only, synthetic fixture. `LocalAuthority` stays a journaled development simulation; the SQL functions run only on a disposable local Postgres, not a hosted project. Manager stays provisional-only. Every commit passed `cargo fmt`, clippy `-D warnings` (`--all-targets`) and `cargo test --locked --offline --workspace`. Baseline **677/0/3**; final **735 passed, 0 failed, 3 ignored** (26 of them are the opt-in Postgres conformance cases, which return early without `ALM_PG_URL`). No new dependencies; `Cargo.lock` changed only by the internal alm-sync self dev-edge (to enable `local-authority` in its tests). Toolchain cargo/rustc 1.98.0.

| Step | Commits / tests | Platforms | Result |
|---|---|---|---|
| 1. Feature gate | `6f055c1`; 677 | Rust | `LocalAuthority` and alm-sync's `demo-fixture` edge behind `local-authority`, enabled only by alm-app. `cargo tree -p alm-sync -e features -e normal` shows alm-core with `default` only; `-i alm-core` from alm-app shows `demo-fixture`. |
| 2a/2b/2d. Data layer | `0481818`; 681 | Rust | One commit: the screens' view and the write routing changed together. Intents (canonical text, journaled) for products add/edit/delete, suppliers and quotes, POs, receipts, close remainder, crates, openings, godown, stock counts, GST save/cancel/delete/import; `Created` outcome; journal lines time-stamped so receipt order replays exactly. Every screen, including Cash Book, the ledger and stock-lots modals, reads `Posted`, rebuilt from the stored projection (Owner: typed rows plus owner-only state sections, `demo-fixture` only; Manager: catalog). GST numbers come from `allocate_gst_number`; device GST tables are imported once per bill/marker under fixed request IDs and kept untouched (a conflicting bill stays and is reported). Restart tests for every area; stale count; GST migration without loss; `manager_projection_tables` reads every Manager table through SQLite and finds no cost/buy/FIFO/margin/profit/lot/value data. |
| 2c. Loading | `5ed5678`; 682 | Rust | Fresh Owner bill starts at the Settings loading ₹/pkt, editable per bill; New Bill, Owner review, posting total, sale intent (`load=`) and hosted terms carry it; drafts persist it in `provisional_draft_loading`. |
| 3. Conformance | `62fbff5`; 708 committed (734 measured with step 4's files present) | Rust | `tests/conformance`: 26 generic cases over `impl SalesAuthority`: success, identical retry and status return the original outcome, conflicting reuse, stale terms (sale prices, product edit, PO receive/close remaining, stock count on-hand, GST number), Manager denial, no effect and no request record on rejection (incl. an atomic multi-quote rejection). 26/26 on `LocalAuthority`. |
| 4. SQL | `95fc5db`; 734 | postgres:17 container on 127.0.0.1:55432 (PostgreSQL 17.12, pgTAP 1.3.4 from the PGDG apt repo), removed after | New migration `20261124000000_authority_commands.sql`: a transactional function per command, `command_requests` (post_sale keeps `sale_requests`), role from `auth.jwt()` app_metadata (Owner allowed; Manager or no role → ALM06), RLS on every table, no client table grants, only command/status/pull functions executable by `authenticated`; `pull_projection(checkpoint)` returns role-filtered changed rows, removals and the new checkpoint. Fresh container, bootstrap + both migrations in order: pgTAP **326 + 8 + 17 ok**; with `ALM_PG_URL`, alm-sync **64/0** (conformance 26/26 on the dev `PgAuthority`, which calls every function as `authenticated` with the JWT claim). |
| 5. Smokes | `5341b14`; 735 | Android 15 tablet AVD `alm-trial`, `-gpu host -no-snapshot` | Debug APK `-- --locked --offline`, driven through the uiautomator accessibility tree: product Smoke Orange, PO-001 with a partial receipt (4/15), Smoke Crate, Cash Book 24-Nov ₹25, GST invoice ALM/26-27/2 (number from the authority); force-stop + relaunch: all present, Stock shows Smoke Orange 4. The smoke found Products losing typed text in the live preview (fixed, test added). Captures `phase2-local/target/android-batch5/`. `adb emu kill`. |

**Changed test expectations:** six storage schema listings gain `provisional_draft_loading` (`common/manager_sqlite.rs` allowlist, `confirmation_restart/fifo.rs`, `confirmation_restart/crate_checkout/sqlite_records.rs`, `sqlite_restart.rs`, `sqlite_restart/reconnect.rs`, `sqlite_restart/customer.rs`) because drafts now persist the loading rate; `gst_numbers.test.sql` now expects `authenticated` to hold EXECUTE on `allocate_gst_bill_number` (the body checks the claim), because only functions are client-reachable. Setup-only changes: tests that flip the role call `set_owner`, tests that mutate the simulation directly call `refresh()`, the GST screen test cancels/deletes through the app instead of the device table, and the existing pgTAP files and opt-in Postgres tests set the owner claim.

**Closed from OPEN-013:** Cash Book, ledger and stock-lots modals read the projection; products, suppliers/quotes, POs/receipts/close remainder, crates, openings, godown, stock counts and GST bills go through the authority and outbox and survive restart; GST numbers are allocated by the authority; the loading charge is applied on New Bill.

**Still open or new (OPEN-013):** bill image canvas layout and slanted italic; archive regeneration for the Latest balance only; hosted sync, activity log and Clear All inert; Customers list without mobile/address; product delete refused for a product on a posted bill (the HTML deletes it); crate component picker lists directory products only, so a new product cannot be a component; stock count form sits in the lots modal rather than the HTML's adjust-stock dialog; the Settings reorder default is applied to the simulation from shop settings, not journaled; the SQL functions implement simplified rules (FIFO on cancel/edit, balances) checked only by the conformance contract, not against core fixtures.

**New OPEN-004 questions (both authorities deny the Manager on each):** may a Manager's New Bill start with the default loading charge (Settings is Owner-only; Manager drafts start at 0); may a Manager run any of the new commands; should the Owner device hold full owner state or per-screen rows only; which catalog rate a Manager may see from the hosted pull (sell rate there, provisional rate locally); who may delete a product on posted bills; should the authority mint GST bill identities (devices choose them now); may a Manager read status of its own requests.

**NOT RUN:** macOS smoke (session locked: `CGSSessionScreenIsLocked`, the app exposed 0 windows to accessibility; caffeinate cannot unlock); Windows; Supabase CLI stack; hosted REST/auth; real WhatsApp handoff; frozen HTML runtime (OPEN-008); the Android lots-modal check (tap missed).

## Module split, SQL authority parity with the core, unknown outcomes, revocation and REST transport

Development evidence only, synthetic fixture. `LocalAuthority` stays a journaled development simulation; the SQL functions and PostgREST ran only in disposable local containers (postgres:17 → PostgreSQL 17.12 with pgTAP 1.3.4 from PGDG apt; `postgrest/postgrest` → PostgREST 16.6, pulled for this run), bound to 127.0.0.1 and removed afterwards. Manager stays provisional-only. Every commit passed `cargo fmt`, clippy `-D warnings` (`--all-targets`) and `cargo test --locked --offline --workspace`. Baseline **735/0/3**; final **780 passed, 0 failed, 3 ignored** (opt-in Postgres/REST cases return early without their env). New dependency: `ureq =3.5.2` (default features: rustls with ring and webpki roots, gzip; no native-tls), one `cargo fetch`; alm-sync now also uses the existing workspace `serde_json`.

| Step | Commits / tests | Platforms | Result |
|---|---|---|---|
| 1. Split | `5107a14`; 735 | Rust | device → device/account; bill_entry → bill_entry/search; intent → text/outcome/tests, codec → codec/parse; local → apply/authority, commands → purchasing/books; gst_bills → rows/schema; projection → schema/read/write (+books/owner). No non-test source in alm-app/alm-sync/alm-store over 250 lines (also checked after every later step). |
| 2a. Differential suite | `9b97f7e`; 744 | Rust; postgres:17 | `alm_sync::wire`: the SQL function and JSON terms per intent, outcome/status/lookup parsing, SQLSTATE → typed error, and the per-screen projection rows both ways, shared by the dev Postgres adapter, REST and the simulation. `tests/differential_postgres.rs` drives the same commands (same request IDs, plus identical retry and status) through both authorities and compares after every step: outcomes (invoice and GST numbers), Owner rows (sales, receipts, Cash Book, balances, stock, catalog, products, suppliers, crates, godown, GST bills, sale costs, stock value, buy rates, quotes, PO outstanding), the Manager projection, every product's active FIFO lots (date, quantity, unit cost) and fridge count. Scenarios: batch1, batch2, batch4, milestone_c, L14 ledger, L15 Cash Book, L10 FIFO layers, partial PO, GST bills. Pg is seeded from the simulation's own lots. First run: 9/9 scenarios differed (list below). |
| 2b. SQL fixes | `c58cc46`; 744 | postgres:17 | New migration `20261125000000_core_parity.sql`. With `ALM_PG_URL`: differential **9/9**, conformance **27/27** on Pg, alm-sync total **76/0**; pgTAP **326 + 8 + 17** ok. |
| 2c. Row format | `502f80d`; 745 | Rust | `LocalAuthority::pull` builds the core snapshot, encodes it as `pull_projection` rows and returns it through the same decoder as Pg/REST; test that the Manager wire holds only `catalog`. Owner and Manager projection tests pass unchanged. **Partial:** the simulation still adds its read state as an Owner-only `dev_state` section (SQL/REST never send it), because Owner screens beyond the row-backed ones (Sales, Customers, Stock, Cash Book lists) still rebuild a fixture from it. |
| 3a. Unknown outcomes | `4295cfc`; 748 | Rust; postgres:17 | `SalesAuthority::lookup(role, request, intent)` → `Committed(outcome)` / `NotCommitted` / `OtherIntent`, no effect, Owner only; in LocalAuthority, SQL (`20261125010000_request_lookup.sql`, pgTAP 6 ok), Pg/REST adapters and the conformance suite (case 27). Reconnect resolves by lookup against the stored intent. Card reads "Outcome unknown: check status / retry with the same request"; sending an intent identical to an unresolved one is refused without minting a request ID. |
| 3b. Downgrade/revocation | `bb818ca`; 750 | Rust (SQLite file bytes) | The authority answers a pull with the role it grants (never more than asked; `decode_batch` accepts a lower role; a pull denial means revoked). Downgrade: Owner projection file purged (`secure_delete` + VACUUM) and deleted, outbox purged (request numbering continues from `sqlite_sequence`), outputs/`restored`/staged restore files deleted, open reviews and forms cleared, device continues as Manager. Revocation: projection rows and outbox purged, every command blocked (`with`, `require_owner`, draft edits), alert with account switch only. Tests scan every device file (not the simulated authority's journal) for customer names, catalog names and intent text. |
| 4. REST | `37988fc`; 780 | Rust; postgres:17 + PostgREST 16.6; Android build | `RestAuthority` (`POST <base>/rpc/<fn>`, `Authorization: Bearer`, `apikey`, typed errors from `code` ALM01–ALM08/42501, 401/403 → Denied, codeless 5xx → Unavailable). `tests/rest_authority.rs` mints HS256 owner/manager JWTs in the test (role `authenticated`, `app_metadata.role`) or takes `ALM_JWT_OWNER`/`ALM_JWT_MANAGER`; resets and seeds per case through `ALM_PG_URL`: **29/29** (27 conformance cases through REST, Manager denial + raw Manager body without cost/buy/FIFO/margin/profit/lot/stock/balance/dev_state fields, HMAC RFC 4231 check). `cargo tauri android build --debug --apk --target aarch64 -- --locked --offline` builds with ureq/rustls/ring. Settings card "Development authority (REST)" (Owner only, stored in the device data folder `dev-authority.txt`): switching clears the projection; default stays the simulation. |
| 5. Smokes | — | macOS (unlocked); Android 15 tablet AVD `alm-trial` | **macOS**, driven through the accessibility tree only (no keystrokes: the user was active in other apps), window-only captures in `phase2-local/target/macos-batch6/`: Settings REST card pointed at 127.0.0.1:9; Godown save → "outcome unknown" notice and card (request trial-3); the same save again refused with no new request; quit + relaunch: unknown card persisted; back to the simulation → Check status (still unknown, never sent there) → Retry the same request → confirmed; Godown row shown after another relaunch; stock-lots modal opened. **Android** (`adb exec-out screencap`, `target/android-batch6/`): posted Bill #2 (customer and item picked from the suggestions), force-stop + relaunch (sale kept, checkpoint 10), REST at 10.0.2.2:9 → Godown save → unknown card, force-stop + relaunch (card kept), back to the simulation → retry → Confirmed, stock-lots modal (Smoke Orange) opened. `adb emu kill`. |

**SQL vs core differences found (first differential run) and their fixes:** (1) catalog sent the sell rate and every product; core sends directory products at the provisional rate → `products.provisional_minor`. (2) no stock rows (on hand ascending, catalog order) → `stock` rows. (3) sale rows lacked item names and the customer balance → item captured at posting, balance = customer balance (0 when cancelled). (4) receipt slot was the table ID and customer its ID → 0-based slot, customer name. (5) Cash Book IDs came from a global identity → numbered from 0, never reused; date desc, ID desc. (6) PO status missing → Pending / PartiallyReceived / Completed. (7) receiving at a typed rate left the buy rate and the supplier's quote → both updated. (8) cancel created a new dated lot and restore took FIFO from any lot → per-line allocations (`sale_line_lots`); cancel/restore move exactly those lots. (9) edit down created an unknown-cost lot and the sale cost was not refrozen (L10: core ₹3,630.64, SQL ₹3,840.00) → release to the line's newest lots, extra taken oldest first, frozen unit cost = round half up(line cost / qty), sale cost = Σ frozen × qty. (10) cancel/restore when already in that state was rejected; core: no-op success. (11) cancel of unpaid or typed bills was allowed; core requires a part-paid named bill. (12) cancel after any intervening stock movement was allowed; core rejects (movement epoch) → `authority_state.movement`, `sales.epoch` (ALM08, matching the core's rejection kind). (13) posting accepted typed/walk-in/renamed customers and paid > total; core requires the directory customer with its directory name, a bill date and 0 ≤ paid ≤ total, checked after prices and before stock. (14) sales and sale costs ordered by invoice; core newest first. (15) products/buy rates/quotes ordered by ID; core catalog order (`products.ord`). (16) stock value differed as a consequence of (8)–(9). Not drivable through `SalesAuthority`, so not compared: crate sales and crate component movements (no crate sale intent); a zero-rate receipt on a zero-rate PO line (core uses its running average cost, SQL the line rate 0).

**Changed test expectations:** `authority_commands.test.sql` sale cost after the edit 14000 → **21000** (frozen 7000 a packet × 3, the core rule). Setup-only: pgTAP `post_sale`/`authority_commands` and the opt-in Rust `postgres_authority`/`postgres_replay` now seed a FIFO lot and a directory customer and send customer and bill date (posting requires them, as in core); the `p3` shortage case carries a customer so it still tests ALM04; pgTAP seeds `provisional_minor` so the Manager catalog keeps its two products; `conformance_postgres` seeds Pg from the simulation's lots with their costs.

**Still open (OPEN-013):** bill image canvas layout and slanted italic; archive regeneration for the Latest balance only; hosted sync, activity log and Clear All inert; Customers list without mobile/address; product delete refused on posted bills; crate picker lists directory products only; stock count form in the lots modal; Settings reorder default not journaled; Owner screens outside the projection rows still read the simulation's `dev_state`, so with the REST switch they are empty and Owner review cannot price drafts (posting from the app through REST is not possible yet); crate sales are not authority commands.

**New OPEN-004 questions (implemented conservatively, not decided):** on downgrade or revocation, must Manager drafts, the account's device GST tables, `shop.json` settings and full backups also be purged (kept now)? may queued or unknown intents of a downgraded Owner be dropped (purged now) or handed to another Owner device? who may resolve an unknown intent after the device switches authority (the new authority answers "not committed")? may a Manager look up its own requests (Owner only now)? may a Manager see the authority's per-screen rows beyond the catalog?

**NOT RUN:** Windows; Supabase CLI stack; hosted Supabase (REST and auth); real WhatsApp handoff; frozen HTML runtime (OPEN-008); macOS typing-based steps (keystrokes avoided while the user was active; the New Bill customer suggestion list is not exposed to accessibility on macOS, so the macOS smoke posted no sale — the Android smoke did).

## Owner book rows instead of dev_state, crate sales, REST end to end, OPEN-013 fixes and accessibility

Development evidence only, synthetic fixture. `LocalAuthority` stays a journaled development simulation; the SQL functions and PostgREST ran only in disposable local containers (`postgres:17` → PostgreSQL 17.12 with pgTAP from PGDG apt on 127.0.0.1:55432; `postgrest/postgrest` on 127.0.0.1:3000, JWT secret generated per run, tokens minted locally and never committed), removed afterwards. Manager stays provisional-only; no cost, buy rate, FIFO value or margin reaches a Manager. Every commit passed `cargo fmt`, clippy `-D warnings` (`--all-targets`) and `cargo test --locked --offline --workspace`. Baseline **780/0/3**; final **797 passed, 0 failed, 3 ignored** (opt-in Postgres/REST cases return early without their env). JS glue **11/11**. No new dependencies; `Cargo.lock` unchanged.

| Step | Commits / tests | Platforms | Result |
|---|---|---|---|
| 1a. Book rows, no dev_state | `fe092d6` 780; `05690d4` 780 | Rust; postgres:17 | Core `projection::book`: typed Owner rows for everything the remaining Owner screens and the priced review are computed from (settings, products with every FIFO layer and count history, checkout terms, posted bills with lines, prices, payment, receipt fields, frozen costs and lot allocations, receipts, customers, purchasing products/suppliers/price columns/running costs/quotes/orders with per-line receipts, crates, godown, GST bills, Cash Book). `ConfirmationFixture::owner_book` / `from_owner_book` (no `demo-fixture`); the device rebuilds its read-only view from the rows; `state_sections`/`dev_state` deleted. The JSON codec is the core's (`book::to_json`/`from_json`), used by the wire and by the device file (`owner_state_sections` now holds book sections). `pull_projection` sends `owner.book` (migration `20261126000000_owner_book.sql`: new columns/tables and command wrappers keeping the bookkeeping). New check `assert_book_view`: all 17 Owner screens rendered from the book equal those rendered from the simulation's own state (batch1, batch1 edit, batch2 incl. crate, batch3, batch4, restart writes). |
| 1b. Differential + Manager check | `05690d4` (book compare), `0853d1f` 780 | Rust; postgres:17 | Differential compares every book section (creation keys and activity times masked as the authority's own clock); 9/9 scenarios. `manager_projection_tables` adds every book cost value (lot costs, buy/purchase/average rates, margins, quotes, receipt rates, frozen costs, allocations) to the forbidden set and checks the Owner file holds the book; REST Manager pull forbids `book`/`allocations`. |
| 2. Crate sales | `e815cc7` 784 | Rust; postgres:17; PostgREST | `Intent::SellCrate`/`SalesAuthority::sell_crate`; LocalAuthority via the new core `owner_billing::sell_crate` (template copied as the bill's only row, each component a separate FIFO demand); SQL `sell_crate` (migration `20261126010000_crate_sale.sql`); conformance case 28 (Local, Pg, REST); L10 differential adds a repeated-product crate across dated layers, stale rate, paid above total, typed customer, shortage, already posted, refused cancel/edit, a receipt after, a case-only crate: identical outcomes, lots, costs, book and `sales_unsupported`. Crates screen gets a Sell form (customer, crates, date, paid). OPEN-010: costs are the depleted lots', as the core. |
| 3a. REST end to end | `60933f4` 786 | Rust; postgres:17 + PostgREST | `alm-app::rest_e2e` (opt-in `ALM_REST_URL`, `ALM_JWT_OWNER/MANAGER`): Manager draft → Owner review priced from REST book rows → confirm with the response dropped by a local proxy → retry same request (one outbox entry, invoice 1 ₹120.50) → receipt ₹10 → Cash Book ₹30 → edit to 3 × ₹120.50 (balance ₹331.50) → cancel (balance −₹10) → PO with receipts 4 @ ₹69 and 3 @ ₹71.50 (PartiallyReceived 7/3) → crate sale 2 × ₹400 (paid ₹300) → count Soda −1 → GST bill; stock Lime 53 / Soda 33 exact; a second device (own root, Owner token) pulls an identical snapshot and identical rendered screens; Manager denied, its SQLite file free of cost words and the ₹69/₹71.50 rates. 1/1. |
| 3b. Android REST | `530e583` 786 | Android 15 tablet AVD `alm-trial` | Containers on 127.0.0.1, `adb reverse tcp:3000`, Settings REST card with a minted Owner JWT typed on the device; New Bill → Owner review (₹120.50 from the REST book) → confirm: Postgres row invoice 1, total 12050, paid 2000; force-stop + relaunch: Sales shows #1 (checkpoint 1); back to the built-in simulation. Found: the confirmation said "in the local simulation" under REST → fixed (`530e583`). Captures `target/android-batch7/01…11`. |
| 4a. Customers | `36aef51` 787 | Rust; postgres:17 | Customer rows carry mobile, addr1, addr2 (core projection from the directory; SQL `customers` columns, migration `20261126020000`; device table `projected_customer_contacts`); list shows mobile/"—" and "addr1, addr2"; search matches name or mobile (`c.mobile.includes(q)`); ledger header "mobile · address". |
| 4b. Crate picker | `119bec5` 788 | Rust | Component picker lists every catalog product (a product just added can be a component). |
| 4c. Stock adjust | `a12098f` 789 | Rust | "Adjust" per Stock row opens the HTML's adjust dialog (current on-hand, counted prefilled, fridge, reason, note, Cancel/Save, "Stock adjusted ✓", blank → "Enter the counted quantity"); the lots modal no longer holds a count form. |
| 4d. Reorder default | `5a183f6` 793 | Rust; postgres:17 | `Intent::SetReorderDefault`; LocalAuthority; SQL `set_reorder_default` (migration `20261126030000`; a blank product level takes it, as the core); conformance case 29; differential step. Settings and restore send it only when it changed; the screen reads it from the book. |
| 4e. Activity log | `29eb48b` 795 | Rust; postgres:17 + PostgREST | Authority-recorded `logAct` entries: bill-save (bills and crate sales), bill-edit, bill-cancel, bill-restore, payment, grn, adjust, prod-delete, crate-save/edit/delete, gst-save/edit/cancel/delete, with time, device (persistent `device-id.txt`, `x-alm-device` header to REST) and account (journal caller / JWT `sub`); message parts stored, text formatted by the core as the HTML (`moneyR`, `fmtN`). SQL by triggers (migration `20261126040000`). Settings Activity Log card: last 200, newest first, When/Device/Action/Details; Owner only. Differential compares the log; the REST end to end asserts all 10 entries with the device. |
| 5. Accessibility | `17f9fe1` 796; `68f8a4a` 797 | Rust; JS 11/11; macOS AX | Every search box is `role="combobox"` with `aria-autocomplete`, `aria-expanded` (kept by the glue) and `aria-controls` a labelled `role="listbox"` (New Bill customer and item, Receive Payment, GST customer and each item, Godown); options carry `aria-label`, `aria-selected`, `tabindex`; a click alone picks (assistive technology), a pointer pick is not repeated. Rendered-HTML test for all lists. On macOS the AX tree shows "AXList Customer suggestions" with each option and AXPress picks it. |
| 6. Smokes | `e88834c` 797; `68f8a4a` | macOS (partial); Android | **macOS** (AX only, no keystrokes): the first launch failed on an existing device file (`no such table: projected_customer_contacts`) → older files are now upgraded and rebuilt (`e88834c`, test). Relaunch: WebKit exposed its tree after `AXEnhancedUserInterface`; New Bill: customer combobox set → listbox options → pressed "Synthetic Customer" (selected); item picked but the line was not added without Enter → item options now submit the line, as the HTML's pick fills it (`68f8a4a`). The session then locked (`CGSSessionScreenIsLocked`); posting, activity log, quit/relaunch on macOS **NOT RUN**. **Android**: final APK (`-- --locked --offline`), AVD `alm-trial` `-gpu host -no-snapshot`, `adb exec-out screencap` (`target/android-batch7/12…19`). Built-in simulation: New Bill customer and item picked from the lists (the item pick now adds the line), saved, Owner review ₹120.50, confirmed Bill #3; Settings Activity Log shows "bill-save #3 Synthetic Customer ₹121" with this device's ID (older journal lines carry no device and replay at their journal time or, when unstamped, the replay time); force-stop + relaunch: Sales lists the 3 bills (checkpoint 12). REST (fresh seeded Postgres, `adb reverse`, Owner JWT typed on the device): posted Bill #1 "confirmed by the REST authority", Postgres `activity` row with the device ID and the token subject; force-stop + relaunch: Sales shows #1 from the projection (checkpoint 1); switched back to the built-in simulation. `adb emu kill`; both containers removed. |
| 7. Results | this section | — | — |

**SQL vs core differences found and fixed (differential, this batch):** (1) the authority's movement counter must start where the shop's does (seeded) for bill epochs to compare; (2) the purchasing cost list is in the order products first gained a running average, not catalog order (`purchase_cost_seq`); (3) a cancel or restore counts as a change of the bill (its change counter), as an edit does; (4) deleted GST bill keys are `gst-N`, not numbers; (5) draft ids are text in SQL (pgTAP uses `p1`); (6) a new product starts with an empty, undated, unknown-cost opening layer in the core, so its lots keep the core's indices; (7) bookkeeping SQL did not keep and the screens need: per-line purchase receipts with their typed rates, running average receipt cost and registered buy rate, tax overrides, seeded opening, the customer's balance after each bill change, receipt after-invoice / time / selected name, customer registered/has-balance/opening flags, supplier price columns and quote order, crate last id, piece MRPs, checkout terms, PO cancelled; (8) a blank product reorder level took a constant 5 in SQL, the Settings default in the core; (9) crate bills: SQL lists them nowhere in Sales but reports `sales_unsupported` as the newest crate bill and drops sale costs, as the core's Sales list does. Not compared: authority time stamps (masked), the zero-rate receipt on a zero-rate PO line (as before).

**Changed test expectations:** `alm-store/tests/outbox_projection.rs` Owner fixture `state` → `book` (dev_state deleted); `alm-sync/tests/local_authority.rs::pull_uses_the_hosted_row_format` asserted `dev_state` in the Owner rows → asserts `book` present and `dev_state` absent; `differential/mod.rs` no longer clears `owner.state`; `billing_tests::new_bill_renders_connected_choices_in_source_layout` item options gain ` data-submit="add"` (a pick adds the line, step 6). Core: no expectation changed. The core now counts a crate bill sold to a named customer as a bill in the customer ledger, Cash Book day and Dashboard (otherwise any authority crate sale broke the Owner pull); the L04 oracle test that pins crate bills as unsupported in the Sales list is kept, so Sales shows the existing unsupported notice once a crate bill exists.

**Still open (OPEN-013):** bill image canvas layout and slanted italic; archive regeneration for the Latest balance only; product delete refused on posted bills; crate sales are made from a Sell form on Crates, not as a New Bill crate row; with a crate bill the Sales list shows the unsupported notice, and crate bills cannot be edited, cancelled or imaged; activity times show as UTC `dd-Mon-yyyy hh:mm` (HTML: device-local en-IN); the HTML's restore/clear/sync log entries are not recorded (device or hosted actions); Manager New Bill drafting still reads the simulation's catalog, also with REST; "Clear All" and the hosted sync / Google Sheets / folder cards stay inert (as before).

**New OPEN-004 questions (implemented conservatively, not decided):** who may read the activity log (Owner only) and should it name the account by token subject; may a Manager sell crates (denied); may a Manager see customer mobile/address (Manager rows hold none); may a Manager change the default reorder level (denied). Found, not fixed: request IDs are `account-n` per device, so two devices of one account mint the same IDs and the second device's first command would be refused as a conflict.

**NOT RUN:** macOS posting, activity log and relaunch (session locked); Windows; Supabase CLI stack; hosted Supabase (REST and auth); real WhatsApp handoff; frozen HTML runtime (OPEN-008).

## Request identity across devices, OPEN-013 closures and the legacy import rehearsal

Development evidence only, synthetic data. `LocalAuthority` stays a journaled development simulation; the SQL functions and PostgREST ran only in disposable local containers (`postgres:17` with pgTAP on 127.0.0.1:55432; `postgrest/postgrest` on 127.0.0.1:3000; JWT secret generated per run, tokens minted locally and never committed), removed afterwards. Manager stays provisional-only; no cost, buy rate, FIFO value or margin reaches a Manager (the legacy import rows travel in the Owner book only). Every commit passed `cargo fmt`, clippy `-D warnings` (`--all-targets`) and `cargo test --locked --offline --workspace`, except that `a95b96b` was first committed with two clippy errors (the local check script did not stop on clippy); it was amended before any later commit, so the recorded hash is green. Baseline **797/0/3** at `5431c02`; final **833 passed, 0 failed, 3 ignored**. JS glue **11/11**. No new dependencies; `Cargo.lock` unchanged. Opt-in suites (with `ALM_PG_URL` / `ALM_REST_URL`): conformance on Postgres 34/34 and REST 38/38, differential 9/9 at `44ea2d2`, the new `legacy_import` differential at `6f872e5`, REST end to end 1/1 at `2a8103f`.

| Step | Commits / tests | Platforms | Result |
|---|---|---|---|
| 0. Missing module | `5431c02` 797 | Rust; clean worktree | `crates/alm-sync/src/local/activity.rs` committed alone; a clean `git worktree` at `5431c02` passed fmt, clippy and the full suite (797/0/3). Every commit from `29eb48b` to `2a6ff3e` lacks this file and does not build from a clean checkout. |
| 1a. Device ID | `c559d41` 800 | Rust | Each install draws a 64-bit device ID once (std `RandomState` hashers over time, process ID and a stack address), `dev-<16 hex>` in `device-id.txt`, kept across restarts and restores; an ID written by an earlier build is kept. Request IDs are `<account>:<device>-<n>` (`alm_sync::request_prefix`, account shortened so a 20-digit sequence fits 64 bytes). Outbox entries under the old `account-n` form stay resolvable (retry test). |
| 1b. Two devices | `c04f75e` 804 | Rust; postgres:17; PostgREST | Conformance `two_devices` (Local, Pg, REST): each device's first request posts with no conflict and distinct invoices; identical retries return the original receipts; reuse with another intent conflicts; one `account-n` ID from two devices conflicts. REST: two threads post at the same moment. REST end to end: both app devices send a payment at once; device B's first request is `trial:<device>-1` and its retry returns the original outcome. |
| 1c. Activity identity | `4809c42` 804 | Rust; PostgREST | The logged device is the install ID the request carries (LocalAuthority caller; `x-alm-device`); the account is the login identity (LocalAuthority account; JWT `sub` in SQL), never the account inside a request ID (restart test; REST two-device test checks `alm-test-owner`). |
| 2a. Crate bills in Sales | `d9ce511` 812 | Rust; postgres:17; PostgREST | A named crate bill is listed (one item named by its crate, searched by that name, `1 items · N pkt`), viewed (estimate and bill image line `Crate: <name>`, crates counted in the items total as `totQty`), edited in place (crates and rate; component packets follow from/to lots at the frozen unit cost; loading per packet stays the posted one), cancelled and restored. Core `edit_crate_bill`; SQL `edit_crate_sale_body` and unguarded `set_sale_cancelled` (migration `20261127000000`); conformance `edit_crate_sale`, `cancel_crate_sale`; L10 differential edits up/down, below paid, shortage, two lines, cancel, edit while cancelled, restore, cancel of an unpaid crate bill. |
| 2b. Crate row on New Bill | `fe5db4e` 813 | Rust; macOS; Android | "📦 Add Crate" (saved template, crates) makes the bill's sole crate line; the row shows the HTML's `crateRow` (name, contents, Crate, rate, qty, amount, ×) with core totals (`crate_line_amounts`); a saved crate bill posts through the same `SellCrate` command. The Crates screen's Sell form and the `crate_sell` command are removed: the HTML has no equivalent. Manager sees no crate control (OPEN-004). |
| 2c. Activity times | `8843d43` 814 | Rust; macOS | Core `activity_time` gives `dd Mon, hh:mm am/pm` (en-IN `toLocaleString` with 2-digit day, short month, 2-digit hour and minute) at the device's UTC offset, which the page now sends with the start date. macOS showed `25 Nov, 02:13 am` at 02:16 IST. |
| 2d. Restore / clear log | `6904819` 817 | Rust; postgres:17 | `Intent::RecordRestore` (SQL `record_restore`, migration `20261127010000`; conformance, differential): a successful backup restore logs `restore — Backup file restored` with device and account; a rejected file logs nothing. The app's Clear All stays inert, so no `clear` entry exists to record. |
| 2e. Manager catalog | `cae1e65` 818 | Rust; PostgREST | Manager New Bill search, line add and provisional preview read the Manager's pulled catalog (names and sale prices) from LocalAuthority or REST; GST from the directory, else `gstInfo`'s keyword default (OPEN-012 unchanged). REST end to end checks the catalog equals the REST pull. |
| 3a. Legacy parser | `a95b96b` 822 | Rust | Core `legacy::LegacyBackup`: `restoreJSON`'s check (truthy `products`) and a port of `migrate()` L464–620 with every fix-up, deterministic (`MigrateClock`; `uid` as `<prefix>_mig<n>`). All 17 collections kept. Departure: `freshDB().meta`'s shop identity is not copied into code; missing identity fields become blank. |
| 3b. Importer | `44ea2d2` 828 | Rust; postgres:17; PostgREST | `legacy::import` (mapping `legacy-map-1`), `Intent::ImportLegacy`, SQL `import_legacy` (migration `20261127020000`): manifest (SHA-256 digest, mapping version, legacy ID → authority ID and status per record), quarantine with reasons, records staged as `<kind>-<n>` (nothing posted, no number issued). The same file returns the earlier manifest; a changed record is quarantined; no duplicates. Conformance `import_legacy` (Local, Pg, REST). |
| 3c. Reconciliation | `959dbdf` 830 | Rust | Core `legacy::controls` (HTML arithmetic) and `reconcile`/`dry_run`/`live_numbers`: invoices (number, status, totals, `nextBillNo`), GST bills (`nextGstNo`), payments, customer balances (`custBalanceMap`), Cash Book days, stock by item and location (shop, fridge, godown), FIFO lots and value; each line match / explained by quarantine / unexplained; numbering shown, not issued. |
| 3d. Differential + REST | `6f872e5` 831 | postgres:17; PostgREST | Differential `legacy_import`: both files, a repeat, an edited file; identical `book.legacy` and identical reports from each authority's rows. REST end to end: import from the app outbox; report equals the dry run; repeat changes nothing; nothing posted; Manager file holds no legacy rows. |
| 3e. App import | `2a8103f` 833 | Rust; macOS; Android; PostgREST | Settings > Backup & Restore > "Import legacy backup (rehearsal)", Owner only: files from the app's `legacy-import` folder; dry run (reconciliation, quarantine, nothing sent); "Confirm import of this file" sends the import; then the manifest, quarantine and post-import report. Manager: no card, commands refused. `parse_for_import` takes `migrate()`'s clock from the file so a reparse is identical. |
| 4. Smokes | — | macOS; Android 15 tablet AVD | **macOS** (session unlocked, AX via `AXEnhancedUserInterface`, keystrokes for search boxes, `caffeinate -dimsu`): New Bill Synthetic Customer + Synthetic Lime → saved → Owner review ₹120.50 → Bill #1 confirmed; Crates → New Crate "Smoke Crate" (₹400, 2 Lime); New Bill Synthetic Market + 2 Smoke Crate (₹800) → saved → paid 300 → "Crate bill #2 posted: 4 packets"; Sales lists it (`1 items · 4 pkt`); Settings Activity Log in local time with this device's ID; legacy dry run of `rehearsal-a` (payments ₹311.01 vs ₹261.00 explained by quarantine); quit (⌘Q) and relaunch: Sales still lists #1 and #2. Captures `target/macos-batch8/01…02`. **Android**: APK built with `-- --locked --offline`; AVD `alm-trial` `-gpu host -no-snapshot` windowed; New Bill Synthetic Customer, crate row "Smoke Crate" (a template already saved in that device's simulation) × 2 (₹800, contents shown), saved, posted "Crate bill #4 posted: 2 packets"; Sales lists #4 (`1 items · 2 pkt`); Settings legacy dry run of `rehearsal-a` (36 to import, 4 quarantined, 1 unexplained: invoice numbering against this device's live series); force-stop + relaunch: Sales lists #4 (checkpoint 13). `adb exec-out screencap` captures `target/android-batch8/01…12`. `adb emu kill`. Both containers and their network removed. |
| 5. Results | this section | — | — |

**Reconciliation results (synthetic legacy fixtures, `crates/alm-core/tests/legacy/`):**

- `rehearsal-a.json` (current shapes: edited bill, cancelled bill, crate bill, walk-in bill, bill for a customer no longer in the file, part payments, PO with two dated receipts at different rates, a legacy purchase, two GST bills one cancelled, udhaar and openings, Cash Book, godown, stock log, a tombstone): 4 quarantined — `stock_log adj_2` (delta −0.5 is not a whole quantity), `payment pay_4` (₹10.005 below a paisa), `payment pay_9` (deleted in the same file, tombstone), `sale b_7` (unresolved reference customer `c_gone`). Every other difference (invoice #1007, active totals, next invoice from the imported rows #1007 vs #1008, payments total, Synthetic Customer ₹190 vs ₹200, Synthetic Market and the stock/FIFO lines for Guava) is explained by those records. Unexplained: 2 against a fresh authority (live invoice series 1 vs legacy next #1008; live GST 1 vs legacy next 3), 0 when the live series continue at or past 1008 / 3; 1 on the Android device (its GST series was already past 3). The dry run equals the post-import report (LocalAuthority, Postgres and REST).
- `rehearsal-b.json` (v1 shapes `migrate()` repairs: no ids, duplicate product name, null and numeric names, string amounts, broken item lists, a v1 stock map with `adjust` counters and a renamed product, not-a-list collections): 2 quarantined (`stockLog[0]` and `godown[0]`, no legacy ID). Unexplained: 1 (live invoice series vs legacy next #9), 0 with a continued series.

**SQL vs core differences found and fixed:** none. The crate bill edit/cancel/restore steps, the restore log entry and the legacy import (manifests, records, quarantine, and the reports computed from each side) matched the core on the first differential run.

**Changed test expectations (requested behavior changes):** core `oracle_controls::l04_checkout_and_crate_reject_in_range_before_search_but_not_outside_range` pinned crate bills as unsupported in the Sales list; split into `l04_checkout_rejects_in_range_before_search_but_not_outside_range` (checkout bills, unchanged) and the new `l04_a_named_crate_bill_is_listed_and_searched_by_its_crate` (2a). `restart_tests::a_crate_sale_goes_through_the_authority_and_survives_a_restart`: `sales_unsupported` Some(1)/Some(2) → None and two listed bills (2a), and it now sells through New Bill instead of the removed Crates Sell form (2b). `rest_e2e`: `sales_unsupported` Some(2) → None, two listed bills (2a); the crate sale goes through New Bill (2b). L10 differential: "crate cancel refused" / "crate edit refused" became the crate edit, cancel and restore steps, and `sales_unsupported` Some(9) → None (2a). `receipt_preview` tests: `PreviewLine` gains `label: None` (no value changed). No other expectation changed; no test removed or ignored.

**Still open (OPEN-013):** bill image canvas layout and slanted italic; archive regeneration for the Latest balance only; product delete refused on posted bills; a New Bill holds either items or one crate (the HTML allows a crate line beside item lines); the HTML's `sync` log entries (no hosted sync in the app) and `clear` (Clear All inert); Clear All and the hosted sync / Google Sheets / folder cards inert; a Manager's customer picker still comes from the device directory (Manager rows hold no customers); a legacy file must be placed in the app's `legacy-import` folder (no file picker).

**New OPEN-004 questions (implemented conservatively, not decided):** may a Manager add a crate row on New Bill (denied, as crate sales); who may run a legacy import and see its manifest and quarantine (Owner only; the rows include buy rates and costs); should the authority parse the raw legacy file itself instead of trusting the device's mapped plan (SQL checks only the plan's shape); who resolves quarantined legacy records and on what evidence (OPEN-003); should a device ID be bound to a provisioned device rather than drawn by the install.

**Clean-worktree check:** `git worktree add` at `2a8103f` (last code commit), separate target dir: fmt clean, clippy `-D warnings` clean, full workspace tests **833/0/3**. The final commit (this section only) is checked the same way before the final message.

**NOT RUN:** Windows; Supabase CLI stack; hosted Supabase (REST and auth); real WhatsApp handoff; real legacy data or protected copies (OPEN-002); the frozen HTML runtime (OPEN-008), so `migrate()` and the control arithmetic are ported from the source, not observed; on macOS the legacy import confirmation (dry run only; the confirmed import ran in the Rust and REST end-to-end tests) and crate bill edit/cancel from the Sales screen; on Android the legacy import confirmation and crate bill edit/cancel.

## Mixed bills, legacy import integrity, real accounts, file picker, scale, default-deny roles and release builds

Development evidence only, synthetic data. The SQL functions, PostgREST and GoTrue ran only in disposable local containers on 127.0.0.1 (`postgres:17` with its defaults, pgTAP installed from the distribution's package; `postgrest/postgrest`; `supabase/gotrue` v2.198.0); JWT secret, GoTrue role password and test-user password generated per run in a temporary folder, tokens minted locally, nothing committed; containers and network removed afterwards. No server tuning: `max_locks_per_transaction` stays 64 and no `shared_preload_libraries` (pg_stat_statements was loaded for diagnosis only, then `ALTER SYSTEM RESET ALL`, restart, and every suite rerun on a new default container). Manager stays provisional-only; no cost, buy rate, FIFO value or margin reaches a Manager. No new dependencies; `Cargo.lock` unchanged this round except as recorded at `c511dff`.

| Step | Commits / tests | Platforms | Result |
|---|---|---|---|
| 1. Mixed bills | `6151b5d` | Rust; postgres:17; PostgREST | Crate rows beside item lines on one New Bill (HTML `draft.items`); SQL `post_sale`/`edit_sale`/`crate_rows`; conformance `mixed_sale_lifecycle`, differential `l10_mixed_bills`. |
| 2a–c. Legacy integrity | `0b17687`, `9c790f8`, `d14a2f1` | Rust; postgres:17; PostgREST | Raw file uploaded and hashed by the authority (ALM05 on a digest mismatch), entry pointers; `alm-cli verify-legacy-import`; Owner-only quarantine resolution (keep excluded / import corrected). |
| 3a–c. Real accounts | `53540a8`, `c6f6209`, `974046f` | Rust; postgres:17; PostgREST; GoTrue | Role from `auth.users.raw_app_meta_data` for live GoTrue users; `GoTrueSession` (sign-in, refresh, sign-out, `SignedOut`); the app's REST mode signs people in, tokens in memory only. |
| 3d. File picker | `c511dff` | Rust; JS glue | Platform file dialog for backups and legacy files, copied into the app's folder first; Android `content://` copy-in. |
| 5. Scale | `f93dc1d` 863 | Rust; default postgres:17; PostgREST | 20,000 bills post, import, reconcile, pull and render on a default server; details below. |

**Scale (step 5).** Synthetic shop: generated legacy file (`alm-core/tests/legacy/scale.rs`: 500 products, 1,000 customers, 20,000 bills of which one in ten mixed and one in twenty crate bills, some cancelled or walk-in, 2,000 purchases, 300 GST bills, 2,000 payments, 20 crate templates, 365 Cash Book days; 26,689 records to import) and a shop of 500 products and 1,000 customers that posts 20,000 bills (`alm-sync/tests/scale/shop.rs`). Debug builds on the development Mac (Apple M1 Pro), one run each:

| Step | ms |
|---|---|
| Parse the legacy file (`parse_for_import`) | 1,882 |
| Plan (`plan_file`: map + attach the source) | 3,172 |
| Import, LocalAuthority | 7,055 |
| Import, Postgres (`import_legacy`, one call) | 4,894 (5,134–5,387 over three repeats) |
| Reconciliation (`reconcile` from the pulled book) | 1,395 |
| Full `pull_projection` after the import, LocalAuthority / Postgres | 2,222 / 2,428 |
| Post 20,000 bills, LocalAuthority (app) | 7,164 |
| Full pull of 20,000 bills, LocalAuthority (app) | 4,308 |
| Post 20,000 bills through PostgREST (one transaction per call) | 54,831 (56,809 on the first container) |
| Full `pull_projection` of 20,000 bills through PostgREST | 8,057 (7,762) |
| Post 20,000 bills in one Postgres transaction (PgAuthority, opt-in `ALM_SCALE_ONE_TRANSACTION`) | 758,269 and 1,261,809 |
| Full pull after that, same transaction | 14,320 and 48,547 |
| Render Sales / Customers / Stock / Dashboard at 20,000 bills | 3,008 / 2,411 / 2,423 / 5,487 |

Each step asserts at most 5x its recorded time (`BASELINE_MS` in `alm-sync/tests/scale.rs` and `alm-app/src/scale_tests.rs`); `ALM_SKIP_PERF` skips the assertion.

- **Lock blow-up, cause:** every command took a transaction-scoped advisory lock keyed by its request ID (`replay`, `post_sale` bodies) and another keyed by its draft ID; such locks live until the transaction ends, so a transaction running many commands (the dev `PgAuthority` keeps one transaction per test) held one or two per command. On a default postgres:17 one transaction ran out of the shared lock table (SQLSTATE 53200, "out of shared memory") between 12,000 and 14,000 distinct advisory locks (measured: 12,000 fit, 14,000 failed; 20,000 bills need about 40,000). Hosted Supabase cannot raise `max_locks_per_transaction`.
- **Fix:** migration `20261128040000_bounded_locks`: `alm_private.xact_lock(space, key)` takes the two-key advisory lock `(space, hashtext(key) & 1023)`; request locks use space 1, draft locks space 2, so a transaction holds at most 2,048 of them whatever it runs; requests that share a bucket wait briefly; the order (request before draft) is unchanged. pgTAP `bounded_locks`: 20,000 commands in one transaction live and hold at most 1,024 request locks (29 s). The remaining advisory locks are fixed single keys (`suppliers`, `gst_bill_numbers`, `legacy_import`).
- **Second finding, fixed:** `import_legacy` sometimes took 62–69 s instead of 4 s. pg_stat_statements showed 64 s in `select * from legacy_records where kind = … and legacy_id = …`: PL/pgSQL switches to a cached generic plan after five calls, built while `legacy_records` looked empty (after a vacuum), i.e. a sequential scan, and keeps it as the table grows to 26,689 rows inside the call. `import_legacy` now has `set plan_cache_mode = force_custom_plan` (migration `20261128050000_scale`): 5.1–5.4 s whatever the table's statistics.
- **Quadratic steps removed earlier in step 5 (same results, checked by conformance and differential):** core posting applies a checked sale in place instead of copying the whole state per bill (`Catalog::stage_sale`/`commit_sale`, `post_saved_sale`); allocation lookups by range; legacy records indexed by (kind, legacy ID) with counts per kind; product lookups by ID and name for line loops; Sales list reads each bill's header directly. SQL (`20261128050000_scale`): `import_legacy` appends entries to an array and counts per kind as it goes; `crate_rows` in one pass; indexes on `sales.customer_id` and `receipts.customer_id`, each customer's balance computed once per pull; the owner book numbers lots once. `RestAuthority` reads answers up to 512 MB and gives a full pull 180 s (a full projection of 20,000 bills is about 21 MB).
- **One transaction, 20,000 bills:** no longer fails, but takes 13–21 minutes (38–63 ms per bill, rising): the same rows (`authority_state`, `invoice_counters`, the products and lots) are updated tens of thousands of times inside one transaction, and Postgres cannot prune those row versions until it ends. This is a harness shape only: a device's call is its own transaction (PostgREST: 2.7–2.8 ms per bill, flat). The test runs only with `ALM_SCALE_ONE_TRANSACTION`.
- **Harness:** the REST scale test now empties the public tables after itself too, so later opt-in suites start from the migrated state.

Opt-in suites on the default container at `f93dc1d`: pgTAP 326 + 2 + 8 + 17 + 6; conformance Postgres 37/37, differential 11/11, `postgres_authority` 2/2, `postgres_replay` 4/4, REST 41/41, `gotrue_session` 2/2, REST end to end 1/1 and `people_sign_in…` 1/1 (each on a freshly seeded database; run together they share one seed and the second fails), scale 3/3 (the import, REST and one-transaction tests, plus the JWT case), app scale 1/1. Workspace **863 passed, 0 failed, 3 ignored**.

**Role default-deny (step 6).** Migration `20261128060000_role_default_deny`: `alm_private.app_role` returns a role only from a live, unbanned `auth.users` row named by the token's subject; a token whose subject is no GoTrue user (or that has none) now gets no role, so every command and pull is refused (ALM06), unless the setting `alm.allow_claim_roles` is `on`, which only `supabase/tests/plain_postgres/bootstrap.sql` sets (`ALTER DATABASE postgres SET`; no migration sets it, and a PostgREST client cannot set it). The Postgres harnesses (`pg_authority`, `postgres_authority`, `postgres_replay`, `alm-cli verify_legacy_import`) also set it per transaction beside their claim; the PostgREST tests rely on the bootstrap (documented in `rest_authority.rs` and `rest_e2e.rs`). pgTAP `claim_roles` (7): with the setting off or empty a claim-only owner token, a well-formed but unknown user ID and a manager claim without a subject get no role and an Owner command is denied; with it on the claim is read. Live check through PostgREST with the setting reset: a minted owner token got `ALM06 denied` from `pull_projection`; a GoTrue owner's token got the full owner pull. Harness fix found on the way: `verify_legacy_import`'s Postgres case truncated the legacy tables without `legacy_resolutions`, which references them since `d14a2f1`, so it failed whenever it ran (it had not been rerun since); it now truncates that table too. On a new default container: pgTAP 326 + 2 + 7 + 8 + 17 + 6, conformance Postgres 37/37, differential 11/11, `postgres_authority` 2/2, `postgres_replay` 4/4, REST 41/41, `gotrue_session` 2/2, `verify_legacy_import` 2/2, scale 4/4 (import Postgres 5,079 ms; 20,000 bills through REST 52,076 ms, pull 6,180 ms), REST end to end 1/1 and `people_sign_in…` 1/1, app scale 1/1. Workspace 863/0/3.

**Release builds (step 7).** Tauri CLI 2.12.6, release profile, `--locked --offline`:

| Platform | Command | Artifact | Size |
|---|---|---|---|
| macOS (arm64) | `cargo tauri build --bundles app,dmg -- --locked --offline` | `target/release/bundle/macos/ALM Trial.app` (ad-hoc signed, not notarized) | 22.64 MiB (23,192 KiB on disk) |
| macOS (arm64) | same | `target/release/bundle/dmg/ALM Trial_0.1.0_aarch64.dmg` | 7,699,629 bytes (7.34 MiB) |
| Android (arm64-v8a) | `cargo tauri android build --apk --target aarch64 -- --locked --offline` | `gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk` (`libalm_app_lib.so` 24,594,392 bytes) | 26,291,374 bytes |
| Android | `zipalign` + `apksigner` with the local Android debug key, outside the repository, for the emulator | `alm-trial-release-debugsigned.apk` | 26,352,873 bytes |
| Windows | `.github/workflows/alm-app-windows.yml`: fmt, tests, clippy, then `cargo tauri build --bundles nsis -- --locked`; artifact `alm-app-windows-installer` (the NSIS `.exe`) | see the Windows CI result below | — |

No keystore, signing identity or certificate is committed. The build regenerated `gen/schemas/android-schema.json` and `mobile-schema.json` with the dialog plugin's permissions (missing since `c511dff`); committed with this step. The Windows workflow had failed since the frozen-HTML comparison was added: `alm-store`'s `milestone_d_replay` reads `/Users/apple/ALM/ALM_Business_Manager.html` at compile time, a file that is not in the repository (and must not be changed). The workflow now runs every workspace test and clippy target except that one (`cargo metadata` lists `alm-store`'s other test targets); it runs on the development Mac only and is NOT RUN on Windows.

**Smokes (step 8).** Against the local GoTrue + PostgREST stack (synthetic users `owner@alm.test` and `manager@alm.test`, password generated for the run; database seeded by `reset_and_seed_for_the_app`).

- **macOS, release `.app` built at `18526da`** (session unlocked, AX through `AXEnhancedUserInterface`, `caffeinate -dimsu`, keystrokes only into the app's own fields): Settings > Development authority set to `http://127.0.0.1:3000` / `http://127.0.0.1:9999`; signed in as the Manager (role Manager from the token; Sales "Only the Owner can open Sales"); signed out, signed in as the Owner; created the crate template "Smoke Crate" (₹400, 2 Synthetic Lime); New Bill for Synthetic Customer with Synthetic Lime and a Smoke Crate row (₹520.50), saved, Owner review, paid ₹100, "Bill #1 confirmed by the REST authority"; Sales lists `#1 · 2 items · 3 pkt`; the server's pull shows the bill with items Synthetic Lime + Smoke Crate, 3 packets. "📂 Choose a legacy file…" opened the macOS open panel; `rehearsal-a.json` (synthetic) chosen with ⌘⇧G; dry run (match / explained by quarantine lines); "Confirm import of this file": manifest 1, 36 imported, 4 quarantined; `pay_9` resolved "Keep excluded" with a reason ("Recorded: payment pay_9 kept excluded", listed under Quarantine — resolved). Quit (⌘Q), relaunched: sign-in screen (REST setting kept, no token kept), signed in as the Owner: Sales still lists #1; the server's book holds 36 legacy records, 1 manifest, 1 resolution. **Found and fixed:** the sign-in screen raised `TypeError: null is not an object (evaluating 'screen.content')` because the page Rust renders for it had no navigation template; it now carries the same `#screen-nav` template as every screen (`render.rs`; `device_tests` asserts it). Screen captures from this smoke were full-desktop shots and were deleted; none is kept.
- **Android, release APK rebuilt with that fix, debug-signed outside the repository**, AVD `alm-trial` (Android 15 tablet, `-gpu host -no-snapshot`, windowed), `adb reverse` for 3000 and 9999: the sign-in screen renders with its navigation and no error; REST URLs entered in Settings; signed in as the Manager (Owner review shows "Signed in as manager@alm.test (Manager)"), signed out, signed in as the Owner; New Bill for Synthetic Customer with Synthetic Lime and the "Smoke Crate" template created on the Mac (read from the server), ₹520.50, saved; Owner review showed the line and the crate row; confirming was refused with "This draft is already posted." **Defect found, not fixed:** each device numbers an account's drafts from 1, and the authority (core `posting.rs` `DraftAlreadyPosted`, SQL `post_sale` `draft_already_posted`, ALM02) treats a draft number as unique for the whole shop, so the Mac's Draft #1 blocks the tablet's Draft #1 of the same Owner. Request IDs already carry the device (`<account>:<device>-<n>`); draft IDs do not. A fresh bill (Draft #2) was then built, but the emulator fell 2–4 minutes behind its input and ended in "System UI isn't responding", so posting Draft #2, the file picker, dry run, import, quarantine resolution and the force-stop/relaunch check are **NOT RUN on Android**. `adb exec-out screencap` captures in `target/android-batch9/` (01 Manager, 02 Owner, 03 the ANR). `adb emu kill`.
- Also in this step: `milestone_d_replay` reads the frozen HTML when it runs (`ALM_FROZEN_HTML`, else `ALM_Business_Manager.html` at the repository root; it fails with a clear message without it) instead of `include_str!` of an absolute path, so every target compiles on a machine without the file (Windows CI builds and lints it; it runs only where the file is). The Windows workflow sets `ALM_SKIP_PERF` (the scale baselines are the development Mac's). Workspace at the step 8 commit: 862 passed, 0 failed, 3 ignored plus one timing-only failure (`a_shop_sized…`: "generate 630 ms is over 5x the recorded 62 ms" while the Mac ran at load average 13–33 from other work); the `scale` binary rerun alone passed 4/4.
- The disk filled during this step (`target/debug/incremental` was cleared to recover about 21 GB); the Docker CLI stopped answering after that while the containers kept serving.

**Round summary.**

- **Commits:** mixed bills `6151b5d`; legacy import integrity `0b17687`, `9c790f8`, `d14a2f1`; real accounts `53540a8`, `c6f6209`, `974046f`; file picker `c511dff`; scale `f93dc1d`; role default-deny `77b08db`; release builds `18526da`; smokes and their fixes `bb87657`; this section (results only).
- **Tests:** workspace 833/0/3 at the start of the round (`dce16b0`), 863/0/3 at `f93dc1d`, `77b08db` and `18526da`; at `bb87657` 863 with the one timing-only failure noted above. JS glue 12/12 (`c511dff`). Opt-in suites on a default postgres:17 as listed under steps 5 and 6.
- **Platforms run:** macOS (Rust, release `.app`/`.dmg`, release-app smoke), Android 15 tablet AVD (release APK build, partial smoke), disposable `postgres:17` + pgTAP, `postgrest/postgrest`, `supabase/gotrue` v2.198.0 on 127.0.0.1, Windows through GitHub Actions (result below).
- **SQL vs core:** no difference in results found this round: the step 1–4 commits report their conformance and differential runs unchanged or extended without a difference, and step 5's SQL changes kept the conformance (37/37) and differential (11/11) suites green. SQL-only defects fixed: the advisory-lock blow-up (53200) and `import_legacy`'s cached generic plan (both step 5).
- **Performance (debug, 20,000 bills):** see the step 5 table: parse 1.9 s, plan 3.2 s, import 7.1 s (LocalAuthority) / 4.9–5.4 s (Postgres), reconciliation 1.4 s, full pull 2.2 s / 2.4 s after the import and 4.3 s (local) / 6.2–8.1 s (REST) with 20,000 bills, render Sales 3.0 s, Customers 2.4 s, Stock 2.4 s, Dashboard 5.5 s; 20,000 bills through PostgREST 52–57 s.
- **Build artifacts:** `ALM Trial.app` 22.64 MiB; `ALM Trial_0.1.0_aarch64.dmg` 7,699,629 bytes; `app-universal-release-unsigned.apk` 26,291,374 bytes (26,291,446 after the sign-in fix), debug-signed copy 26,352,873 bytes; Windows: see below.
- **Changed test expectations:** `6151b5d` (requested: mixed bills) removed the sole-crate checks (`CrateRowAlreadyPresent`, `CrateTemplateError::DraftHasRows`, single `crate_row()` getters) from the draft and app tests in favour of several crate rows beside item lines. `974046f` (requested: real accounts) changed the device REST test from a pasted development token (outcome unknown offline) to the sign-in screen (no token kept, sign-in URL required, nothing sent while signed out). This session changed no expectation; it added assertions (sign-in navigation template), raised `bounded_locks` from 5,000 to 20,000 commands (5,000 never reached the lock limit, so it could not catch the regression) and fixed two test harnesses (REST scale test resets after itself; `verify_legacy_import` truncates `legacy_resolutions`).
- **OPEN-013 still open:** bill image canvas layout and slanted italic; Latest-balance-only archive regeneration; product delete refused on posted bills; the HTML's `sync` and `clear` log entries; Clear All and the hosted sync / Google Sheets / folder cards inert; a Manager's customer picker comes from the device directory. Closed this round: mixed bills (`6151b5d`), legacy file picker (`c511dff`).
- **New OPEN-004 questions (implemented conservatively, not decided):** may development tokens without a GoTrue user ever carry a role outside tests (now denied unless `alm.allow_claim_roles` is on); who may resolve quarantined legacy records and on what evidence (Owner only); may a Manager see crate templates read from the server (Manager New Bill still has no crate control); should signing out remove the account's posted rows from a shared device (it does, keeping its drafts and queued actions); draft numbers: should drafts be numbered per device like request IDs (defect found in the Android smoke; until decided, two devices of one account cannot both post their Draft #1).
- **NOT RUN:** Supabase CLI stack; hosted Supabase (REST and auth); secure credential storage (tokens stay in memory, sign in after each launch); real WhatsApp handoff; real legacy data or protected copies (OPEN-002); the frozen HTML runtime (OPEN-008); on Android the posting, file picker, dry run, import, quarantine resolution and relaunch (emulator stalled); the Windows app on a real PC (CI builds the installer only).

**Windows CI (step 7 loop).** Run `45640534637` (for `bb87657`): format and target listing passed; `alm-app` tests 75 passed, 4 failed, all in `backup_restore` with "Access is denied. (os error 5)" (`batch3.rs:130`, `batch4.rs:125`, `screen_tests.rs:1093`, `screen_tests.rs:1655`, the last being the file picker's copy-in followed by a restore). **A real Windows-only restore bug found by CI:** before renaming the staged `shop.json.restoring` over `shop.json`, restore flushed it through a handle opened read-only (`File::open(..).sync_all()`); Windows' `FlushFileBuffers` needs write access and refuses, so every restore failed on Windows (macOS and Android allow it). Fix: the staged file is flushed through a write handle that is closed before the single rename (`backup.rs`); the two other stage-and-rename writers (`alm-store` archive `replace` and device preferences) now also close their handle before renaming. No SQLite file is replaced or deleted by a restore (the projection is cleared row by row), so no connection had to be closed. The workflow now runs tests with `--no-fail-fast` so one failing binary no longer hides the others.

Run `45664837101` (for `e24bc64`): the restore tests passed on Windows; the next failure was `alm-core` `golden_display_list_for_the_fixture_bill` because the runner's checkout turned `bill_image_golden.txt` into CRLF. `e1f2665` adds `phase2-local/.gitattributes` (`* text=auto eol=lf`; every indexed text file was already LF, so no content changed). **Run `45666781143` (for `e1f2665`): success** — fmt, tests 853 passed / 0 failed / 3 ignored (`milestone_d_replay` excluded: no frozen HTML on the runner), clippy `-D warnings` on every target, NSIS build; artifact `alm-app-windows-installer` holding `ALM Trial_0.1.0_x64-setup.exe`, 5,476,921 bytes (artifact 5,459,414 bytes). The installer was not launched on a PC.

**Clean-worktree check:** `git worktree add` at `e24bc64` (last code commit; `e1f2665` adds only `.gitattributes`): fmt clean, clippy `-D warnings` clean, full workspace tests **863 passed, 0 failed, 3 ignored**, with `ALM_FROZEN_HTML` set (built into the existing target directory to save disk). Final commits of the round: `f93dc1d`, `77b08db`, `18526da`, `bb87657`, `e24bc64`, `e1f2665` and this one (results only). All test containers and the networks were removed (Docker Desktop was restarted with the owner's approval after it hung on the full disk).

## Shop-wide draft identity, secure credential storage, incremental pull and the finished Android smoke

Development evidence only, synthetic data. Postgres, PostgREST and GoTrue ran only in disposable local containers on 127.0.0.1 (`postgres:17` with pgTAP from the distribution's package, `postgrest/postgrest`, `supabase/gotrue` v2.198.0), with a JWT secret and passwords generated per run outside the repository and removed afterwards. Manager stays provisional-only; no cost, buy rate, FIFO value or margin reaches a Manager.

**Step 1. Draft identity across devices (a real defect found by the last Android smoke).** Each device numbered an account's drafts from 1, while the authority treats a draft ID as unique for the whole shop (core `DraftAlreadyPosted`, SQL `post_sale` `draft_already_posted`, ALM02), so the Mac's posted Draft #1 made the tablet's first confirmation fail with "This draft is already posted." Drafts now get a shop-wide identity the way request IDs did: `<account>:<device>-<n>` (origin from `alm_sync::request_prefix`, the device's local number `n`); the invoice number is still issued only by the authority at posting.

- Core: `DraftId` is a `Copy` origin (`<account>:<device>`, at most 43 bytes) plus the local number; `DraftId::new(n)` is the earlier origin-less form, still read and written as the bare number, so journals, outbox entries, pending snapshots and posted rows from earlier builds stay readable. Text `<origin>-<n>` (`DraftId::parse`, canonical, no leading zeros, at most 64 bytes). The catalog's FIFO allocations, frozen sale costs and per-line unit costs, the projection rows (`ProjectedSale.draft_id`, `sale_costs`, `sales_unsupported`) and the book rows (`BookSale.draft`) are keyed by the whole ID instead of its number. The core's own replay key for a posted draft (`RequestId::for_draft`) is the whole draft ID too: keyed by the number, a second device's draft 1 would have replayed or conflicted with the first device's.
- alm-store: a draft file is one account on one install, so drafts stay keyed by their local number (no schema change; the exact-schema privacy pins are unchanged) and are saved and reopened under the ID the app gives them; `draft_ids()` lists them. The projection file stores draft IDs as text (`projected_sales`, `projected_notes`, `owner_sale_costs` with a position); a file with the earlier numeric columns is recreated and rebuilt from the authority on the next pull.
- App: New Bill mints `DraftId::scoped(<origin>, max local number + 1)`; the saved-draft list, Sales buttons, estimate, bill image and edit form carry the full ID (`IpcDraft`); the form still shows `Draft #n`. Drafts saved before this build become this device's drafts (they were never posted: posting sends the outbox's stored intent). LocalAuthority and the wire carry the whole ID.
- SQL: `draft_id` was already text. Migration `20261129000000_draft_identity` bounds it like a request ID (1–64 bytes of `[A-Za-z0-9_:-]`, trigger `sales_draft_id_shape`, ALM05 `invalid_terms: draft id`, nothing written); the exact `<origin>-<n>` form is the core's (the committed pgTAP suite posts free-form IDs such as `p1`). Its helpers are revoked from clients (pgTAP `authority_commands` test 325 caught the default execute grant on the first run).
- Tests: core `draft_ids_carry_their_origin_and_read_back_from_text`; store `a_device_draft_is_kept_by_its_local_number_and_reopens_under_its_device_id`, `a_projection_file_with_numeric_draft_ids_is_rebuilt_with_device_draft_ids`; conformance `two_devices_first_draft` (Local, Postgres, REST: both devices' draft 1 and the earlier bare draft 1 post with three invoices, a re-post is already posted, cancelling device B's bill leaves the others); REST `two_devices_of_one_account_post_at_the_same_time` now posts each device's draft 1 from two threads at once; differential `two_devices_first_drafts` (posts, re-post, cancel/restore, edit; no SQL-vs-core difference); REST end to end: device B's first draft posts beside device A's bill #1 under a new invoice; pgTAP `draft_identity` (12).
- Results: workspace **870 passed, 0 failed, 3 ignored**; pgTAP 326 + 2 + 7 + 12 + 8 + 17 + 6; conformance Postgres 38/38, REST 42/42; differential 12/12; `postgres_authority` 2/2, `postgres_replay` 4/4; REST end to end 1/1.
- Changed test expectations (forced by this change): app tests that address the bill the app made now use this install's draft ID (`Trial::local_draft(1)`) where they used `DraftId::new(1)`: `restart_tests` (`data-action="sale_edit_open" data-id="1"` → the device ID; outbox `cratesale draft=1 ` → `cratesale draft=<origin>-1 `; the edit form's `id` "1" → the device ID), `bill_entry::batch1`, `batch1_edit`, `bill_entry::tests`; REST two-device test drafts 171/172 → each device's draft 1. Other test edits only wrap numbers as `DraftId::new(n)` (same values).
- Build note: `target/debug/deps` held 1.34 million stale files (133.6 GiB) from earlier builds, which made every exec and proc-macro load take 50 s to minutes; `cargo clean --profile dev` (release and the dated evidence folders kept) brought a full test build back to about two minutes.

**Step 2. Secure credential storage.** New dependency `keyring = "=3.6.3"` (the latest 3.x; one fetch; workspace pin with `default-features = false, features = ["apple-native", "windows-native"]`; alm-app depends on it only for `cfg(any(target_os = "macos", target_os = "windows"))`). `Cargo.lock` gained `keyring`, `security-framework`/`-sys`, `core-foundation` and the `windows-sys` 0.60 / `windows-targets` 0.53 family; no secret-service, D-Bus or zbus crate.

- Only the refresh token is kept, never the password; access tokens stay in memory. Key: service `in.alm.trial` (the app ID) + account (the GoTrue user ID). macOS: Keychain generic password; Windows: Credential Manager; Android: `SecretsPlugin` (Kotlin, in MainActivity's package, called from Rust through Tauri's mobile-plugin bridge, so the token never passes through the WebView or its JS): an AES-256-GCM key generated in and held by the Android Keystore encrypts the token, stored as IV + ciphertext in `filesDir/credentials/<hex account>.bin`. Other platforms and tests: memory only. A non-secret marker `signed-in-account.txt` names whose token to resume.
- Launch: with a REST setting and a stored token the app resumes silently (`GoTrueSession::resume`, a refresh grant; the rotated refresh token replaces the stored one, and every later rotation is written back). A refused token (signed out elsewhere, revoked, used up) or a token for another user is deleted and the sign-in screen shows "Your session ended: sign in again."; with no answer the token is kept for the next launch and the sign-in screen shows. Sign-out, a session the service ends, a change of REST setting, and a revocation or downgrade seen on a pull delete the stored token and the marker (after a downgrade the session continues in memory as Manager but later rotations are not written back).
- Tests: `credentials::platform_tests::the_platform_store_saves_loads_replaces_and_deletes_a_refresh_token` against the real macOS Keychain (test service `in.alm.trial.test`; runs on the Windows runner against Credential Manager too); against a stand-in GoTrue on 127.0.0.1 (synthetic unsigned tokens): `a_relaunch_signs_in_silently_with_the_stored_refresh_token_and_sign_out_deletes_it`, `a_revoked_refresh_token_leads_to_the_sign_in_screen_and_is_deleted`, `a_token_without_a_role_and_a_stale_marker_leave_nothing_stored`, `a_revocation_or_downgrade_seen_by_the_device_deletes_the_stored_token`; opt-in `gotrue_session::a_session_resumes_from_its_refresh_token_until_it_is_signed_out` (real GoTrue, run in step 4). Workspace **876 passed, 0 failed, 3 ignored**. No expectation changed.

**Step 3. Incremental pull.** Built on the JSON rows both authorities already send, one rule in two implementations (`alm_sync::delta` for LocalAuthority and the device; migration `20261129010000_incremental_pull` for SQL):

- Every array of rows at the top of the pulled rows, of `owner` and of `owner.book` is a tracked list; a row is named by a 64-bit content hash (SHA-256 of its JSON text in the core, md5 of its jsonb text in SQL; the device only stores the authority's names). Per role the authority records, as of the revision a pull saw, when each (list, row) was first seen and when it went, and when each list last changed; history older than `keep` revisions (default 10,000; `alm_private.projection_log.keep`, `LocalAuthority::keep_changes`) is dropped.
- `pull(role, checkpoint)`: a checkpoint inside the kept history, for the role the device holds, gets `{"full": false, "delta": {"base", "rows", "added", "removed"}}`: each tracked list as `{"$same": true}` (unchanged since the checkpoint) or `{"$rows": [names in order]}`, the rows first seen after the checkpoint (`added`), and the rows that went (`removed`, tombstones by list); untracked values (settings, stock value, notes) travel in full. No checkpoint, an older checkpoint or another role's checkpoint get the full rows plus every row's name (`row_hashes`). Nothing new: no rows. SQL: new `public.pull_changes(p_checkpoint, p_role)` (security definer, serialised per role by an advisory lock; tracking tables in `alm_private`); `pull_projection` is unchanged; the REST client and the Postgres test harness now pull only through `pull_changes`, and the REST client no longer re-reads the full book after every change.
- Device: alm-store keeps the rows as received (`projection_raw_skeleton`, `projection_raw_rows`, created on older files too) and `apply_with_rows` writes the typed rows, the raw rows (all of them on a full batch, only the changed lists otherwise) and the checkpoint in one transaction. The app merges changes into what it holds (`delta::device_view`), decodes the snapshot through the one decoder, and rebuilds from a full pull when the changes do not fit (a row it never received, no rows held, malformed). A plain snapshot apply drops the raw rows, so the next pull is full. A Manager file refuses `owner` lists.
- Found on the way: the projection purge (revocation) ran `VACUUM` after its WAL checkpoint, so in WAL mode the purged rows' pages could remain in the main file; it now checkpoints again after the `VACUUM` (`device_tests::a_revocation_seen_on_pull_purges_the_account_and_blocks_every_command` caught it once the raw rows existed).
- Tests: unit `delta::tests::deltas_rebuild_the_full_rows_and_name_what_went`; LocalAuthority `pulls_from_a_checkpoint_carry_only_the_changes` (changes only after each bill, rebuilt rows equal a full pull, nothing new = no rows, older than the kept history = full, another role = full, Manager changes hold no Owner rows or costs); differential: after every scripted step of all 12 scenarios, an Owner and a Manager device of each authority pull from their checkpoint, rebuild, and must equal a full pull (each Owner device takes changes-only pulls; Manager changes are checked for `owner`, cost, buy, margin, FIFO and lot fields): 12/12, no SQL-vs-core difference; pgTAP `incremental_pull` (12); conformance Postgres 38/38, REST 42/42, `postgres_authority` 2/2, `postgres_replay` 4/4 through `pull_changes`.
- Scale (REST, 20,000 bills, debug build, development Mac under load): full pull **20,903,713 bytes** in 17,490 ms (the first pull also records the change history for ~10^5 rows; 7,070 ms recorded before); one more bill, then the pull from the checkpoint: **1,585,222 bytes** (13x smaller; 28 rows added, the rest is the ordered names of the changed lists) in 10,281 ms; the device rebuilds in 1,520 ms and equals a full pull. The authority still builds the whole projection to compare it, so server time per pull is not reduced; only transfer and the device's write are. A Manager's pull from its checkpoint after that bill holds no costs. Posting the 20,000 bills took 115,210 ms on this run (60,859 recorded; the Mac was under heavy load). New baselines: `pull changes after one bill rest` 10,281 ms, `apply changes on the device` 1,520 ms.
- Workspace **878 passed, 0 failed, 3 ignored**. No expectation changed; three struct literals gained `rows: None`.

**Step 4. Smokes.** Disposable stack on 127.0.0.1: `postgres:17` (bootstrap, all migrations, `gotrue.sql`), `postgrest/postgrest`, `supabase/gotrue` v2.198.0 (the auth role's password, the JWT secret and the two synthetic users' password generated for the run and deleted afterwards); synthetic users `owner@alm.test` and `manager@alm.test` created through GoTrue's admin API with `app_metadata.role`; shop seeded by `reset_and_seed_for_the_app`. Opt-in suites on this stack: `gotrue_session` 3/3 (with `resume`), app `people_sign_in…` 1/1.

- **Android** (release APK, `cargo tauri android build --apk --target aarch64 -- --locked --offline`, built from scratch, 26,643,462 bytes unsigned; debug-signed outside the repository, 26,709,225 bytes; AVD `alm-trial` Android 15 tablet, cold `-gpu host -no-snapshot`, windowed, no System UI stall, `adb reverse` 3000 and 9999): signed in as the Manager (Sales: "Only the Owner can open Sales"), signed out, signed in as the Owner; Crates: "Smoke Crate" saved through the REST authority (₹400; my keystrokes made its contents 21 Synthetic Lime); **device A** New Bill Draft #1, Synthetic Customer, Synthetic Lime + a Smoke Crate row (₹520.50), saved, Owner review, "Bill #1 confirmed by the REST authority"; server draft `a192030d-…:dev-59190835-1`. **Device B**: a second Android user could not run the app (the page loaded before the app's state; see the fix below; that user's display then stayed black and memory was too tight for a second emulator: swap 14.7 of 16 GB used), so device B is the same emulator after `pm clear` (a new app data folder and device ID): REST settings entered, signed in as the same Owner, New Bill **Draft #1** again, Synthetic Market, Synthetic Soda + Smoke Crate (₹462.50), saved, confirmed: **"Bill #2 confirmed by the REST authority"**, server draft `a192030d-…:dev-36eb8f35aeb30c4e-1` (the defect from the last smoke is gone; the two devices ran one after the other, the simultaneous case is the REST test of step 1). Settings > "📂 Choose a legacy file…" opened the system picker; `rehearsal-a.json` (synthetic, pushed to Downloads) picked, copied in as `picked-legacy-1.json`; dry run: 36 to import, 4 quarantined, 17 differences explained by quarantine, 2 unexplained (live numbering, as before); "Import into the authority… / Confirm import of this file": manifest 1, 36 records, 4 quarantined; `stock_log adj_2` resolved "Keep excluded" with a reason ("Recorded: stock_log adj_2 kept excluded."); the server holds 36 legacy records, 1 manifest, 1 resolution. Force-stop and relaunch: signed in **without a password** (GoTrue logged a `refresh_token` grant, status 200; the stored token came from the Keystore-backed `SecretsPlugin`), Sales lists #2 (Synthetic Market, `2 items · 22 pkt`) and #1 (Synthetic Customer) at checkpoint 5, and device A's bill #1 opens for editing on device B. Captures `adb exec-out screencap` in `target/android-batch10/` (00–32). `adb emu kill`; the second Android user was removed.
- **Found and fixed by the Android smoke:** (1) after step 2 the launch did the silent sign-in (network) inside the setup hook; on Android the page can call `start` before the app's state is managed, so the first relaunch showed "state not managed for field `state` on command `start`" although the sign-in had succeeded (the second Android user's slow first start hit the same race without any network). The silent sign-in now runs on the first `start` (`Trial::resume_pending`), the setup hook only opens the device's files, and the glue retries `start` while the state is not there yet (up to 120 × 250 ms; JS glue test 13/13); a failing `Trial::open` is printed to the log. (2) The sign-in screen still said "You sign in again after each launch"; it now says the device keeps you signed in until you sign out.
- Observed, not changed: Owner review lists the item line as "Product 1" (the bill and Sales show "Synthetic Lime") in REST mode; recorded for OPEN-013.
- **macOS: NOT RUN** — the login session was locked (`CGSSessionScreenIsLocked` true), so the release `.app` was not driven; the Keychain store/load/delete test ran in the workspace suite.
- Workspace after the fixes **878 passed, 0 failed, 3 ignored**. All three containers removed.

**Round summary.**

- **Commits:** draft identity `c3a6b42`; secure credential storage `e7e2498`; incremental pull `393f4cd`; Android smoke and its fixes `82955fd`; this summary (results only).
- **Tests:** workspace 863/0/3 at the start (`7d40128`); 870/0/3 at `c3a6b42`; 876/0/3 at `e7e2498`; 878/0/3 at `393f4cd` and `82955fd`. JS glue 12/12 → 13/13. Opt-in on disposable containers: pgTAP 326 + 2 + 7 + 12 + 8 + 12 + 17 + 6 (two new files: `draft_identity`, `incremental_pull`); conformance Postgres 38/38 and REST 42/42; differential 12/12 (incremental = full after every step, both authorities, both roles); `postgres_authority` 2/2; `postgres_replay` 4/4; `gotrue_session` 3/3; REST end to end 1/1 and `people_sign_in…` 1/1; scale REST 20,000 bills 1/1.
- **Clean-worktree check:** `git worktree add` at `82955fd` (last code commit; this one adds only text), separate target directory, `ALM_FROZEN_HTML` set: fmt clean, clippy `-D warnings` clean, **878 passed, 0 failed, 3 ignored**; worktree and target directory removed.
- **Platforms run:** macOS (Rust, debug; Keychain test), Android 15 tablet AVD (release APK, smoke), `postgres:17` + pgTAP, `postgrest/postgrest`, `supabase/gotrue` v2.198.0 on 127.0.0.1, Windows through GitHub Actions (result below).
- **SQL vs core:** no difference in results found by the differential suite this round (12/12 including `two_devices_first_drafts` and the incremental checks). SQL-only items: the default execute grant on the new private helpers (caught by pgTAP `authority_commands` 325, revoked in the migration); draft IDs are bounded in SQL by length and characters only, the `<origin>-<n>` form being the core's.
- **Full vs incremental pull (20,000 bills, REST, debug):** full 20,903,713 bytes in 17,490 ms; changes after one more bill 1,585,222 bytes in 10,281 ms (28 rows added); device rebuild 1,520 ms; server time per pull not reduced (it still builds the full projection to compare).
- **Changed test expectations (forced by requested changes):** step 1 only, listed there (app tests address their own draft as `<origin>-1`; REST two-device test posts each device's draft 1). Steps 2–4 changed none; added tests and type wrapping only.
- **Defects found this round:** the cross-device draft collision (last smoke; fixed in step 1); the projection purge leaving vacuumed pages in the WAL (step 3); the Android launch race between the setup hook and the page's `start` (step 4); stale sign-in copy (step 4). Build note: 1.34 million stale files in `target/debug/deps` made every exec slow until `cargo clean --profile dev`.
- **OPEN-013 still open:** bill image canvas layout and slanted italic; Latest-balance-only archive regeneration; product delete refused on posted bills; the HTML's `sync` and `clear` log entries; Clear All and the hosted sync / Google Sheets / folder cards inert; a Manager's customer picker comes from the device directory; added: Owner review names an item line "Product 1" in REST mode (Sales and the bill show the product name).
- **New OPEN-004 questions (implemented conservatively, not decided):** may a refresh token stay on a shared device at all (kept until sign-out, revocation or downgrade; deleted on any of them); should a downgrade end the session instead of continuing as Manager in memory (it continues; the stored token is deleted); may a Manager pull row names (hashes) of lists it cannot see (no: Manager pulls carry only the Manager's lists); how long the authority keeps change history (10,000 revisions; older checkpoints get a full pull); should drafts saved before this build keep a bare number (they become this device's drafts; a bare-numbered draft already queued in an outbox is still sent as it was); is a 64-bit content name per row acceptable (a collision inside one list would leave a stale row on a device until its next full pull).
- **NOT RUN:** Supabase CLI stack; hosted Supabase (REST and auth); real WhatsApp handoff; real legacy data or protected copies (OPEN-002); the frozen HTML runtime (OPEN-008); the macOS release-app smoke (session locked); two Android devices at the same moment (memory; covered by the concurrent REST test); a second Android user (it did not start, see step 4); the Windows app on a real PC (CI builds the installer only; the Credential Manager test runs headless on the runner).

**Windows CI.** Run `45743648449` (for `09f0eaa`): format, build and clippy passed; `alm-app` tests 82 passed, 2 failed. (1) **A Windows-only sign-out bug found by CI:** signing out deleted the account's projection files while the open store still held one of them, which Windows refuses ("used by another process", os error 32); earlier sign-out tests needed a GoTrue and never ran on Windows, the new offline `credentials_tests` did. Sign-out now purges the open file in place (secure delete, vacuum, WAL checkpoint, as a revocation does) and deletes only the other role's file. (2) `assert_book_view` compared each screen rendered from the book with the simulation's, including the "Posted data as of" line, whose minute turned between the two renders on the slower runner (each render pulls first); it now compares the screens without that line (the only changed comparison of the round besides step 1; no screen content is excluded). Workspace 878/0/3 on the Mac after the fix; the opt-in GoTrue sign-out tests were not rerun after it (containers already removed).
Run `45745175864` (for `7bc6133`): **success** — fmt, tests **868 passed, 0 failed, 3 ignored** (`milestone_d_replay` excluded: no frozen HTML on the runner), including `credentials::platform_tests::the_platform_store_saves_loads_replaces_and_deletes_a_refresh_token` against Windows Credential Manager on the headless runner; clippy `-D warnings` on every target; NSIS build, artifact `alm-app-windows-installer` holding `ALM Trial_0.1.0_x64-setup.exe`, 5,546,060 bytes (artifact 5,528,591 bytes). Not run on Windows: the installed app on a PC, and anything needing a desktop session (the store test is the only credential test that touches the real store).

## OPEN-013 review names, server checks and app builds in CI, Supabase CLI retry and both smokes

Development evidence only, synthetic data. Containers ran only on 127.0.0.1 (`postgres:17` with the distribution's pgTAP, `postgrest/postgrest`, `supabase/gotrue` v2.198.0 from `public.ecr.aws`), with the JWT secret and passwords generated per run (locally in a scratch folder, in CI inside the job) and removed afterwards. Manager stays provisional-only; no cost, buy rate, FIFO value or margin reaches a Manager.

**Step 1 (`ede761b`). OPEN-013: Owner review named an item line "Product 1" in REST mode.** The review screen printed `Product <id>` for every ordinary line on both paths; it now takes the catalog from the projection the device pulled (`stored.snapshot.catalog`, the same rows New Bill and Sales read) and names each line from it, for the local simulation and REST alike (`views/drafts.rs` `ReviewView.catalog`; `render.rs` pulls before rendering the review). A product missing from the pulled catalog still shows `Product <id>`. Tests: `device_tests::owner_review_names_item_lines_from_the_pulled_catalog` (offline: an Owner projection whose catalog renames the product; the review shows the projected name), the review-screen unit test now also checks the names, REST-mode `rest_e2e::owner_review_in_rest_mode_names_item_lines_from_the_pulled_catalog` (opt-in, read-only, against PostgREST) and an assertion in `two_devices_through_rest_see_the_same_posted_rows`. Workspace **880 passed, 0 failed, 3 ignored**. No expectation changed.

**Step 2 (`c8f8432`). Server checks in CI.** New workflow `server checks` (`.github/workflows/server-checks.yml`, ubuntu-latest, every push) runs `phase2-local/scripts/server_checks.sh`: a private Docker network, `postgres:17` + `postgresql-17-pgtap`, the plain-Postgres bootstrap, every migration in name order, `gotrue.sql`, an `authenticator` role for PostgREST, then pgTAP (each `supabase/tests/database` file through psql; fails on `not ok`, `# Looks like` or a plan/pass mismatch), `conformance_postgres`, `differential_postgres`, `postgres_authority`, `postgres_replay`, `rest_authority`, `gotrue_session`, the seed for the app, the app's `two_devices_through_rest_see_the_same_posted_rows` and the REST-mode review test (Owner and Manager tokens of one account minted in the job), a second seed, two GoTrue users through the admin API, and `people_sign_in_with_their_own_accounts_and_the_role_comes_from_the_token` (sign-in, sign-out purge, relaunch; the opt-in sign-out test not rerun after the Windows sign-out fix). Each suite runs single-threaded; `ALM_SKIP_PERF=1`. The script ran green locally first (one fix while writing it: the minted token's JSON needed compact separators for the test's `"sub":"` parser). CI: run `45750988514` **success** on the first push, then `45751556014` and `45752977086` success. Results (same in CI and locally): pgTAP 326 + 2 + 7 + 12 + 8 + 12 + 17 + 6, all passing; conformance Postgres 38/38; differential 12/12; `postgres_authority` 2/2; `postgres_replay` 4/4; REST 42/42; `gotrue_session` 3/3; app REST end to end 1/1; REST-mode review 1/1; GoTrue sign-in/sign-out 1/1. No real failure was found.

**Step 3 (`ca65ba2`, `ad91f4c`). macOS and Android builds in CI.** New workflow `alm-app builds`: **macOS** (macos-latest): workspace tests (`milestone_d_replay` excluded as on Windows: no frozen HTML on the runner; `ALM_SKIP_PERF=1`), `cargo tauri build --bundles app,dmg`, artifact `alm-app-macos` holding `ALM Trial_0.1.0_aarch64.dmg` (7,850,466 bytes) and the zipped `.app` (`alm-app-macos.app.zip`, 7,847,550 bytes; the `.app` is 23,536 KiB), artifact 15,604,705 bytes. **Android** (ubuntu-latest, Temurin 17, `android-actions/setup-android@v3`, NDK 28.2.13676358, platform android-37.0): `cargo tauri android build --apk --target aarch64 -- --locked --offline`, artifact `alm-app-android-apk` holding `app-universal-release-unsigned.apk` (26,641,870 bytes), artifact 9,299,990 bytes. No signing secrets. First run `45751555935`: macOS passed, Android failed inside `setup-android` (its default `tools` package no longer exists); `ad91f4c` installs `platform-tools` only (and uses `setup-java@v5`). Run `45752977185` **success**: macOS tests **871 passed, 0 failed, 3 ignored**, both artifacts uploaded.

**Step 4. Supabase CLI stack: still blocked.** `supabase start` (CLI 3.3.0, Docker 29.7.2) from `/Users/apple/ALM` failed at "Starting database..." with: `failed to create docker container: Error response from daemon: failed to stat parent: stat /var/lib/desktop-containerd/daemon/io.containerd.snapshotter.v1.overlayfs/snapshots/3203/fs: no such file or directory` (the same containerd snapshot error as before). The CLI stopped its own containers; no image or volume was removed. `supabase db reset`, `supabase test db` and the suites against the CLI stack: **NOT RUN**.

**Step 5. Smokes** (stack as in step 2, kept running for the smokes; synthetic users `owner@alm.test` / `manager@alm.test`; shop seeded by `reset_and_seed_for_the_app`).

- **macOS** (session unlocked, AX working): release `ALM Trial.app` built locally (`cargo tauri build --bundles app`, 22.99 MiB), the app's data folder moved aside for the run and restored afterwards. Settings > Development authority (REST) > sign in as the Owner; Crates: "Smoke Crate" (₹400, 1 case of Synthetic Lime); New Bill: Synthetic Customer, Synthetic Lime + Synthetic Soda + Smoke Crate row, saved; **Owner review lists "Synthetic Lime", "Synthetic Soda" and "📦 Crate: Smoke Crate"** (₹120.50 + ₹62.50 + ₹400, Owner total ₹583.00); confirmed: "Bill #1 confirmed by the REST authority". Quit and relaunch: signed in **without a password** (GoTrue `refresh_token` grant, 200; token from the Keychain), Sales lists bill #1 (3 items · 3 pkt, ₹583). Signed out afterwards: the Keychain item is gone. Captures of the window region only in `phase2-local/target/macos-smoke/` (00–32).
- **Android** (one emulator, AVD `alm-trial`, release APK built locally 26,642,870 bytes unsigned, debug-signed outside the repository 26,705,129 bytes, `adb reverse` 3000/9999): REST settings, Owner sign-in, New Bill: Synthetic Market, Synthetic Soda + Smoke Crate row, saved; **Owner review lists "Synthetic Soda" and "📦 Crate: Smoke Crate"** (Owner total ₹462.50); confirmed: "Bill #2 confirmed by the REST authority" with the Mac's bill #1 listed. Force-stop and cold start (`am start -W`, LaunchState COLD): signed in silently (a second `refresh_token` grant, 200), Sales lists #2 and #1. Captures (`adb exec-out screencap`) in `phase2-local/target/android-smoke/`. Emulator killed; all containers and the network removed.
- Observed in the smokes, not changed (recorded for OPEN-013 below): New Bill as Owner shows provisional line rates (Lime ₹118, Soda ₹59) while the total of a bill holding a crate row uses the Owner's rates (₹583.00 instead of the rows' ₹577.00; ₹462.50 on Android); a crate whose component is in **Piece** units cannot be priced on New Bill ("Totals unavailable: InvalidDraft") because the seeded shop holds no piece terms (pack size) for the product, though Crates saves such a template; pressing "+ Add Item" while the item row is empty shows the raw message "invalid args `line` for command `bill_add`: expected an unsigned decimal ID"; on Android the REST URL field auto-capitalises "Http://" and the refusal message is off-screen.

**Round summary.**

- **Commits:** OPEN-013 review names `ede761b`; server checks CI `c8f8432`; macOS/Android builds CI `ca65ba2` and its Android fix `ad91f4c`; this summary (results only). Steps 4 and 5 changed no file.
- **Tests:** workspace 878/0/3 at the start (`87f817d`); **880/0/3** at `ede761b` and after.
- **CI:** Linux `server checks` `45750988514`, `45751556014`, `45752977086`: success. macOS + Android `alm-app builds` `45751555935` failure (setup-android `tools`), `45752977185` success (macOS 871/0/3). Windows `alm-app windows build` `45750517049` (for `ede761b`) and `45750988668` (for `c8f8432`): success, the latter tests **870 passed, 0 failed, 3 ignored**, installer `ALM Trial_0.1.0_x64-setup.exe` 5,547,170 bytes (artifact `alm-app-windows-installer` 5,529,707 bytes); `ca65ba2` and `ad91f4c` change only the builds workflow, outside the Windows path filter.
- **Artifacts:** `alm-app-macos` 15,604,705 bytes (dmg 7,850,466; app zip 7,847,550); `alm-app-android-apk` 9,299,990 bytes (APK 26,641,870 unsigned); `alm-app-windows-installer` 5,529,707 bytes.
- **Clean-worktree check:** `git worktree add` at `ad91f4c` (last commit with code or workflows), separate target directory, `ALM_FROZEN_HTML` set: fmt clean, clippy `-D warnings` clean, **880 passed, 0 failed, 3 ignored**; worktree and target directory removed.
- **Supabase CLI:** blocked by the containerd snapshot error (step 4); nothing removed.
- **Changed test expectations:** none. Step 1 added tests and one assertion; no existing expectation changed.
- **OPEN-013 still open:** bill image canvas layout and slanted italic; Latest-balance-only archive regeneration; product delete refused on posted bills; the HTML's `sync` and `clear` log entries; Clear All and the hosted sync / Google Sheets / folder cards inert; a Manager's customer picker comes from the device directory. Closed: Owner review names item lines in REST mode (step 1, seen on macOS and Android). Added: New Bill (Owner) mixes provisional line rates with an Owner-rate total once a crate row is present; a Piece-unit crate component cannot be priced without the product's piece terms although the template saves; "+ Add Item" on an empty row shows a raw argument error; the Android REST URL field auto-capitalises its first letter.
- **New OPEN-004 questions (not decided):** may the CI job's minted service-role token (admin API, 10 minutes, generated in the job) stand for how Owner accounts are provisioned, or must accounts come from a reviewed admin flow; should a Manager ever see the Owner-priced total on New Bill once crate rows are involved (the Owner sees it now; Manager New Bill prices from its pulled catalog only).
- **NOT RUN:** Supabase CLI stack (`supabase db reset`, `supabase test db`, suites against it); hosted Supabase (REST and auth); real WhatsApp handoff; real legacy data or protected copies (OPEN-002); the frozen HTML runtime (OPEN-008); the Windows app on a real PC (CI builds the installer and runs the tests headless); the Manager role in this round's smokes (covered by the CI GoTrue test); a second Android device at the same time.

## One New Bill pricing result, Piece-unit crates, refusals in words, verbatim fields and a randomized core/SQL check

Development evidence only, synthetic data. Containers ran only on 127.0.0.1 (`postgres:17` with the distribution's pgTAP, `postgrest/postgrest`, `supabase/gotrue` v2.198.0), with the JWT secret and passwords generated per run outside the repository and removed afterwards. Manager stays provisional-only; no cost, buy rate, FIFO value or margin reaches a Manager.

**Step 1 (`ed4aa9f`). New Bill total vs rows (the ₹583 against ₹577 of the last smoke).** Root cause: `views/bill.rs` priced the item rows with the provisional preview (`BillingDirectory::preview`: the directory's provisional rate, Lime ₹118) but, once a crate row was present, took the total from `owner_billing::priced_draft`, which prices every line at the authority's Owner rate (`sale_terms`, Lime ₹120.50) — two pricing results on one screen. The HTML's New Bill shows `lineAmt(li)` on every `lineRow`/`crateRow` and totals `subtotal(items) + totalPkts(items) × loadingRate` over the same rows. Now core `BillingDirectory::new_bill_pricing` (`owner_billing/new_bill.rs`) returns one result — item rows at the provisional rate (or a Manager's pulled catalog), crate rows at their copied rate, packets (lines plus crate component packets), items total, loading and total — and New Bill renders every row amount, Loading and Bill Amount from it (saving a mixed draft validates with it too, so a Manager is no longer refused by the Owner-only `priced_draft`). Owner review still re-prices at the Owner rates (as for item bills). Invariant test `total_invariant_tests`: item, crate and mixed bills with and without loading for the Owner — on New Bill (before and after saving), Owner review, Sales (whole rupees, `moneyR`), the estimate and the bill image (the core display list) the displayed total equals the displayed rows plus displayed charges, in paise and as displayed; the review, posted, estimate and image totals agree; for the Manager New Bill adds up for item and crate drafts and Owner review/estimate/image show no amounts. Workspace **883/0/3**.

**Step 2 (`4c8bfc7`). A crate holding a Piece-unit item could not be priced ("InvalidDraft").** Core took a Piece component's pieces per packet only from the product's checkout terms, and the seeded shop holds none. The HTML's `linePackets` uses `packetQty || 1`; core `component_pack` now falls back to 1 (an unknown product is still refused; the demand must still be whole packets), so LocalAuthority follows. SQL: migration `20261130000000_piece_crate_pack.sql` rewrites the pack lookup in `post_sale_body` and `sell_crate` (the only functions that take a component's pack; edits reuse the packs recorded on the sale) to `coalesce(checkout pack, 1 for a known product)`, failing if the expected text is not found exactly once. `lineUnitCost`'s crate branch needs no port: costs come from the FIFO lots of the whole-packet demands. New conformance case `sell_piece_crate` (local, Postgres and REST), differential scenario `piece_crates_without_pack_terms` (crate sale, mixed bill with loading, edits up and down, cancel/restore), and Piece-crate cases in the app invariant test. Workspace **888/0/3**; server checks green (differential 13/13, conformance 39/39, REST 43/43).

**Step 3 (`b9c1c68`). Raw error text.** "+ Add Item" on an empty row failed in Tauri's argument decoding ("invalid args `line` for command `bill_add`: expected an unsigned decimal ID"); the item and crate IDs are now read as text and parsed in Rust, and an empty or invalid row shows the HTML's toast "Add at least one item with quantity". Audit: 120 `map_err(debug)` sites, the New Bill/review/reports/supplier/GST print notices that printed `{error:?}`, and authority rejections (`Rejected(reason)` carried the core's debug text or SQL's `invalid_terms: …`) all go through `refusals.rs`, which maps every error variant to the HTML's toast wording where it has one ("Pick a customer", "Enter item name", "GSTIN must be exactly 15 characters", "PO not found", "Invalid backup file", "Sync failed — check URL & internet", …) and plain words otherwise ("Only the Owner can do this.", "Not enough stock for this bill.", "The crate's pieces don't make whole packets."); unknown text falls back to "That didn't work — check the entries and try again." Tests: every variant name of the core/sync/store errors (bare, wrapped, quoted, with fields), the empty-row payloads through Tauri's deserializer, and refused commands plus every screen for Owner and Manager contain no type names, `::` or braces. Workspace **891/0/3**.

**Step 4 (`5d5617a`). Android capitalised "Http://".** Every URL, email, password and code field now carries `autocapitalize="off" autocorrect="off" spellcheck="false"` and its type/inputmode: REST and sign-in URLs (`type="url" inputmode="url"`), API key, sign-in email (`type="email" inputmode="email"`) and password; Settings GSTIN, FSSAI (numeric) and the inert hosted URL/key/token fields; GST bill GSTIN, email, state codes, E-Way, HSN (numeric), vehicle and LR numbers. Test `field_attribute_tests` reads the rendered attributes. Workspace **892/0/3**.

**Step 5 (`931b1b8`). Randomized consistency check** (`alm-sync/tests/randomized.rs`, seeded xorshift64*, no new dependency). Per seed 1,000 bills mixing 0–3 item lines, 0–2 crate rows from four templates (Case only; Lime pieces without pack terms; Soda pieces at 2 per packet beside a Lime case; 3 Soda pieces that never make whole packets), loading 0–₹1.00/packet and payments, single crates through `sell_crate`, with edits (quantities and rates), cancels and restores (biased to the last moved bill, since only the latest stock movement can be undone) and receipts; through LocalAuthority always and the dev Postgres authority when `ALM_PG_URL` is set: every step's outcome compared, all effects every 40 steps and at the end; for every bill New Bill pricing adds up, and the receipt, projection row and bill preview equal its rows plus loading. A failure prints the seed and step (`ALM_RANDOM_SEED`, `ALM_RANDOM_BILLS` replay). Seeds and accepted counts (identical core-only and with SQL): `0x5eed0001` 688 posted, 204 edits, 52 cancels, 47 restores, 134 receipts, 1,559 steps; `0xc0ffee` 675 / 184 / 59 / 37 / 152, 1,550 steps; `0xbadcafe` 684 / 167 / 49 / 28 / 179, 1,541 steps — 3,000 bills, 2,047 posted, 4,650 steps, no difference. Added to `scripts/server_checks.sh` (printed with `--nocapture`) and the workflow's prebuild. The first local run with SQL differed only in the activity log's caller label (the harness signs as `diff-device`/`diff-account`); the test now uses the same caller.

**Step 6. Smokes.** macOS: **NOT RUN** — the session was locked (`CGSSessionScreenIsLocked` true). Android (release APK `cargo tauri android build --apk --target aarch64 -- --locked --offline` at `931b1b8`, 26,633,926 bytes unsigned, debug-signed outside the repository 26,696,937 bytes; AVD `alm-trial` headless `-no-window -gpu swiftshader_indirect`; one "System UI isn't responding" at boot, answered Wait; `adb reverse` 3000/9999; local stack as above, shop seeded by `reset_and_seed_for_the_app`, synthetic `owner@alm.test`): "+ Add Item" on the empty row showed "Add at least one item with quantity"; Settings > REST URLs, signed in as the Owner; Crates: "Piece Crate" (3 pc Synthetic Lime, ₹250) saved through the REST authority; New Bill: Synthetic Customer, Synthetic Lime ×1 (₹118.00) + Piece Crate ×2 (₹500.00), Items total ₹618.00 = Bill Amount (no "InvalidDraft"); loading ₹2 → Loading ₹14.00 (7 packets), Bill Amount ₹632.00, saved; Owner review: ₹120.50 + ₹500.00 + Loading ₹14.00 = Owner total ₹634.50; confirmed, "Bill #1 confirmed by the REST authority"; Sales: #1, 2 items · 7 pkt, ₹635 (`moneyR` of ₹634.50), balance ₹615; estimate: ₹120.50 + ₹500.00 = Items Total ₹620.50, + ₹14.00 = ₹634.50; bill image (shared → Print → Save as PDF, pulled): ₹120.5 + ₹500 = ₹620.5, Loading ₹14, Bill Amount ₹634.5, Balance Due ₹614.5. Device captures in `phase2-local/target/android-smoke-r2/`. Emulator killed, the PDF deleted from the device, containers and network removed.

**Round summary.**

- **Commits:** `ed4aa9f` (step 1), `4c8bfc7` (2), `b9c1c68` (3), `5d5617a` (4), `931b1b8` (5); this summary (results only).
- **Tests:** 880/0/3 at the start (`90d1cca`); 883, 888, 891, 892, **893 passed, 0 failed, 3 ignored** at `931b1b8`.
- **CI:** server checks `45760904992`, `45762074889`, `45763236233` (first attempt failed pulling an image: Docker registry "Data limit exceeded"; rerun success), `45763730698`, `45764825139` (randomized with SQL as above): success. alm-app builds `45760904999`, `45762074832`, `45763236215`, `45763730740` (macOS 883/0/3), `45764825145` (macOS 884/0/3; artifacts `alm-app-macos` 15,616,165 bytes, `alm-app-android-apk` 9,313,248 bytes): success. Windows `45760904995`, `45762074833`, `45763236389`, `45763730895` (882/0/3), `45764825218` (883/0/3): success.
- **Clean-worktree check:** `git worktree add` at `931b1b8`, separate target directory, `ALM_FROZEN_HTML` set: fmt clean, clippy `-D warnings` clean, **893 passed, 0 failed, 3 ignored**; worktree and target directory removed.
- **Changed test expectations:** `restart_tests::new_bill_mixes_item_lines_and_crate_rows_and_posts_them_as_one_sale` — New Bill's Bill Amount for 2 Lime + 2 crates is now ₹1,036.00 (the rows shown: 2 × ₹118 + ₹800) instead of ₹1,041.00 (Owner rates under provisional rows), forced by step 1; the posted total stays ₹1,041.00. Two differential comments reworded (no assertion changed). `billing.rs` recognised "below the amount already paid" from the raw `InvalidAmount` text; it now matches the mapped wording (code, not a test).
- **OPEN-013 still open:** bill image canvas layout and slanted italic; Latest-balance-only archive regeneration; product delete refused on posted bills; the HTML's `sync` and `clear` log entries; Clear All and the hosted sync / Google Sheets / folder cards inert; a Manager's customer picker from the device directory. Closed this round: New Bill rows vs total with crate rows; Piece-unit crates on New Bill; raw "+ Add Item" error; Android URL capitalisation (attributes). Added: several crate rows without an item line are refused by core and SQL alike although the app routes them to Owner review (the HTML allows them); Piece components whose pieces don't make whole packets are refused (the HTML counts fractional packets: stock here is whole packets); New Bill (provisional rates, ₹632.00) and Owner review (Owner rates, ₹634.50) still show different totals for the same bill, each adding up; the header keeps "ALM Manager · Synthetic trial · local only" and the footer "Local only" while signed in to the REST authority as the Owner.
- **New OPEN-004 questions (not decided):** may a Manager's New Bill show crate rows' rates (sell prices, never costs) when a shop-wide draft carries them (core now prices them for any role; a Manager still cannot add crates); should a Manager's refusals name the Owner ("Only the Owner can do this.") or stay generic.
- **NOT RUN:** macOS smoke (session locked); the soft keyboard's auto-capitalisation on device (`adb input` bypasses the IME; the attributes are tested in Rust); Manager role and force-stop/relaunch in this round's Android smoke; Supabase CLI stack; hosted Supabase; real WhatsApp handoff; real legacy data (OPEN-002); the frozen HTML runtime (OPEN-008); the Windows app on a real PC.

## Crate-only bills, session header, CI robustness, full-invoice image, archive regeneration, and fractional packets held for an owner decision

Development evidence only, synthetic data. Containers ran only on 127.0.0.1 (`postgres:17`, from Amazon ECR Public's mirror of the official image from step 4 on, with the distribution's pgTAP, plus `postgrest/postgrest` and `supabase/gotrue` v2.198.0). JWT secrets and passwords were generated per run outside the repository and removed afterwards. The Manager stays provisional-only, and no cost, buy rate, FIFO value or margin reaches a Manager.

**Step 1 (`50ca625`). A bill of several crate rows and no item line.** Core `sale_terms` prices crate rows on their own when every row carries the name and rate copied onto it, as New Bill's rows do. An unpriced crate row on its own is still a `sell_crate` checkout, so the alm-store guard `crate_requires_exact_current_authority_approval` is unchanged. LocalAuthority follows the core. In SQL, migration `20261201000000_crate_only_bills.sql` changes one check in `post_sale_body` from "lines not empty" to "crate rows not empty", and the migration fails unless that text is found exactly once. A bill with neither lines nor crates is still refused. Added:
- a core test (two rows, 6 packets, ₹1.00 loading, ₹906.00);
- conformance case `crate_only_bill` (local, Postgres and REST: post, Manager denied, shortage refused, edit, cancel, restore);
- differential scenario `crate_only_bills` (two and three rows, with and without loading, a shortage, edits up and down, a refused edit below the amount paid, cancel and restore);
- two app invariant cases through Owner review;
- a `crate_only` count in the randomized check.

Workspace **898/0/3**. Server checks green: differential 14/14, conformance 40/40, REST 44/44.

**Step 3 (`d703cd2`). Session header.** Every screen renders a `screen-session` template:
- the account line is the signed-in email (or the synthetic account) with its role, or "Not signed in";
- the authority line is "REST · <host[:port]>" of the REST URL (scheme, user, path and query stripped), or "Built-in simulation".

The page copies these texts into the sidebar. `index.html` no longer says "local only". Tests cover the simulation for the Owner and the Manager on four screens, `session_header` for REST URLs (including escaping), and the REST end-to-end test for signed out, the Manager and the Owner. Workspace **899/0/3**.

**Step 4 (`be227b4`). CI robustness.**
- **(a) False positive in pgTAP `authority_commands` test 314.** The test searched the whole Manager pull as text for digit strings such as `3600`. The pull's clock (`as_of_ms`) sometimes contained one, which caused the ~0.5% chance failure. The test now walks every key at every level and every value except `as_of_ms`. It refuses cost, buy-rate, FIFO, margin, profit, quote and stock keys and words, and the fixture's Owner-only amounts. It is still one assertion, 326/326. I checked by hand that it catches a `unit_cost` key, `7000` inside an array and `3600` in `checkpoint`, and ignores `3600` in `as_of_ms`.
- **(b) Image pulls.** `server_checks.sh` now pulls `public.ecr.aws/docker/library/postgres:17`, the same tag from the official image's mirror. It pulls every image first and retries once after 60 s. PostgREST has no official mirror there.

**Step 5b (`ca7f8aa`). Archive regeneration beyond the Latest balance.** A backup now copies each bill's "as on bill date" previous balance and its date. The value is taken from the live `bill_preview` and copied, not recalculated. `ReadModel::archived_estimate` regenerates any archived bill, item and crate lines, in either balance mode, as `invBalanceMode` does after the HTML restores its DB:
- Latest: the archived closing balance;
- as on bill date (and Latest for a bill without a customer ledger): the previous balance plus the bill's own due, with the Prev Balance row.

Archives written before this change can regenerate the Latest balance only. Test: an item bill and then, after a receipt, a crate-and-item bill, in both modes; both images are byte for byte equal to the live ones after a restore on a fresh device. Workspace **900/0/3**.

**Step 5a (`a91741c`). Full-invoice bill image.** Core `invoice_image_layout` ports `invoiceHTML(s, simple)`, as `htmlToPNG` draws it at 760 CSS px and ×2, as a second display list beside the canvas layout. It covers:
- the letter-spaced ESTIMATE heading, the CANCELLED badge and the Bill To block with mobile and address;
- the items table (collapsed borders, auto column widths; the simple variant has 7 right-aligned columns, the full one adds Pcs/Pkt);
- crate rows with their contents ("2cs X + 3pc Y") and the Items Total band;
- the totals table: Loading/Delivery with "N pkt × ₹rate/pkt", Prev Balance as on date, Paid, and Balance Due or Total Due as on today with the live note;
- the dashed "You saved" box and the footer.

The italic is slanted as before, using a synthetic skew because the bundled Noto Sans has no italic face. The shared bill image, both live and regenerated from an archive, is now the simple invoice: that is what `waInvoice` shares, and the canvas remains its fallback. A new `RoundRect` op draws rounded borders. The loading rate and crate piece units are taken from the posted bill and copied into the archive. Workspace **902/0/3**.

**Step 2: fractional packets are not implemented and need an owner decision first.** Crate pieces that don't make whole packets are still refused by core and SQL alike, with the same tests as before. Four things in the HTML can't be ported exactly into this app's integer model without changing displayed numbers or without a data-model choice the owner should make:

1. **Totals in fractions of a paisa.** `saveBill` stores `loading = totalPkts × loadingRate` and `total = sub + load` as floats, and balances are `Math.round` over those floats. Example: Synthetic Soda with packetQty 3, a crate of "1 pc Soda" at ₹50, loading ₹1.49/pkt.
   - HTML: `linePackets` = 1/3 packet, load = ₹0.49666…, total ₹50.49666…, displayed ₹50.5 (fmtN).
   - In paise the total must be ₹50.50; per bill the display is the same.
   - After three such unpaid bills, the HTML shows the customer's balance as `Math.round(151.49) = ₹151`, while paise rounding gives `₹151.50 → ₹152`. That difference would show on Customers, Counter, the ledger and the bill's Balance Due.
   - The owner needs to choose: round the loading per bill to the paisa (displays ₹152), or keep exact fractions (a rational money type in the authority and in SQL).
2. **The pack size is applied retroactively.** The HTML saves crate components without `packetQty`, so `linePackets` divides by the product's current packetQty every time. Example: a bill of 3 pc of a product with packetQty 6 takes 0.5 packet. If the product is later edited to packetQty 12, that old bill becomes 0.25 packet, and on-hand changes retroactively from 9.5 to 9.75 ("9 + 9pc" instead of "9 + 3pc"). This app freezes packs per sale (`crate_packs`), which is already a departure. Owner decision: keep frozen packs, or follow the HTML's retroactive recalculation.
3. **Stock display.** The HTML shows fractional on-hand as `stockLabel` "9 + 3pc", shows `fmtN` packets ("0.33 pkt") in Sales and Reports, and shows a raw float on New Bill ("Items total (7.333333333333333 pkt)", L3909). Holding this exactly needs per-product opened-packet state in core and SQL: stock, FIFO lots, cancel/restore, in-place edits, physical counts, and every packet report (Stock, Reorder, Order Planner, Dashboard, monthly and daily movement, dated register, dead stock).
   - The smallest exact representation I found keeps integer packets plus "pieces taken from the first remaining packet". Under the latest-movement rule for cancel and restore, nothing beyond each sale's allocations needs storing.
   - It is still a schema change across core, SQL and projections, and it should not be built before decisions 1 and 2.
4. **FIFO cost.** For 0.5 packet from a ₹30 lot, `fifoCostOf` gives ₹15 and `costAtSale` rounds per crate to two decimals. This is Owner-only, but it changes margins whenever a fraction spans two lots.

Recorded as OPEN-004/OPEN-013 questions below. No test expectation changed for step 2.

**Step 6. Smokes.**
- **macOS: NOT RUN.** The session was locked (`CGSSessionScreenIsLocked` true).
- **Android: run.** Setup:
  - release APK built with `cargo tauri android build --apk --target aarch64 -- --locked --offline` at `a91741c`: 26,683,350 bytes unsigned, debug-signed outside the repository at 26,746,089 bytes;
  - AVD `alm-trial` running headless; "System UI isn't responding" at boot, answered Wait;
  - local stack as above with the shop seeded by `reset_and_seed_for_the_app`, synthetic `owner@alm.test` and `manager@alm.test`, and `adb reverse` for ports 3000 and 9999.

  What happened:
  - **Header.** Built-in simulation as the Owner: "trial · Owner" / "Built-in simulation". After Settings › REST: "Not signed in" / "REST · 127.0.0.1:3000". Signed in as the Owner: "owner@alm.test · Owner". Signed in as the Manager: "manager@alm.test · Manager".
  - **Crates.** Saved "Lime Case" (1cs, ₹200), "Soda Case" (1cs, ₹90) and "Soda Pieces" (3pc, ₹50).
  - **Crate-only bill with two crates.** New Bill for Synthetic Customer with Lime Case ×1 and Soda Case ×1 and no item line: ₹290.00, saved. Owner review showed both crate rows and Owner total ₹290.00. Confirmed with ₹20 paid: "Bill #1 confirmed by the REST authority". Sales showed #1, "2 items · 2 pkt", ₹290, balance ₹270.
  - **Full-invoice image.** Image › share › Print preview showed the full invoice: both crate rows with contents, Items Total 2 / ₹290, Loading ₹0, Bill Amount ₹290, Paid ₹20, Balance Due ₹270.
  - **Piece crate.** Soda Pieces ×1 priced ₹50.00 on New Bill. On this stack Synthetic Soda has no checkout pack terms, so 3 pc are 3 whole packets; **a fractional packet was not exercised**, since step 2 is held.
  - **Relaunch.** After a force-stop and relaunch the session resumed silently, with the same header and bill #1 still listed.

  Captures are in `phase2-local/target/android-smoke-r3/`. The emulator was killed and the containers and network removed.

**Round summary.**

- **Commits:** `50ca625` (step 1), `d703cd2` (3), `be227b4` (4), `ca7f8aa` (5b), `a91741c` (5a); this summary (results only). Step 2 has no commit (owner decision above).
- **Tests:** 893/0/3 at the start; then 898, 899, 899, 900 and **902 passed, 0 failed, 3 ignored** at `a91741c`.
- **Randomized (core and SQL, 1,000 bills per seed):**

  | Seed | Posted | Crate-only | Edits | Cancels | Restores | Receipts | Steps |
  |---|---|---|---|---|---|---|---|
  | `0x5eed0001` | 783 | 68 | 194 | 50 | 28 | 139 | 1,534 |
  | `0xc0ffee` | 780 | 54 | 174 | 56 | 40 | 149 | 1,550 |
  | `0xbadcafe` | 767 | 58 | 148 | 51 | 33 | 166 | 1,496 |

  Totals: 3,000 bills, 2,330 posted (was 2,047; crate-only bills now post), 180 crate-only, 4,580 steps, no difference between core and SQL.
- **CI:** all completed runs succeeded:

  | Commit | server checks | alm-app builds | alm-app windows build |
  |---|---|---|---|
  | `50ca625` | `45778566730` | `45778566612` | `45778566689` |
  | `d703cd2` | `45781073017` | `45781073081` | `45781073099` |
  | `be227b4` | `45782304555` | `45782304218` | `45782304247` |
  | `ca7f8aa` | `45784091010` | `45784090949` | `45784091110` |
  | `a91741c` | `45786088481` | `45786088431` | `45786088436` |

  The results for this summary commit are in the final message.
- **Clean-worktree check:** `git worktree add` at `a91741c`, with a separate target directory and `ALM_FROZEN_HTML` set: fmt clean, clippy `-D warnings` clean, **902 passed, 0 failed, 3 ignored**. The worktree and target directory were removed.
- **Changed test expectations:**
  - `screen_tests::bill_image_png_decodes_at_the_core_size_and_is_owner_only`: PNG 1520×974 → 1520×1166.
  - `batch3::outputs_survive_backup_drop_and_fresh_restore_byte_for_byte`: 1520×974 → 1520×1274.
  - `total_invariant_tests::image_total` now reads the invoice's "Amount" column, right-aligned within a pixel (th 7px vs td 8px padding).

  All three are forced by step 5a: the shared image is now the full invoice.
  - `rest_e2e::two_devices_through_rest_see_the_same_posted_rows` strips the per-device session line before comparing screens; it still asserts that line names the REST authority. Forced by step 3.
  - pgTAP 314 is rewritten as a structural check. This fixes a false positive (step 4a).
  - Mechanical type and field changes in alm-store test fixtures (`EstimateRow.label` is now a `Cow`; new archive fields set to `None`). No assertion changed.
- **OPEN-013 still open:**
  - fractional packets (step 2, owner decision);
  - product delete refused on posted bills;
  - the HTML's `sync` and `clear` log entries;
  - Clear All and the hosted sync / Google Sheets / folder cards stay inert;
  - a Manager's customer picker comes from the device directory;
  - New Bill (provisional rates) and Owner review (Owner rates) still show different totals;
  - archives written before `ca7f8aa` regenerate the Latest balance only.

  Closed this round:
  - crate-only bills;
  - the header;
  - the bill image's full-invoice layout and slanted italic;
  - archive regeneration "as on bill date" and for crate lines.
- **New OPEN-004 questions (not decided):**
  - Rounding of fractional-packet loading charges: per bill to the paisa (balances can differ by ₹1 from the HTML's `Math.round` over floats, e.g. ₹152 vs ₹151 above), or exact fractions.
  - Whether a product's pack-size change should change old bills' packet demands and stock, as in the HTML, or stay frozen per sale.
  - Whether a Manager may see the full-invoice image's crate contents (item names, no amounts) if the image is ever offered to Managers; today it is Owner-only.
- **NOT RUN:**
  - macOS smoke (session locked);
  - an Android fractional-packet case (step 2 held; the stack's products have no pack terms);
  - a Manager posting attempt on Android (only the header was checked);
  - the Supabase CLI stack and hosted Supabase;
  - real WhatsApp handoff;
  - real legacy data (OPEN-002);
  - the frozen HTML runtime (OPEN-008);
  - the Windows app on a real PC.

## Public repository checks and platform parity (synthetic development data)

**Server catalog (R-5).** On disposable Postgres 17, the bootstrap with API default grants exposed `SELECT`, `UPDATE` and `USAGE` on `public.legacy_resolutions_seq_seq` for both `anon` and `authenticated`. The new migration revokes those privileges and removes the migration role's default sequence grants to both roles in `public`. Public RPCs now check the role before entering the original implementation, including its declaration initializers. The two projection calls allow Owner or Manager; the other entry points require Owner. Hosted Supabase was not tested.

The catalog suite flagged the sequence on the pre-migration schema and passed **12/12** after migration. The complete local server checks passed. Workspace fmt and clippy with warnings denied passed; locked offline tests: **902 passed, 0 failed, 3 ignored**. The Mac's one-minute load was **43.07**, above the approved cutoff of 16, so the local workspace gate used `ALM_SKIP_PERF=1`. Earlier unskipped runs failed the elapsed-time bounds for projection pull and legacy planning. No test expectation changed; the green local run is not a timing pass.

**Local CI.** All three workflows passed for `9d50410`: server `45829858053`, macOS and Android `45829890227`, Windows `45829889809`. The first local run stopped at the Windows build because `llvm-lib` was not on its path (825 s total). With the installed Android NDK's LLVM tools on the Windows stage's path, the full script passed: fmt 1 s, clippy 1 s, workspace tests 124 s (902 passed, 0 failed, 3 ignored), server checks 223 s, macOS app and DMG 71 s, Android release APK 34 s, Windows cross-build and target clippy 38 s. Total 492 s. These are incremental build times, not clean-build benchmarks or device smoke results.

**Tauri authorization.** The live bill, search, print and URL commands now pass through a Rust session policy. An unclassified command is denied. An inventory test checks the registered commands and fixes the list of commands available before sign-in. The policy checks access while holding the trial lock. Signing out of REST denies Owner operations rather than falling back to the simulation role. The main window drops its default core grants, limits navigation to packaged origins and uses a deny-by-default CSP with no inline script permission. No existing test expectation changed. Full local gate: **912 passed, 0 failed, 3 ignored**, server checks and all three target builds passed, 633 s overall. Runtime share and print are separate from this build result.

The three hosted workflows for local CI commit `204f5d2` succeeded: server `45842797535`, macOS and Android `45842797377`, Windows `45842797892`.

**Tablet and glue.** `8ba2da0` adds the tablet CSS and regression test. Three sampled screens on the 320 dpi tablet AVD had controls measuring at least 48 by 48 dp, in portrait and landscape. On Sales, a horizontal swipe moved the header 43 dp and exposed Actions. Keyboard focus, the soft keyboard and autocomplete remained visible; landscape New Bill still needs a short vertical scroll for its actions. This was not an exhaustive control census. Rust: 912 passed, 0 failed, 3 ignored. The complete Node suite exposed a regression: `50ca625` passed all five transport cases but `d703cd2` broke the startup case when the mock treated every template selector as present and had no session-header elements. `f619347` fixed that mock and awaited renders; all 18 then-current Node cases passed with no late rejections. No ID or business expectation was relaxed.

**Image handoff and release smoke (R-3).** `d779514` offers generated files to desktop Web Share where supported, otherwise saves and reveals; a user cancelling the chooser does not trigger a second handoff. On Android the bridge accepts generated bytes rather than an arbitrary path, writes under cache outputs and grants the selected recipient temporary read access. The following observations are runtime evidence, distinct from the JS transport tests:

| Platform | Observed outcome |
|---|---|
| Android 35 tablet AVD, test-signed copy of unsigned release APK | Synthetic Owner posted invoice 1 through loopback REST: Synthetic Lime plus a Soda crate, ₹270.50 total, ₹20 paid. The database confirmed the mixed sale. The chooser carried `ACTION_SEND`, `image/png`, a FileProvider content URI and read grant. Ungranted shell `content read` was **denied**, as expected for a non-exported provider. A permission-free app chosen as recipient read the same 136,836-byte, 1520 by 1254 PNG in both orientations. Android Save as PDF produced one page (42,082 bytes); extracted text included both lines, ₹270.50 total and ₹250.50 balance. Force-stop and relaunch resumed the Owner session with invoice 1 visible in both orientations. |
| macOS release app, unlocked console, text-only AX | Reached synthetic GoTrue but sign-in failed: no default keychain in the isolated environment. Did not change the user's keychain. Relaunched process exposed no AX window. Mixed posting, desktop image handoff, print-sheet PDF and session resumption are **not verified**. Bundle signature verification also reported missing resources; successful packaging is not proof of a valid distribution signature. |
| Windows | Release cross-build and native installer CI passed. File sharing and print/PDF on Windows were **not run**. |

The release APK was built in the handoff working tree; the device run did not independently attest its source revision. Smoke containers, networks, run-owned volumes and emulator were removed. No desktop screenshot or real WhatsApp delivery. Hosted Supabase, a real Windows PC, physical devices, real records, and the frozen HTML runtime (OPEN-008) were **not run**. OPEN-004 and OPEN-014 remain undecided.

**Clean candidate.** Detached worktree `d779514`, dedicated target, locked/offline: fmt and all-target workspace clippy passed; Rust **915 passed, 0 failed, 3 ignored**, Node **28 passed, 0 failed**. One-minute load 12.66: timing assertions enabled locally. Service-backed verification came from the separate server gate, not the clean workspace test count. Worktree and target removed. No existing behavioral expectation was changed in this round.

| Commit | Server checks | macOS and Android | Windows |
|---|---:|---:|---:|
| `0c8db60` | 45851151774 | 45851151731 | 45851151815 |
| `8ba2da0` | 45857327079 | 45857326889 (first attempt failed; rerun requested) | 45857326960 |
| `f619347` | 45859920423 | 45859920460 | 45859920440 (first attempt failed; rerun requested) |
| `d779514` | 45863549334 | 45863549687 | 45863549345 |

All three workflows succeeded on the handoff candidate. Final results-only commit checks are reported separately to avoid a self-referential commit hash.

## Credential-store fallback, sealed macOS bundle, Windows install check, Manager customer names and italic face (synthetic development data)

**Commits.** `6f0c4eb` keyring fallback and ad-hoc bundle signature; `640d780` Windows install/launch/uninstall in CI and the desktop save-path test; `d77404f` device sync entries in the activity log; `b09c721` Manager customer picker from pulled names (migration `20261203000000_manager_customer_names.sql`); `6288e62` Noto Sans Italic; `c1e315e` README.md and SECURITY.md.

**Credential store (R-1).** A store that refuses the refresh token no longer fails sign-in. The session continues with its tokens in memory; no signed-in marker and no token is written to disk; the notice and the Settings REST card say the session will not be remembered; sign-out still works; the next launch shows the sign-in screen. A Rust test with a refusing store scans every file under the device root for the refresh token, the password and the access token (none found). The platform-store test signs in through the real Keychain locally (remembered, silent relaunch, deleted on sign-out). Under an empty `HOME` (no default keychain, reproduced locally with `security default-keychain`) it must take the refusing branch: passed locally and in the macOS job, and the empty `HOME` held no files afterwards. The user's keychain was not changed.

**Bundle signature.** The bundle was only linker-signed (no `_CodeSignature`, "code has no resources but signature indicates they must be present"). `tauri.conf.json` now signs ad hoc (`signingIdentity: "-"`) and lists the font licence as the only resource; fonts are compiled into the binary. `codesign --verify --deep --strict` passed locally and in CI, before and after launching the binary for 8 s with an isolated `HOME`; the app wrote only under `~/Library/Application Support/in.alm.trial`. A Rust test checks the signing identity, that every listed resource exists, and that the app's data and output folders are outside the bundle. Ad-hoc signing is not a distribution signature and the app is not notarized.

**Windows.** CI run `45887242216` installed the NSIS installer silently (`alm-app.exe`, 22,236,672 bytes under `%LOCALAPPDATA%\ALM Trial`), launched it minimized, found the process still running after 15 s, found `%APPDATA%\in.alm.trial` with `device-id.txt`, `shop.json`, `preferences`, `projections`, `manager-accounts` and `simulated-authority`, and uninstalled silently. This is a launch check on a hosted runner, not a Windows PC smoke: no screen was inspected. The new save-path test (bill PNG saved under the app's output folder; a drive path with backslashes on Windows) passed on the Windows runner. Tests no longer open Finder or Explorer, so the reveal itself is untested. Windows print/PDF and real sharing: **NOT RUN**.

**macOS smoke (R-2): NOT RUN.** The console session was locked (`CGSSessionScreenIsLocked` true), so the Owner sign-in, mixed bill, image handoff, print to PDF and Keychain relaunch were not attempted.

**OPEN-013 items.**
- Activity log `sync`: entries are now kept in the app data folder (`device-activity.log`) for two events. "Rebuilt from the authority snapshot (checkpoint N)" is logged when the authority's history restarted behind the device. Rebuilds for changes that only did not fit, such as after a stock count, stay unlogged. "Authority sync stopped: access revoked" is logged on revocation. Both show in the Owner's log beside the authority's entries, from this device. The HTML's other sync entries come from the hosted Supabase and Sheets cards, which stay inert.
- Clear All and its `clear` entry: **not implemented**; the card stays inert. With an authority, a local wipe would be undone by the next pull. Saved drafts and queued requests carry the numbers that request IDs are built from, so deleting them could reuse a number for a new bill. The GST tables are the migration source. The owner must decide what Clear All erases.
- Manager customer picker: a Manager's projection now holds `customer_names` (ID and name only) in core, the wire format, the device store and SQL. Its New Bill searches and selects from them; the Owner path is unchanged. The HTML shows a Manager the same picker with a "due ₹X" or mobile line per suggestion, a walk-in option for a typed name, and, after selection, mobile, old balance or advance and a same-name warning that relies on the mobile. These still are not shown to a Manager (OPEN-004).
- Bill image italic: the paperless footer and the live-balance note use Noto Sans Italic from the same Noto distribution as the bundled Regular (same file hash for Regular). The OFL licence is already in `assets/fonts/OFL.txt`. PNG sizes are unchanged.
- Still open: Clear All, hosted sync/Sheets/folder cards, the Manager's picker fields above, and the earlier items not addressed this round (OPEN-014 fractional packets are held for the owner).

**Changed test expectations (all forced by the Manager customer names):** `device_tests::a_downgrade_seen_on_pull_purges_owner_data_and_blocks_owner_commands` now expects customer names in the Manager file. It checks that the file holds no mobile, address or queued intent. `manager_projection_tables` allows `projected_customer_names` among the filled Manager tables. In both the pgTAP `authority_commands` Manager pull keys and `rest_authority::manager_is_denied_and_receives_no_owner_fields`, the expected keys are now `catalog` and `customer_names`; both now also check that each name row holds only `id` and `name`. `local_authority::pull_uses_the_hosted_row_format` expects the same two Manager keys. No test was weakened, deleted or ignored.

**New OPEN-004 questions (implemented conservatively, not decided):**
- May a Manager's device hold customer names (now ID and name)?
- Should its picker show the due amount, mobile, old balance or the same-name warning?
- Should a session the credential store refused be allowed on a shared device? It is allowed now, in memory only.
- Should this device's sync entries be visible to every Owner account signed in on it, or be sent to the authority? Device-local now.
- What should Clear All erase on a device that has an authority?

**Checks.** `scripts/local_ci.sh` at `c1e315e`: fmt 1 s, clippy 10 s, workspace tests 151 s (**922 passed, 0 failed, 3 ignored**), server checks 300 s, macOS app and DMG 82 s, Android release APK 62 s, Windows cross-build and clippy 106 s; total 712 s, PASS. The one-minute load was 21.22, above 16, so the local test stage ran with `ALM_SKIP_PERF=1`. A separate earlier workspace run at load about 18 had timing bounds enabled: 922/0/3. pgTAP: `authority_commands` 327/327, `catalog_security` 12/12, `incremental_pull` 12/12, other suites unchanged and passing. Node glue tests 28/28. CI for `c1e315e`: server checks `45887242201`, macOS and Android `45887242244` (macOS workspace 914/0/3), Windows `45887242216` (912/0/3), all succeeded. The clean-worktree check of the results commit is reported with the hand-off.

**Not run:** the macOS smoke (locked), Windows print and real share, real WhatsApp delivery, Android device runs this round, hosted Supabase, physical devices, the frozen HTML runtime (OPEN-008). GitHub private vulnerability reporting, which SECURITY.md points to, is **disabled** on the repository; enabling it is a repository setting left to the owner. No LICENSE was added.

## DEC-034: Owner and Manager permission matrix (synthetic development data)

**Commits (`6c99784..1002958`).** `0c09b51` cost-free Manager bill book, crate rows, shop loading, posting, editing and cancellation; `73d4798` customer contacts and balances, payments and today's Cash Book; `9926314` quantity-only receiving, stock counts, godown, crates, reorder and Rate List; `bb3c50c` Counter, bill images, estimate printing and Owner refusal wording; `25bc063` session termination, account-scoped unknown requests and login identity in activity; `1002958` signed-in Manager REST smoke.

| Area | Manager | Owner and enforcement boundary |
|---|---|---|
| Billing and Sales | Draft offline; explicitly post online after the authority rechecks current prices, stock and terms and assigns the final number. Reconnect never posts. Add item and crate rows at selling rates; inherit shop loading. View, edit and cancel posted bills. | Owner sets shop loading and can restore cancelled bills. Edits and cancellations identify the acting account in the Owner's log. |
| Customers and payments | See balances, mobile and address; add customers, edit contact details, record cash or online payments. | Opening balances remain Owner-only. |
| Cash Book | Enter today's figures and expenses and close today. | Earlier days, changes to closed days and month totals remain Owner-only. |
| Purchasing and stock | Receive against existing POs by quantity only, adjust stock counts, update manual godown, create and edit crate templates, view stock and reorder quantities. | Products and price changes, Suppliers and quotes, Order Planner, PO creation and closing remainders remain Owner-only. No buy rates, receiving costs, FIFO lots, stock value, margins or profit for Manager. |
| Counter and customer outputs | Counter with today's bills and no profit; view/share selling Rate List, share bill images, print bills and estimates. | Dashboard, Reports, GST bills, exports and Backup & Restore remain Owner-only. Generated Manager outputs are not an alternate route to costs. |
| Accounts and settings | Check or retry unknown confirmations for the same signed-in account only. Downgrade or revocation ends the session, drops the stored refresh token and purges projections and queued output; drafts stay locked to the account. Memory-only sign-in is allowed. | Shop-wide Settings, activity log, legacy import/quarantine and Clear All are Owner-only by policy, not a claim that every Owner feature is implemented. Only Owner or Manager roles are recognized; unlisted actions are denied. Manager refusals use “Only the owner can do this.” or existing HTML wording. |

**No-cost coverage.** The core, SQL full/incremental pull, wire and SQLite tests check the role-specific book rather than just hiding columns in the UI. Manager keeps selling terms, customer contacts/balances and today's Cash Book, but not product buy/margin/lot/count-event fields, sale costs/allocations, PO line or receipt rates, supplier/quote rows, GST data, activity or legacy rows. `no_manager_screen_shows_a_cost` checks rendered Manager screens using a shop with cost-bearing control data. Output and permission tests separately cover allowed bill/estimate/Rate List paths and denied Owner reports/exports; the signed-in REST check exercises the filtered book against real local GoTrue and PostgREST. Account labels use the login email, with subject fallback for tokens without email; no account values are reproduced here.

### Changed test expectations (DEC-034)

The names below identify assertions changed or added within existing tests and replay helpers in `6c99784..1002958`; a name that still says “denial” does not imply the old expectation survived.

- **DEC-034 — App billing:** `manager_draft_reopens_with_nondefault_identity_and_exact_provisional_amounts` checks the reopened Manager draft and Owner-only review refusal under the new screen rules; `manager_cannot_confirm_an_owner_review_and_reads_sales_without_profit` retains Owner-review denial but expects Sales rows without profit or Restore; `a_manager_saves_a_standalone_receipt_from_its_form` expects Save and the resulting credit instead of denial and no balance change; `counter_lists_counts_and_recent_bills_without_amounts` expects the same Counter HTML for both roles.
- **DEC-034 — App device and restart:** `a_downgrade_seen_on_pull_purges_owner_data_and_blocks_owner_commands` checks session end and projection purge, not continued use of the downgraded session; `a_revocation_or_downgrade_seen_by_the_device_deletes_the_stored_token` checks both causes; `a_manager_picks_customers_from_the_names_its_device_pulled` checks the expanded picker. `new_bill_applies_the_default_loading_charge_through_review_posting_and_restart` isolates the loading-setting submission from bill posting; `the_default_reorder_level_goes_through_the_authority_and_survives_a_restart` counts reorder submissions specifically. `a_crate_sale_goes_through_the_authority_and_survives_a_restart` drops the old Manager sale denial, and `new_bill_takes_a_crate_row_and_posts_it_through_the_crate_sale_command` expects Manager crate add to succeed.
- **DEC-034 — App screen and output assertions:** `manager_sees_customer_balances_without_the_ledger` expects balances and payment controls, not the ledger; `cash_book_renders_core_system_figures_differences_and_month_totals` expects Manager's day form but not month totals; `reorder_renders_core_rows_and_hides_costs_from_the_manager` expects item/quantity rows without costs; `stock_renders_core_status_and_fifo_value_for_the_owner_only` expects quantities without FIFO, value or lots action; `godown_renders_the_core_manual_list_and_leaves_billing_stock_alone` expects successful save and updated total. `purchases_receive_dated_partials_close_remaining_and_deny_the_manager` now expects a quantity view without currency, Close or Print; `crates_render_core_contents_and_value_and_deny_the_manager` expects selling details without deletion; `rate_list_renders_core_rows_ticks_and_text_and_denies_the_manager` expects selling-rate rows and sharing. `modals_live_fragments_searches_and_clipboard_text_come_from_rust` expects godown/rate/reorder copy, sale-item search and live cash figures to succeed, but purchase item fill to remain denied. `bill_image_png_decodes_at_the_core_size_and_is_the_same_for_a_manager` expects identical PNG bytes; `generated_file_commands_deny_a_manager_exports_even_after_owner_access` retains export denial while separating the now-allowed bill outputs. `every_app_command_and_screen_follows_the_matrix_for_both_roles` adds exact Manager screen-set coverage and no longer treats customer save as unwired.
- **DEC-034 — CLI Milestone C:** `milestone_c_replays_part_paid_sale_edit_and_cancellation` and `assert_history` replace blanket Manager edit/cancel/history denial with authorized behavior and cost-free reads. `accounts::assert_accounts`, `books::assert_books` and `books::SavedCashBookClose` expect the allowed day figures, draft copy/save, row lookup and comparison, with month access still denied. `documents::assert_estimate` expects Manager and Owner captures to match instead of no Manager output.
- **DEC-034 — Core billing and Counter:** `priced_draft_matches_the_owner_review_amounts` and `a_mixed_bill_posts_lines_then_each_crate_component_from_fifo` expect identical Manager pricing; `a_mixed_bill_is_edited_cancelled_and_restored_in_place`, `shortage_and_manager_denial_leave_sale_unchanged`, `in_place_edit_moves_stock_lots_balance_and_keeps_the_frozen_unit_cost`, and `controlled_edit_creation_key_counter_readback` check Manager edits or validation against the Owner path instead of blanket denial. `manager_and_stale_edits_cannot_mutate_or_report` changes the Manager cancellation expectation while preserving stale/Owner-only controls. `owner_counter_replay_keeps_recent_preview_read_only_and_manager_cannot_post`, `attention_purchasing_replay` and `recents_tag_unpaid_remainders_as_credit_without_amounts_or_effects` expect the allowed Counter/recent read or preview to match Owner without mutation.
- **DEC-034 — Core customers and cash:** `manager_and_stale_serial_cannot_change_authority` expects the Manager's invalid receipt to receive Owner-equivalent validation; `standalone_receipts_reject_invalid_attempts_without_mutation` uses validation rather than blanket permission denial; `customer_accounts_denial_invalid_and_overflow_are_atomic` permits customer account reads; `named_bill_modes_replay_and_cancel_with_separately_dated_receipt` updates the Manager cancellation expectation. `sales_details_mix_known_keys_and_legacy_anchors_without_mutation` compares Manager and Owner receipt outcomes and cloned state. `keyed_ledger_and_estimate_replay_conflicting_orders` permits bill preview/payment, not the Owner ledger. `l14_03_a_manager_posts_a_valid_trimmed_exact_selection` expects success and one saved entry; `l15_01_l15_02_manual_close_across_month_end` expects draft save/system figures, not month access.
- **DEC-034 — Core inventory and projections:** `l08_10_a_manager_opens_the_receive_form_of_an_existing_order` permits receiving form read; `l08_06_raw_receipt_rates_on_independent_partial_po_clones` checks the changed Manager receiving boundary. `l11_02_a_manager_counts_stock_as_the_owner_does` expects matching invalid/missing input behavior and a valid count of 8. `a_manager_keeps_the_manual_list_as_the_owner_does` expects equivalent manual-list operations. `projected_sales_customers_and_stock_match_the_authority_reads` expects sales without profit, stock quantities without valuation, and customer balances matching Owner.
- **DEC-034 — Core documents and privacy:** `latest_mode_and_manager_denial`, `l05_01_named_receipt_cancellation_and_restore_are_read_only`, and `capture_peeks_one_figure_consumes_event_and_remasks` now expect the same permitted bill image/preview as Owner. `l05_02_a_manager_prints_the_owners_estimate_without_mutating`, `l05_04_a_manager_hands_off_the_bill_as_the_owner_does`, and `l05_03_a_manager_emits_the_owners_share_action` check permitted output, not denial/no output.
- **DEC-034 — Store:** `l10_01_manager_template_actions_leave_authority_and_draft_untouched` permits template save/read/pricing/edit/load and compares corresponding copies; `milestone_b_reconciles_planned_purchase_backdated_receipts_and_crate_sale` permits crate load, posted-sale read and manual godown. `milestone_b_replay/count_adjustment::replay` and `assert_manager_boundary` permit counts and quantity-only reorder. `milestone_d_replay/exports/clipboard::exercise` permits reorder copy without currency; `exports/staff::exercise`, `outputs::exercise`, and `outputs/handoff::exercise` replace denial/no-render with allowed safe bill/estimate output and matching handoff events. `milestone_d_structured/bill::source` expects allowed preview; `identity_outputs_survive_each_disk_reopen_and_fresh_restore` and `milestone_d_structured/device_recovery::run` allow business-profile read. `each_manager_projection_table_holds_no_cost_buy_rate_fifo_margin_or_profit_data` expects the populated Manager book/loading tables while checking for cost leakage.
- **DEC-034 — Sync:** `conformance::manager_pull`, `the_manager_pull_holds_no_owner_values`, `pull_uses_the_hosted_row_format`, and `manager_posts_and_receives_no_owner_fields` expect customer balances/contacts and the cost-free Manager book, not the old catalog/name-only projection; Owner-only top-level sales/stock remain excluded. The REST case expects Manager posting to succeed. `every_command_is_allowed_or_denied_for_both_roles_exactly_as_the_matrix_says` exercises Owner-only loading and shared contact save. `differential::compare` and the added `manager_posts_edits_and_cancels` compare the expanded scoped results across authorities; `randomized_bills_agree_between_core_and_sql_and_add_up` now exercises Manager posts/edits/cancels and checks that Manager restore stays denied.
- **DEC-034 — pgTAP:** `authority_commands.test.sql` changes Manager pull keys from `catalog`, `customer_names` to `catalog`, `customer_names`, `customers`, `manager`, with checks that distinguish newly allowed balances, quantities and order data from forbidden cost fields. `permission_matrix.test.sql` adds numbered/trimmed customer creation, duplicate-name refusal, contact edit, opening-balance denial, payment and contact/balance pull; quantity receiving uses the order's rate without projecting it, closing the remainder stays denied, and Owner activity records the JWT login email.

### Saved checks and smoke evidence

**Local CI.** `/tmp/alm_localci.log`: fmt **2 s**, clippy **16 s**, workspace tests **236 s** (**938 passed, 0 failed, 3 ignored**), server checks **339 s**, macOS app and DMG **88 s**, Android release APK **46 s**, Windows cross-build and target clippy **149 s**. Total **876 s: PASS**. pgTAP **535/535**: `authority_commands` 327/327, `bounded_locks` 2/2, `catalog_security` 12/12, `claim_roles` 7/7, `draft_identity` 12/12, `gst_numbers` 8/8, `incremental_pull` 12/12, `permission_matrix` 129/129, `post_sale` 17/17, `request_lookup` 9/9. Server Rust checks: conformance 40, permission matrix 4, differential 15, randomized 1, Postgres authority 2, Postgres replay 4, REST authority 44, GoTrue session 3, plus three seed invocations and four individually selected app REST checks; all passed.

**Timing bounds.** The cutoff is one-minute load 16. Performance skipping was used at loads **16.67**, **16.82** and **24.92**, and was wrongly enabled once at **13.02**. The saved local CI run automatically set `ALM_SKIP_PERF=1` at **17.66**. Those skipped bounds are not timing passes; later unskipped runs passed.

| Hosted CI at `1002958` | Run | Outcome |
|---|---:|---|
| Server checks | `46002565359` | Passed |
| macOS and Android builds | `46002565372` | Passed |
| Windows | `46002565353` | Failed in `confirmation_restart::Scratch::new` before the test assertion: Windows reported `Access is denied` (OS error 5) creating the scratch directory. A directory pending deletion can produce this error. Test-harness fix `14ed601` bounds the attempts and tries a fresh name on `AlreadyExists` or Windows `PermissionDenied`; unrelated errors still fail immediately. Targeted checks: 300 passed, 3 ignored. No product code or existing assertion changed. |
| Windows installer at `a2aebcd` | [46044383592, attempt 1](https://github.com/Dakuaisu/ALM/actions/runs/46044383592/attempts/1) | The installed app was still running after 15 s, but `device-id.txt` was absent; the smoke step stopped before uninstall verification. The check now waits up to 90 s for the file while the app remains live. |

| Smoke | Observed outcome |
|---|---|
| Local REST | `a_signed_in_manager_works_the_shop_through_rest_without_costs` passed. Signed-in Manager posted a mixed bill, recorded a payment, cancelled and edited bills, received goods, counted stock and closed today's Cash Book. Owner activity showed the synthetic actor's login email. |
| Android, signed build | Signed in as Manager and relaunched. Received synthetic `PO-001` by quantity only, 10/10. Inspected Sales, Customers, Cash Book and Counter, and checked three Owner-only denials. |
| macOS, isolated `HOME` | Signed in as Manager and inspected shop screens by accessibility tree (AX) only. Dashboard, Suppliers, Products and Reports were denied. Owner review with no draft offered no action; this did not exercise posting from a populated Owner review. No desktop capture. |

**Still open.** DEC-034 answers the earlier provisional-only, customer names/contact/balance and memory-only session questions; it does not implement Clear All or decide what it should erase on an authority-backed device. Hosted sync/Sheets/folder cards remain inert, and device sync activity remains local; wider Owner visibility or authority upload was not decided here. Fractional packets (OPEN-014) remain held for the owner. Owner-provisioned accounts and devices (OPEN-005), and server-side raw legacy parsing/Owner quarantine review (OPEN-003), are outside this result. Private vulnerability reporting remains a repository setting left to the owner.

**NOT RUN:** hosted Supabase, the frozen HTML runtime (OPEN-008), real records, physical devices, Windows PC UI smoke, Windows print/PDF and real share, real WhatsApp delivery, and the macOS Owner mixed-bill/image handoff/print-to-PDF/Keychain-relaunch sequence. Build results and AX-only inspection do not verify native output or visual parity. The saved checks above predate this documentation append.

## DEC-035 loose-piece billing and hosted test readiness

**Implemented locally, release gate incomplete.** `e0912ff` implements piece-based stock, FIFO allocations, pack-size changes, billing and Owner/Manager projections in Rust and SQL. Loading is computed on each bill's exact packet sum and rounded half up once to paise. Exact stock labels use the current pack; Dashboard and Sales use frozen sale pack ratios. Dead-stock display and valuation account for loose pieces, but compatibility report fields still carry whole-packet quantities. The core has an exact dated piece-movement API, not an app screen; older receipts missing movement snapshots return an error rather than guessing. The older whole-packet movement API remains.

**Changed DEC-035 expectations** (see the [test notes](../phase2-local/crates/alm-sync/tests/DEC035.md)):

- `fractional_packets_are_priced_and_terms_invalidate_reviews` replaces fractional rejection with exact `23/6` packets and subtotal/loading/total of 487/50/537 paise. `changed_pack_or_unit_prices_reject_the_original_review` still rejects the stale review, but preserves 42 pieces and recalculates the whole-packet count for the new pack.
- `l10_repeated_fractional_components_are_priced_and_shortage_is_refused` now posts two loose components totaling one packet; the shortage control still rejects without effects. `l10_mixed_bills` now requires the loose-piece mixed bill on its own draft to post. `mixed_empty_and_overflowing_crate_inputs_are_declined` still rejects those inputs, but separately prices a valid `7/2`-packet crate at 450/46/496 paise without posting it.
- `crate_requires_exact_current_authority_approval` now accepts undated, named and reconnect pricing at `7/1` packets and zero loading, while exact current approval is still required to post. The dated pending record freezes the piece component's pack (`6,6` instead of `6,1`, also asserted by `assert_cost_free_records`). A zero pack still fails decoding; the altered `20/3`-packet snapshot now decodes at 900/87/987 paise but fails confirmation as stale. `fractional_checkout_snapshot_uses_new_version_and_round_trips` checks version 11 at `12/5`. `sole_crate_persists_and_posts_once_after_lost_response` and `l10_01_template_sale_survives_template_edit_delete_and_pending_reopen` now also assert exact `7/1` and `9/1` ratios without changing the money expectations.
- `randomized_bills_agree_between_core_and_sql_and_add_up` (`run_seed`, `new_bill_invariant`, `Posted::total`) requires valid half-packet bills to price and post. The independent half-packet calculation checks per-bill loading, pricing, receipt and projection totals; the full-size run requires a loose-piece post per seed.
- `local_rounds_each_loose_piece_bill_before_adding_balances` and `postgres_rounds_each_loose_piece_bill_before_adding_balances` expect three unpaid bills at 50 paise loading and 5,050 paise total each, with idempotent replay and a 15,150 paise balance increase (display ₹152, versus the legacy ₹151 aggregate). `differential_loose_piece_edit_cancel_and_restore` checks both authorities' Owner and Manager full and incremental projections across post, edit, cancel and restore. The added piece-demand, inventory and projection suites cover frozen packs, overflow, cancellation, legacy packet conversion, FIFO basis across lots, cost-free Manager data and restoration of loose allocations.

**Local results:** The latest workspace format check, Clippy and workspace tests passed in 1 s, 1 s and 165 s respectively. A separate local server stage passed in 601 s: pgTAP 590/590, differential 15/15, 3,000 randomized bills, and DEC-035 3/3 covering both the Rust local authority and disposable Postgres. Workspace results alone aren't SQL evidence because database-gated cases can skip without a configured database.

**Platform results:** The macOS DMG passed in 127 s. The Android release APK passed from a clean detached checkout with a fresh target directory; the Windows cross-build and Clippy passed. Generated Android assets and the generated Windows schema didn't need to be tracked. These are build results, not installed-app or physical-device smoke tests.

**No complete local gate:** The latest `local_ci.sh` attempt timed out at 1,200 s in the server stage and didn't reach platform packaging. `docker info` timed out independently. The separate successful runs don't constitute a single complete gate. No push or GitHub Actions run IDs for these commits.

**Hosted startup and readiness:** `675b62f` adds `scripts/hosted_check.sh`, the read-only migration-count RPC and the process-only `ALM_HOSTED_REST=1` switch. The switch reads the URL and publishable key from the environment, selects REST/Auth configuration without saving that key in device settings, and rejects invalid configuration. Without the switch, startup still reads the saved development authority configuration. Selecting REST at startup doesn't sign in or verify an end-to-end session.

**Historical probes only:** Earlier Auth health, temporary user creation, password sign-in and deletion returned 200. The REST root returned 401 with the publishable credential and 200 with the administrative credential. The migration RPC returned 404 when 30 repository migrations were counted; the hosted match count was unknown. At that time `psql` couldn't verify the server certificate and no migrations were applied. The owner now reports that the database connection works; that's not a verified hosted migration or readiness result.

**Hosted NOT RUN pending a complete `local_ci.sh` pass:** No current hosted readiness probe, pgTAP, conformance or REST suite, app sign-in, or two-device bill pull and Manager cost-filtering check. No new hosted mutations, schema changes or GitHub Actions secrets were made.

### DEC-035 local report-consumer follow-up

The live Sales projection now uses a checkout-capable report-history path, while the existing
`sales_history` compatibility API retains its whole-checkout rejection. Named customer ledgers
accept the posted checkout totals, allowing both Owner and cost-free Manager projections to
rebuild. Local rendered-output checks cover Sales and Dashboard Today/Month with `1/3` and `1/6`
packet sales frozen under different pack sizes, their exact `1/2`-packet monthly sum, and the
Owner-only monthly P&L. The local-device check exercises the actual projection and render path.

The app's monthly report is monetary P&L; it does not contain a monthly movement table. There is
no Rust app daily or dated movement screen or export. `open_daily_piece_movement_register`
exposes exact pieces and a current display pack, with frozen receipt/count/sale snapshots; missing
historical snapshots produce explicit errors. `open_daily_movement_register` remains the legacy
whole-packet compatibility API, including its original assertions. No new screen was added.

Local focused checks, run one Cargo test command at a time with one test thread:

```sh
env -u ALM_HOSTED_REST -u ALM_PG_URL cargo test --locked --offline -p alm-app --lib dec035_report_tests -- --test-threads=1
cargo test --locked --offline -p alm-core --test dec035_reports -- --test-threads=1
cargo test --locked --offline -p alm-core --test piece_inventory -- --test-threads=1
cargo test --locked --offline -p alm-core --lib -- --test-threads=1
```

These checks use synthetic local data only. They do not establish hosted, SQL-authority,
cross-device, native visual, or release-gate parity.

After the report changes, the locked/offline workspace suite reported **977 passed, 0 failed,
3 ignored**. Workspace Clippy passed with warnings denied. A read-only hosted `SELECT 1` using
`sslmode=require` succeeded. This confirms database authentication, not migration state.
Docker daemon probes still timed out, so there was no complete local CI pass, hosted rollout or push.

### Release gate and hosted test project

`a27dc6f` adds Owner-only Daily Movement, Monthly Movement and Movement Register views. The date controls select frozen piece-ledger events; totals sum exact quantities before formatting. Missing historical snapshots are reported as unavailable. No generated Android assets or Windows schema were committed.

**Full local CI: PASS, 1,325 s.** Formatting 3 s; Clippy 65 s; workspace tests 442 s (989 passed, 0 failed, 3 ignored); disposable server checks 488 s (590/590 pgTAP); macOS app and DMG 82 s; Android APK 60 s; Windows cross-build and target Clippy 185 s.

**Hosted:** All 33 migrations applied in order. Auth health, REST and migration RPC returned 200; the RPC matched 33/33. All 13 pgTAP suites passed (590/590) with the synthetic claim-role setting scoped to each test transaction. Without it, ten suites stopped at role denial. Real sign-in was checked separately: temporary Owner and Manager accounts were created, signed in and deleted (200). A synthetic REST bill totaled 300 paise; a separate authenticated Owner pull saw the invoice and its 120-paise cost. The Manager pull had neither the Owner section nor cost fields. All temporary users were deleted; the synthetic ledger and migrated schema remain.

**Coverage limits:** The destructive reset-based conformance and REST suites ran locally, not on hosted. The hosted write/read smoke used separate authenticated clients, not a completed macOS-to-Android app run. A headless Android emulator appeared in ADB, but an app pull and same-account two-device propagation were not verified.

## First local gate

**Stage 1: PASS.** Formatting and Clippy passed. Workspace tests: 963 passed, 0 failed, 131 ignored. All 31 UI glue tests passed. The fresh synthetic shop day exited 0 and matched the sealed opening figures, including the 800-paise Owner receipt in the reopened archive and 2,400 paise bought across one PO.

**Stage 2: PASS.** The warm-cache `local_ci.sh` rerun completed in 649 s. The first run failed Windows-target Clippy; the failure was fixed before the passing rerun. The final workspace stage used `ALM_SKIP_PERF=1` at one-minute load 21.07; the server stage did not use it. After a disk-full hang, the reviewer restarted Docker with the owner's approval.

The disposable local stack applied all 44 migrations. The server suites passed 128 checks, plus 6/6 app REST cases and five fixture resets. Original legacy backup fixtures A and B passed in Postgres and app REST. pgTAP passed 693/693 assertions across the following files, with each file meeting its plan:

| pgTAP file | Passed / plan |
| --- | ---: |
| `authority_commands.test.sql` | 327/327 |
| `boundary_integrity.test.sql` | 12/12 |
| `bounded_locks.test.sql` | 2/2 |
| `canonical_dates.test.sql` | 19/19 |
| `catalog_security.test.sql` | 12/12 |
| `claim_roles.test.sql` | 7/7 |
| `count_stock_loose_pieces.test.sql` | 37/37 |
| `draft_identity.test.sql` | 8/8 |
| `gst_numbers.test.sql` | 8/8 |
| `incremental_pull.test.sql` | 12/12 |
| `inventory_integrity.test.sql` | 8/8 |
| `legacy_canonical_import.test.sql` | 18/18 |
| `permission_matrix.test.sql` | 129/129 |
| `piece_billing.test.sql` | 28/28 |
| `piece_inventory.test.sql` | 13/13 |
| `piece_projection.test.sql` | 14/14 |
| `post_sale.test.sql` | 17/17 |
| `projection_history.test.sql` | 4/4 |
| `purchase_product_identity.test.sql` | 9/9 |
| `request_lookup.test.sql` | 9/9 |

**Not run in this gate:** Hosted checks, target-device runs, GUI walkthroughs, native sharing or WhatsApp receipt, and native print or Save as PDF. The macOS app/DMG, Android APK, and Windows cross-build passed as build checks only. This is local synthetic evidence, not production or acceptance evidence.

## Hosted test project: 44 migrations

**Migrations:** The 11 migrations `20261209000000`–`20261209100000` were applied to the hosted test project in order. Each ran in its own transaction together with its `supabase_migrations.schema_migrations` row, and none failed. `scripts/hosted_check.sh` then passed: Auth health, REST and the migration RPC returned 200, and the RPC matched 44/44. The direct database host resolves only over IPv6, and this network had no IPv6 route. The project's IPv4 session pooler was used with the same credentials.

**pgTAP: 693/693.** All 20 files passed with the same per-file counts as the local gate, including `count_stock_loose_pieces` (37), `legacy_canonical_import` (18) and `purchase_product_identity` (9). The project still holds the synthetic ledger from the earlier hosted smoke. The suites expect an empty authority (invoice 1, first IDs), so their first run against that ledger failed on fixture collisions in six files. Each file then ran inside one transaction that:
1. enabled `alm.allow_claim_roles` locally;
2. installed pgTAP;
3. emptied the application tables and reset the migration-seeded invoice counter and authority state;
4. ran the file;
5. rolled everything back.

Per-table row counts and the seeded rows matched exactly before and after, so the hosted data is unchanged.

**Not run on hosted:** the reset-based conformance, differential and REST suites; real-account sign-in, and app pulls for the new commands; device or GUI runs. This is test-project evidence, not production or acceptance evidence.

## macOS GUI shop-day rehearsal

Prior local synthetic rehearsal for 30 April 2025. Amounts are in paise. This is development evidence, not acceptance evidence.

| Item | Check | Prior result |
| --- | --- | --- |
| 1 | Ordinary billing | Gross pricing no longer requires an exact GST split. The requested rates passed through core, LocalAuthority, and the app; standalone GST was unchanged. |
| 2 | Browse | The rehearsal report recorded the Browse fix. This is not evidence of DEC-037 native file picking. |
| 3 | Automated gates | Prior workspace gate: **969 passed**. Prior UI glue gate: **36 passed**. Neither was rerun for this entry. |
| 4 | Shop day (macOS AX) | Bill #1: **1,924**, including **224** loading; separate receipt **700**, udhaar **1,224**. Bill #2: **1,349**, cancelled. Closing stock: **5 pc**, FIFO value **2,000**. Intrastate GST: gross **23,600**, taxable **20,000**, CGST **1,800**, SGST **1,800**, IGST **0**. Closing cash **700**; supplier Total Bought **2,400** across **one PO**; archive receipt rate **800** per packet. The scratch-root lock was observed; same-token reopen verification was **NOT RUN**. For [DEC-036](DECISIONS.md#dec-036-physical-stock-count-full-packets-and-loose-pieces-f-002), the specified form labels are “Full packets” and “Loose pieces”; help: “Leave Loose pieces blank to keep the current loose count. If you change Full packets, enter Loose pieces (0 if none).” Refusals: “Enter loose pieces (0 if none).” and “Loose pieces must be a whole number.” Exact wording was not observed in the rehearsal. |
| 5 | [DEC-037](DECISIONS.md#dec-037-owner-backups-leave-the-device-with-the-session-f-008) | **NOT RUN**: native backup Save/share and restore-from-file picker, and the separate session-end cleanup walkthrough. The archive rate in item 4 does not verify these paths. |

## Android emulator check

**Startup: PASS.** Commit `9ea8568` introduced the create-only hard-link publication that Android SELinux denied during fresh `shop.json` creation. The tested fix syncs a sibling stage, renames it under a persistent app-owned advisory lock, and syncs the parent directory on supported platforms. Create-only publication refuses existing destinations among cooperating writers. No SELinux settings changed.

**Local gates:** Formatting and locked/offline workspace Clippy passed; workspace tests **979 passed, 0 failed, 131 ignored**; browser-free UI glue **41 passed**. The locked/offline arm64 release APK passed Android backup/output policy checks. The disposable signed copy passed alignment and v2/v3 signature verification; SHA-256: `2c51e076fbe2467b46c2aba6071eb837df1f0681849caf8590cfec82ef41d97f`.

| Check | Result |
| --- | --- |
| Fresh install and reopen | **PASS.** Headless `alm-trial` (`emulator-5560`, Android 15/API 35, arm64) booted with isolated userdata in 47.619 s. `in.alm.trial` was absent before install. Cold launch took 2,699 ms; force-stop and reopen took 4,887 ms. New Bill rendered on both launches. Logcat had no matched setup or crash markers, and the crash buffer was empty. |
| Multi-piece Adjust | **NOT RUN.** Both seeded items exposed packet-only Adjust; unchanged-full/blank-loose, changed-full/blank-loose refusal, and explicit zero were not exercised. |
| Ordinary non-integral GST billing | **NOT RUN.** The observed case was a standalone GST invoice, not ordinary billing. Standalone invoice `ALM/25-26/1` at ₹106.00 inclusive and 5% GST displayed ₹100.95 taxable + ₹2.52 CGST + ₹2.52 SGST = ₹105.99, against a displayed total of ₹106.00. The one-paise discrepancy appeared in preview and after saving. |
| Backup and Share | **PARTIAL.** The app created and listed `ALM-backup-2026-12-02-1.json`. The Android share sheet offered Quick Share, Drive, and Gmail but no local-save target. Nothing was exported. External file picking, validation, restore, and outside-copy survival were **NOT RUN**. |
| Session end and Manager visibility | **NOT RUN.** The offline trial was Owner-only; role preview was not substituted for a real session end. The release APK returned `package not debuggable` for `run-as`, so the private-file inventory and sentinel scan were not run. The 30-second Manager Stock and New Bill visibility checks were not run. |
| Receipts Browse | **PASS.** Tapping `Synthetic Customer` from Browse populated the Receive Payment customer field. No payment was posted. |

**Cleanup:** Uninstalled the test package, stopped only the run-owned emulator, and removed the scratch APKs, signing key, logs, and userdata. ADB listed no devices afterward; the original AVD configuration and source APK were unchanged. Windows runtime verification was not run.

### Fresh-emulator follow-up

Tested the unchanged arm64 release APK at `2ac15e3` (unsigned SHA-256 `10bd8c781bd3a5b6db6c83ef30fb238f835d91c079b4de8ed47b9f581cc449db`). A fresh headless `alm-trial` booted in 36.726 s; first launch and same-profile reopen took 2,300 ms and 2,017 ms, with no matched startup or crash markers.

| Check | Follow-up result |
| --- | --- |
| DEC-036 multi-piece Adjust | **NOT RUN.** Products and purchase receiving did not expose a pack-size control in this run. Receiving one Synthetic Lime packet moved on-hand from 50 to 51 packets, with fridge at 0; Adjust remained packet-only. The multi-piece hint, unchanged-full/blank-loose, changed-full/blank-loose refusal, and explicit-zero outcomes were not observed. |
| Ordinary billing | **POSTED; 18% NOT VERIFIED.** A new product at ₹12.00 posted through Owner review as bill #1: ₹12.00 item + ₹1.00 loading = ₹13.00 total, ₹0.00 paid, ₹13.00 balance. Estimate was marked “not a tax invoice.” The trial did not establish that the posted item had an 18% rate. Editing the existing Lime sell rate changed the Owner review rate, while the existing provisional catalog retained ₹118.00; the provisional/Owner rate distinction is already recorded above. |
| DEC-037 picker and restore | **PASS for valid backup.** Pushed a synthetic ALM-generated backup to Downloads and verified its on-device hash against the host copy. The native picker listed the JSON; ALM imported it as `picked-backup-1.json`. Restore showed “Restored archive: picked-backup-1.json” with 2 products, 2 customers, 0 sales, 0 receipts, and 0 GST bills. It displayed “Settings replaced from this backup; posted data reloaded from the authority” and changed the business name to Synthetic Android Rehearsal 2. |
| DEC-037 session end and Manager privacy | **NOT RUN.** The offline trial exposed no real sign-out or Manager downgrade. A ₹7.31 buy-rate sentinel was entered, but the release APK returned `package not debuggable` for `run-as`. No private-file byte scan, post-session Downloads survival check, or 30-second Manager Stock/New Bill observation was possible. |

**Standalone 5% GST source parity:** For one unit at ₹106 inclusive, the frozen HTML multiplies rate by quantity at lines 5216–5218, derives unrounded taxable and half-tax at lines 5014–5039 and 5735–5746, and independently formats the amounts at lines 4995–4998, 5084–5092, and 5756–5765. Raw taxable is ₹100.95238095 and raw half-tax is ₹2.52380952. The preview displays ₹100.95 taxable, ₹2.52 CGST, ₹2.52 SGST, and ₹106 Invoice Total; the print view shows 106.00 inclusive rate, 100.95 taxable unit rate and value, 2.52 each for CGST and SGST, 5.05 total tax in the HSN summary, and ₹106.00 Grand Total. `Math.round(106)` leaves no Round Off row. Rust's rational calculation gives the same amounts for this case, including the ₹105.99 sum of independently rounded components. No GST rounding changed.

**Cleanup:** Uninstalled the test app, removed the Downloads fixture, stopped only the run-owned emulator, and removed disposable userdata, APK copies, signing key, and other scratch artifacts. The source APK and original AVD configuration were unchanged.

### REST session check

This check used real GoTrue sign-ins against a disposable local stack on 127.0.0.1. The stack ran Postgres 17.12 with the bootstrap and all 44 migrations, PostgREST and GoTrue v2.198.0. Its credentials were generated for the run and never written to the repository. The database was seeded by `reset_and_seed_for_the_app` with synthetic `owner@alm.test` and `manager@alm.test`.

The test build was a debuggable arm64 APK built from `86693ae` outside the repository and signed with a disposable debug key (SHA-256 `1fc1df10581aa252d5d41b0698d05f1abc27daf1b8a2259190e400a14b426fdc`). It ran on a fresh headless `alm-trial` (`emulator-5580`, Android 15/API 35) with wiped scratch userdata; boot took 30 s. The run used `adb reverse` for ports 3000 and 9999. It was driven only through adb input, `uiautomator` and emulator screencaps.

Setting the development authority to `http://127.0.0.1:3000` and `http://127.0.0.1:9999` showed: "This device now uses the REST authority (development): sign in. This account's backups were removed from this device." After Owner sign-in, the header showed "owner@alm.test · Owner" and the footer "REST · 127.0.0.1:3000".

**Pack size:** No app path declares a pack above one piece. The Products form has Item name, Company / Brand, Buy Rate, Margin, Sell Rate and Reorder level ([products.rs](../phase2-local/crates/alm-app/src/views/products.rs#L95-L96)). The frozen HTML's `editProduct` has a "Pcs/Packet" field (`ALM_Business_Manager.html` lines 7637–7639, 7700 and 7802). The authority reads the pack from a `checkout_terms` row ([owner_book.sql](../supabase/migrations/20261126000000_owner_book.sql#L59)). Its `checkout_pack_sync` trigger sets `products.pack_size` ([inventory_integrity.sql](../supabase/migrations/20261209010000_inventory_integrity.sql#L99-L132)). The only writer in the repository is a test fixture ([pg_authority/mod.rs](../phase2-local/crates/alm-sync/tests/pg_authority/mod.rs#L176-L179)), so this check declared the pack with SQL on the disposable database.

| Step | Result |
| --- | --- |
| DEC-036 setup | Created "Synthetic Pack Six" in the app (buy ₹30, sell ₹60). Inserted `checkout_terms` `(3, 6, 1000, 6000)` with SQL, giving `pack_size` 6. Received Order Planner PO-001, 5 packets at ₹30: "Goods received ✓ — stock and lots updated"; SQL showed 30 pieces. Billed crate "Synthetic Loose Crate" (₹40, "4pc Synthetic Pack Six"): "Bill #1 confirmed by the REST authority (development)." SQL showed total 4000, paid 0 and 26 pieces. Stock showed "4 + 2pc". |
| DEC-036 dialog | "🔧 Adjust — Synthetic Pack Six"; "Current on-hand: 4 + 2pc. Set the counted quantity — the difference is saved to the permanent adjustment log with a reason."; "Full packets" 4; "Loose pieces" blank; "Leave Loose pieces blank to keep the current loose count. If you change Full packets, enter Loose pieces (0 if none)."; "In Fridge (display)" 0. **PASS** |
| Full 4, Loose blank, Fridge 3 | "Stock adjusted ✓"; still "4 + 2pc". SQL: 26 pieces, fridge 3, no `stock_counts` row. **PASS** |
| Full 3, Loose blank | "Enter loose pieces (0 if none)." Nothing was saved; SQL still showed 26 pieces, fridge 3 and no row. **PASS** |
| Full 3, Loose 0 | "Stock adjusted ✓"; Stock showed "3". SQL: 18 pieces; one `stock_counts` row, 4→3 packets, 26→18 pieces, pack 6, reason `count`. **PASS** |
| ₹12 at 18% | Created "Synthetic Club Soda" (buy ₹8, sell ₹12). The app has no GST field; its 18% comes from the name rule `soda` → 1800/22011010 in `gst_defaults.rs`, and SQL `gst_rate` is null. New Bill showed ₹12.00 × 2 = ₹24.00 with no tax split; ₹1.49/packet loading added ₹2.98, making the Bill Amount ₹26.98. Owner review also showed Owner total ₹26.98, then "Bill #2 confirmed by the REST authority (development)." SQL: 2 × 1200 = 2400, `loading_minor` 149 per packet, total 2698, paid 0. **PASS** |
| Sentinel receipt | Received PO-002 for 10 Club Soda packets at ₹7.31. SQL showed receipt rate 731, lot unit cost 731, and product buy, purchase-buy and average rates of 731. |
| Backup and picker | "Backup saved ✓ ALM-backup-2026-12-03-1.json" (3,328 bytes). The copy was pushed to Downloads with the same SHA-256 (`14317121…b67a`). "📂 Choose a backup file…" opened DocumentsUI, then: "Copied picked-backup-1.json into this app's backups: press ⬆ Restore on it to check and restore it." Restore showed "Restored archive: picked-backup-1.json", "4 products · 2 customers · 2 sales · 0 receipts · 0 GST bills · default reorder 5 · profile v0", and "Settings replaced from this backup; posted data reloaded from the authority." **PASS** |
| Byte-scan positive control | A `run-as` tar of all 76 app files found 100 exact sentinel matches. Both backups and the restored copy contained `"buy_minor":731` and `"rate":731`. The Owner projection WAL contained `"buy":731`, `"rate":731` and cost, receipt and quote arrays. Six outbox texts contained `lines=10:731`. SQLite typed values were 731 in `owner_buy_rates.buy`, `owner_supplier_prices.rate` and `owner_purchase_lines.rate`. |
| Sign-out | "Signed out. Sign in to continue. This account's backups were removed from this device." A scan of 70 files found 0 matches and no typed 731. Backups, restored copies, the stored credential and the sign-in marker were gone. The 12 confirmed outbox rows remained with payloads scrubbed; there were no unsent rows. The Downloads copy was unchanged. **PASS** |
| Downgrade | The Owner signed in again and made a new backup; the control scan found 28 matches. SQL then changed `owner@alm.test` in `auth.users` to Manager. The next screen showed "This account is no longer an Owner on the authority. This account's backups were removed from this device." A scan of 68 files found 0 matches. The Owner projection was replaced by an empty Manager projection, and the queued actions were discarded. The Downloads copy was unchanged. **PASS** |
| Manager privacy | `manager@alm.test` signed in as "manager@alm.test · Manager". Stock, New Bill and Customers were each read twice, 34 s apart, with no buy rate, cost, FIFO/lot, margin, profit, stock value or 7.31. Stock showed quantities and Adjust buttons but no stock-value card or Lots button. New Bill item suggestions listed names only. A scan of 74 files found 0 matches. **PASS** |

**Defects fixed:**
- On Products, the live preview dropped typed characters when typing resumed while a preview request was in flight: "Synthetic Club Soda" became "SynthetiCub Soda". `ui/glue.js` now drops a preview reply if the form was typed in after the request was sent. A new glue test reproduces the race.
- In REST mode, Owner review said "Local Owner simulation", "to the authority simulation" and "Confirm simulated sale". It now names the authority in use, such as "to be posted by the REST authority (development)", and shows "Confirm sale". A new view test covers both authorities, and the REST end-to-end Owner-review test in the server checks asserts the REST wording.

**Not fixed:** The app still has no Products field for pack size, so the Owner cannot declare pieces per packet. Adding it needs a product-entry and authority command change; DEC-035 already decides that later pack changes do not recompute earlier bills.

**Input artifacts:** On this emulator, long `adb input text` bursts dropped characters: the first API-key entry was truncated to 82 of 124 characters. The app data was cleared before any shop data existed, and long values were retyped in 12-character chunks. Values were checked against the stored setting without printing the key.

**Gates after the fixes:** Formatting and workspace Clippy passed. Workspace tests: 980 passed, 0 failed, 131 ignored. UI glue: 42 passed.

**Cleanup:** The test app was uninstalled, and the Downloads fixture and `adb reverse` mappings were removed. Only the run-owned emulator was stopped; its serial and ports were freed, and the original AVD files were unchanged. The run's three containers and network were removed, and ports 3000, 9999 and 54329 were free. The protected containers matched their earlier snapshots. Scratch APKs, the debug key, the credentials file, emulator userdata, tar copies and screenshots were deleted.

## Products: Pcs/Packet

**Gap:** The HTML's `editProduct` has Pack Size, Unit and Pcs/Packet (`packetQty`, default 1, saved as `+pq.value || 1`; `packetQtyOf` and the list's `<packSize> <uom> × <packetQty>` read it). The Rust Products form sent only item, brand, buy, sell and reorder level. The core entry, the sync request and SQL `save_product` carried no pack. A product's pack existed only in `checkout_terms`, whose `checkout_pack_sync` trigger sets `products.pack_size` and converts the packets on hand on a first declaration. Its only writer was a test fixture, so the Android REST check had to insert the row by SQL.

**Now:** Products has a Pcs/Packet field: 1 for a new product, prefilled on edit and kept while the live preview runs. The list has the HTML's Pack column; the app carries no Pack Size or Unit text, so it reads `× 6`. The save carries the pack through the core entry, the sync request (`pack=6`; omitted when absent, so queued older saves leave the pack alone), the built-in simulation and SQL migration `20261210000000`. Each path writes the pack the way checkout terms are set, with the case price at the sell rate and the piece price at the sell rate divided by the pack. No manual SQL is needed. Products stays Owner-only under the DEC-034 matrix, so a Manager sees the pack only as stock in packets and pieces.

**Validation:** The HTML keeps a blank or 0 as 1, stores decimals and negatives as typed (`2.5`, `-3`) and turns other text into 1. The app also maps blank and 0 to 1. It refuses decimals, signs and other text with "Pcs/Packet must be a whole number.": a fractional or negative pack would break piece accounting, and unreadable text would silently change a pack. SQL accepts only a whole number from 1 to 2,147,483,647.

**Change rule (DEC-035):** A product's first pack declaration converts the packets on hand into pieces, as the existing trigger and core conversion do. After that, the pack changes only while no pieces are on hand. Otherwise the pieces on hand would be read in the new pack, so the save is refused with "Pcs/Packet can only change when this product has no stock on hand (stock keeps the pack size it came in)." Earlier sales, lots, counts and receipts keep their pack.

**Tests:** core 6, built-in simulation 1, request text 1, app screens 4 and refusal wording 1. The new pgTAP file passes 25/25; differential scenario `pcs_per_packet` keeps the built-in simulation and Postgres identical, and the REST end-to-end test creates a pack of six through Products, receives five packets and sells a crate of four loose pieces: Stock reads `4 + 2pc` with no SQL insert.

**Gates:** Formatting and workspace Clippy passed. Workspace tests: 993 passed, 0 failed, 133 ignored. UI glue: 42 passed. `scripts/server_checks.sh` passed on disposable containers with every Docker call time-limited: 21 pgTAP files 718/718 and every server suite, including 17 differential scenarios and the new REST test.

## Hosted test project: 45 migrations

**Migration:** `20261210000000_product_pack_size` was applied to the hosted test project through the IPv4 session pooler. It ran in one `psql -1` transaction with its `supabase_migrations.schema_migrations` row, which stores only version and name like the 44 earlier rows. The ledger then held 45 rows, `alm_private.save_product_api` carried the Pcs/Packet step, and `authenticated` still could not call it directly. The migration left row counts unchanged. `scripts/hosted_check.sh` then passed: Auth health, REST and the migration RPC returned 200, and the RPC matched 45/45.

**pgTAP: 718/718.** All 21 files passed, including `product_pack_size` (25). Each file ran inside one transaction that:
1. enabled `alm.allow_claim_roles` locally;
2. installed pgTAP;
3. emptied every public table except `invoice_counters` and `authority_state`, restarting identities and cascading;
4. reset the invoice counter to 1 and the authority state to its defaults, with revision 0 and no crate rate;
5. ran the file;
6. rolled everything back.

Before and after, per-table row counts in `public` and `alm_private`, the authority state and the invoice counter matched exactly, and pgTAP was not left installed.

**Not run on hosted:** the reset-based conformance, differential and REST suites; app pulls; device or GUI runs. This is test-project evidence, not production or acceptance evidence.

## Hosted real-account smoke (new commands)

This run used the hosted test project at 45 migrations, with `alm.allow_claim_roles` unset, so roles came from `auth.users` at call time. Two temporary accounts were created through the Auth admin API: `hosted-owner-11fb66e3@alm.test` with `app_metadata.role` owner, and `hosted-manager-11fb66e3@alm.test` with manager. Both had a generated password that was never printed or stored in the repository. Both signed in with the GoTrue password grant (200), and their JWTs carried the matching `app_metadata.role`. Every command then went to PostgREST `rpc/<function>` the way `RestAuthority` sends it: the public key as `apikey`, the user JWT as Bearer, `x-alm-device`, and `{"p_request_id", "p_terms"}` built as `wire::command` builds them. Request and draft IDs used the app's `<account>:<device>-<n>` form. Each step was confirmed by a SQL read through the IPv4 session pooler. Product IDs were the next free IDs, 2026318735 (Pack Six) and 2026318736 (Club Soda), and the sentinel buy rate was 2917.

| Step | Request | Outcome | SQL confirmation |
| --- | --- | --- | --- |
| 2a.1 | Owner `save_product` "Hosted Pack Six 11fb66e3", buy 3000, sell 6000, pack 6 | `{"done":true}` | `pack_size` 6, 0 pieces, pack declared; `checkout_terms` 6 / 1000 / 6000 |
| 2a.2 | Owner `save_purchase_order`, 5 packets at 2917 | `{"created":2}` | PO 2, line ordered 5, rate 2917 |
| 2a.3 | Owner `receive_purchase_order`, 5 at 2917 | `{"done":true}` | 30 pieces, stock 5; lot 30 pieces, pack 6, unit cost 2917; receipt rate 2917, pack 6; buy, purchase-buy and average 2917 |
| 2a.4 | Owner `save_customer` "Hosted Customer 11fb66e3" | `{"created":2}` | `cust-2`, registered |
| 2a.5 | Owner `save_crate` "Hosted Loose Four 11fb66e3", ₹40, 4 loose pieces | `{"created":1}` | crate 1, component 4 pieces |
| 2a.6 | Owner `sell_crate` | invoice 2, quantity 0, total 4000 | sale total 4000, paid 0; line 4 pieces at pack 6; product 26 pieces, stock 4 (4 + 2pc) |
| 2a.7 | `count_stock` full 4 (unchanged), loose absent, fridge 3 | `{"done":true}` | 26 pieces, fridge 3, no `stock_counts` row, movement stayed 7, no activity row |
| 2a.8 | `count_stock` full 3, loose absent | ALM05 "invalid_terms: Enter loose pieces (0 if none)." | unchanged; no request row |
| 2a.9 | `count_stock` full 3, loose 0 | `{"done":true}` | 18 pieces, stock 3; `stock_counts` 4→3 packets, 26→18 pieces, pack 6, reason `count`; lots sum 18; movement 7→8; activity "4 + 2pc → 3 (Count correction)" by the Owner account |
| 2a.10 | `count_stock` with stale `on_hand_piece_qty` 26 (now 18) | ALM03 "stale_review" | unchanged; no request row |
| 2b | Owner `save_product` "Hosted Club Soda 11fb66e3" at ₹12 (sell 1200, pack 1), 10 packets received at 800, then `post_sale` quantity 2 at 1200 with `loading_minor` 149 | invoice 3, quantity 2, total 2698 | sale total 2698, `loading_minor` 149, paid 0; line 2 × 1200 = 2400; 10 → 8 pieces; no `checkout_terms` row; `gst_rate` null |
| 2c | Owner `import_legacy`: the authority's canonical plan for a new synthetic backup with its version set to `legacy-map-1` | ALM05 "invalid_terms: unsupported legacy mapping version" | legacy sources, manifests and records stayed 0; command requests 17 and revision 19 unchanged; no request row |
| 2d.1 | Owner and Manager `pull_changes` (null checkpoint) | both 200, checkpoint 19 | Owner control: 13 cost-type keys (`buy`, `cost`, `lots`, `margin`, `sale_costs`, `stock_value`, …), 2917 ×10, sale cost 1945 ×3. Manager (paths `catalog`, `customer_names`, `customers`, `manager`): 0 restricted keys; 0 hits for 2917, 1945, 1600 or 800; raw text had no `buy`, `cost`, `fifo`, `margin`, `profit` or `lot` |
| 2d.2 | Manager `count_stock` 3 full → 2 full + 3 loose | `{"done":true}` | 15 pieces; `stock_counts` 3→2, 18→15, pack 6; movement 11→12; activity by the Manager account (DEC-034) |
| 2d.3 | Manager `save_product` | ALM06 "denied" | product unchanged; no request row |
| 2e.1 | `post_sale` again: same request, same terms | same receipt (invoice 3, total 2698) | still one sale for the draft; sale requests 2, next invoice 4, revision 20 unchanged |
| 2e.2 | Same request, quantity 3 | ALM01 "request_conflict" | unchanged |
| 2e.3 | `count_stock` (2a.9) again: same request, same terms, snapshot now stale | `{"done":true}` | `stock_counts` 2, 15 pieces, command requests 18, revision 20 unchanged |
| 2e.4 | Same request, loose 1 | ALM01 "request_conflict" | unchanged |

**18%:** Products has no GST field, so SQL `gst_rate` stays null. The device's 18% for this product comes from the name rule `soda` → 1800 / 22011010 in `gst_defaults.rs`. The ordinary bill is a gross price: 2 × ₹12.00 plus 2 × ₹1.49 loading is ₹26.98.

**Legacy wording:** Hosted refuses with "invalid_terms: unsupported legacy mapping version", which is exactly the text that `legacy_canonical_import.test.sql` expects from local Postgres. The built-in simulation words the same refusal "invalid_terms: legacy mapping". The conformance case `import_legacy_old_map_refused` runs against both authorities and accepts any `Rejected` reason. Neither text is in the app's refusal wording table, so the app shows its fallback message for both. Nothing was changed.

**Rows added:** `public`: products 2, product_lots 4, checkout_terms 1, purchase_orders 2, purchase_lines 2, purchase_receipts 2, suppliers 1, supplier_prices 2, customers 1, crate_templates 1, crate_components 1, sales 2, sale_lines 2, sale_line_lots 2, sale_requests 1, command_requests 12, stock_counts 2, activity 7. `alm_private`: projection_log 2, projection_lists 35, projection_rows 70, all from the two pulls. The authority state went from revision 7 and movement 4 to revision 20 and movement 12, with last crate 1 and next customer 3. The invoice counter went from 2 to 4. As in the earlier smoke, these synthetic rows remain, because the authority has no delete for posted records.

**Cleanup:** Both accounts were deleted through the admin API (200). Afterwards `auth.users` held 0 rows in total, and no identities, sessions or refresh tokens remained for either account; `auth.audit_log_entries` held 0 rows before and after. The run's scratch files were deleted: driver, state file with the password, pull copies and count snapshots.

**Not covered:** app UI and device runs, two-device propagation and incremental pulls from a checkpoint.

## macOS GUI checks

These checks ran on macOS 27.0.1 in the owner's unlocked session. A scratch Swift helper drove only the ALM window through the Accessibility API: AXPress, and AXSetValue after focusing the field. It also used AXScrollToVisible for list options below the visible area, AXPress on the app's own popup menu items for `<select>` fields, and AXOpen on folders in the file panels' browser. Nothing used the mouse, keystrokes, the clipboard or screenshots, and `caffeinate -dimsu` ran only during the session. The binaries were built from `ee549ac` with `cargo tauri build --ci --no-bundle -- --locked --offline`, once with `--features dev-shop-day` and once without. A third build included the two fixes below.

### Part 1: sealed shop day (`--dev-shop-day`)

The rehearsal root was under a scratch `TMPDIR` (`alm-gui-shop-day-<token>`).

| Step | Observed against [OPENING.md](../phase2-local/rehearsal/OPENING.md) | Result |
| --- | --- | --- |
| PO 3/3 (Manager, quantity only) | "Goods received ✓ — stock and lots updated"; PO-001 Completed 3 / 3; Stock 4 packets (8 pc) | PASS |
| Bill #1 | Items ₹17.00, Loading ₹2.24, Bill Amount ₹19.24, "Posts at today's rates: ₹19.24", Paid 0, "Bill #1 posted ✓"; stock 2 + 1pc | PASS |
| ₹7 receipt | "Standalone payment recorded in the local simulation."; receivable ₹12. Lists round to rupees, so the exact 1,224 is from the backup: sale 1,924 paid 0, receipt 700 | PASS |
| Bill #2, then cancel | 1,349 paid in cash: "Bill #2 posted ✓", collected ₹20 (₹13 bills · ₹7 received), stock 1 + 1pc. "Cancel this bill": #2 CANCELLED, #1 active, no #3, collected ₹7, stock 2 + 1pc | PASS |
| Manager privacy | No stock value, Lots or buy rate; GST Sales shows "Only the owner can do this." | PASS |
| GST | "GST invoice ALM/25-26/1 saved ✓"; the invoice shows taxable 200.00, CGST 9% 18.00, SGST/UTGST 9% 18.00, Grand Total ₹ 236.00 and no IGST (UP, 09) | PASS |
| Cash close | Add Day Entry: "Cash ₹7 · Online ₹0", then "Cash difference: ₹0 · Online difference: ₹0"; "Cash book updated ✓", "30-APR-2025 — CLOSED" | PASS |
| Lot B | Owner Stock "STOCK VALUE ₹20 at FIFO lot cost"; one lot, 2 + 1pc at ₹8, "Remaining value ₹20"; Dashboard sales ₹19 = collected ₹7 + receivables ₹12 | PASS |
| Supplier | Synthetic Supplier: 1 purchase, Total Bought ₹24 | PASS |
| Backup | `ALM-backup-2025-04-30-1.json`, 2,875 bytes. It records receipt rate 800 × 3, sale 1,924 with loading 149 per packet, sale 1,349 cancelled, receipt 700 and GST 2 × 11,800 at 1,800 bp = 23,600 | PASS |
| Reopen (same token) | Every figure above was unchanged at checkpoint 8, and the backup was still listed | PASS |

**Browse listboxes:** The Customer and Item suggestion listboxes list their options and fill the form when one is picked. In the long GST form the item list opens below the visible area, so an option has to be scrolled into view first: WebKit presses at the element's position.

**GST live preview:** The totals updated while typing. Each line's Amount stayed at its last full render, though: ₹12.00 while the totals read ₹236.00. This is fixed below.

**DEC-036** used a fresh rehearsal root, because the walkthrough keeps the sealed shop for the sealed run. Products accepted "Synthetic Pack Six" (buy 30, sell 60, Pcs/Packet 6), which appeared as "× 6". The first count (Full 4, Loose 2) gave "Stock adjusted ✓" and "4 + 2pc". The dialog then read:
- "🔧 Adjust — Synthetic Pack Six"
- "Current on-hand: 4 + 2pc. Set the counted quantity — the difference is saved to the permanent adjustment log with a reason."
- "Full packets" (prefilled 4), "Loose pieces" (blank) and "In Fridge (display)"
- "Leave Loose pieces blank to keep the current loose count. If you change Full packets, enter Loose pieces (0 if none)."
- "Reason" (Count correction) and "Note"

Results:
- Full unchanged, loose blank, fridge 3: saved and kept 4 + 2pc, and the fridge read 3 on reopening.
- Full 3, loose blank: refused with "Enter loose pieces (0 if none).", and the stock stayed 4 + 2pc.
- Full 3, loose 0: saved exactly 3, and the lots read "3 on hand".

**PASS.**

### Part 2: DEC-037 native flows (normal build)

**Isolation:** The app was launched with `HOME` and `CFFIXED_USER_HOME` set to a scratch home. Tauri 2.12.7 takes its data folder from `dirs::data_dir()`, which `dirs-sys` 0.5.0 reads from `HOME`. The data root therefore appeared at `<scratch>/Library/Application Support/in.alm.trial`, and WebKit data, caches and preferences also stayed in scratch. Before and after both runs, the real `in.alm.trial` folder had the same 22-entry metadata hash. No preferences, WebKit or cache entries appeared in the real home for any test binary.

A product "Synthetic Sentinel" at buy ₹29.17 gave the sentinel 2917. After "⬇ Full Backup (.json)" ("Backup saved ✓", 2,060 bytes), a scan of the app root found 2917 in 4 files and in `owner_buy_rates.buy`.

| Step | Observed | Result |
| --- | --- | --- |
| 📤 Save a copy (`ee549ac`) | Opened the macOS share picker (AirDrop, Mail, Messages, Notes, Freeform, Copy and contact suggestions), which has no save-to-folder target. Nothing was pressed and nothing was written | FAIL, fixed |
| 📤 Save a copy (fixed) | The native Save sheet opened ("Where:", "Save As: ALM-backup-2026-12-03-1"). It started in the real Documents (Where: Documents → apple → Users → Macintosh HD), where nothing was saved. The panel's own browser was used to reach a scratch folder in `/Users/Shared`, confirmed by the Where path and a marker file. Saving showed "Saved /Users/Shared/alm-gui-save.…/ALM-backup-2026-12-03-1.json", and the bytes were identical (SHA-256 `c2d974c1…`) | PASS |
| Second Save a copy, cancelled | No "Saved" note; the folder was unchanged | PASS |
| 📂 Choose a backup file… | The Open panel listed the copy. Choosing it showed "Copied picked-backup-1.json into this app's backups: press ⬆ Restore on it to check and restore it." Restore showed "Restored picked-backup-1.json: settings replaced, posted data rebuilt from the authority ✓" | PASS |
| Session end | The simulation ends a session by changing the authority connection: "This device now uses the REST authority (development): sign in. This account's backups were removed from this device." The backups, the restored and chosen copies and the Owner projection rows were removed; the outside copy was intact | PASS |
| Byte scan after the session end | One hit was left, in `simulated-authority/journal.txt`: the built-in simulation's own authority ledger, which holds the posted records. Account files had none | FAIL (decision needed) |

The remaining hit needs an owner decision. DEC-037 removes "any other device file holding Owner-only figures", but this file stands in for the authority's ledger, which a session end does not erase on the hosted service. Removing it would wipe the simulated shop, so it was not changed.

### Defects fixed

- **GST line amounts in the live preview:** `gst_live` now re-renders the `gst-lines` fragment (every line and the totals), and each line input keeps a stable id so focus and caret survive the swap. The regression assertions in `gst_live_is_registered_and_refreshes_the_rendered_lines_and_totals_without_saving` check the live line amount ₹236.00 and the ids. On the fixed build, the line Amount followed the typing: ₹62.50, then ₹125.00, then ₹236.00, with the totals ₹200.00 / ₹18.00 / ₹18.00 / ₹236.00.
- **📤 Save a copy on desktop:** The backup button carries `data-save`, so outside Android it opens the native save dialog even where Web Share exists. Bill images and exports keep Web Share, and Android keeps its bridge. The glue test now requires the save command and the "Saved" note when Web Share is available.

**Gates:** Formatting and workspace Clippy (`-D warnings`) passed. Workspace tests: 993 passed, 0 failed, 133 ignored. UI glue: 42 passed.

**Not covered:** The sealed day ran on the `ee549ac` build, before the fixes. The backup-save change was not run on Windows. Sign-out against a live REST stack was not run; the simulation's session end was the authority change.

**Cleanup:** Every app instance was closed through its own window, and `caffeinate` was stopped. The scratch directories, including the `/Users/Shared` folder, were removed. No containers were created.

## OPEN-013 audit

Audited every item listed across the dated `OPEN-013` blocks in `docs/OPEN.md` (`66dfcfe` through `fe5db4e`) against `56e40a4` and `ALM_Business_Manager.html`. `docs/OPEN.md` was left untouched for the reviewer.

| Item | Class | Evidence (`code`, `test`, `HTML`) | Fix |
| --- | --- | --- | --- |
| Modals shown inline (customer ledger, Cash Book, stock lots) | CLOSED | `views/widgets.rs:22–28`, `views/customers.rs:167,222`, `views/cashbook.rs:188`, `views/stock.rs:117–123,202–208`, `ui/glue.js:19–24`; `screen_tests.rs:970`, `glue-behaviour.test.cjs:126`; HTML `1519–1560` | — |
| Display dates ISO instead of `dd-Mon-yyyy` | CLOSED | `BillDate::display` across `views/{sales,customers,cashbook,stock,purchases,counter,dashboard,gst_sales,reports,sale_edit}.rs`; `billing_tests.rs:300`; HTML `408–415` | — |
| Cash Book difference updates only on Check | CLOSED | `views/cashbook.rs:161,192–220`, `cashbook.rs:31–35`, `ui/glue.js:180–205`; `screen_tests.rs:970`, `glue-behaviour.test.cjs:156`; HTML `8605–8637` | — |
| Customers "Only Due" rounded vs raw `balance > 0` | CLOSED | `customer_book.rs:30–31,120`, `projection.rs:428`, `views/customers.rs:28–29`; `customer_book_tests.rs:107`, `screen_tests.rs:59`; HTML `7154` | — |
| Negative opening balances (advances) | CLOSED | `customers.rs:133–135`, `views/customers.rs:189`; `screen_tests.rs:132`; HTML `7241–7265` | — |
| Reorder / Godown / Rate List clipboard & toast | CLOSED (toast fixed) | `views/nav.rs:131,134,140`, `copy.rs:14–39`, `ui/glue.js:63–85` (`data-copied` added for Reorder/Godown); `screen_tests.rs:970`, `glue-behaviour.test.cjs:252`; HTML `8413–8427,11120–11131` | `733408b` |
| Dashboard deltas, charts, percentages, top lists | CLOSED | `views/dashboard.rs:18–26,58–204`, `views/dashboard/charts.rs:13–98`; `screen_tests.rs:1556`; HTML `2689–2984` | — |
| Posted bill edit adds line instead of in-place edit | CLOSED | `edit.rs:276`, `views/sale_edit.rs:13–56`, `billing.rs:196`; `mixed_bills.rs:208`, `restart_tests.rs:588,1022`; HTML `4137–4202` | — |
| Products live "buy keeps margin" recalculation | CLOSED | `product_list.rs:88–117`, `products.rs:77–106`, `views/products.rs:103`; `product_list.rs:272`, `screen_tests.rs:928,1673`; HTML `7687–7694` | — |
| Reports "Other Expenses" column | CLOSED | `views/reports.rs:30,38,46`; `screen_tests.rs:894`; HTML `8750,8794` | — |
| Autocompletes (New Bill, Receipt, Godown, GST) | CLOSED | `views/{bill,receipt,godown}.rs`, `views/gst_sales/form.rs`, `bill_entry/search.rs`, `copy.rs`; `billing_tests.rs:152`, `screen_tests.rs:1618,1782`; HTML `3479,5860,5332` | — |
| New Bill customer picker sub-lines & balance/mobile note | FIXABLE (fixed) | `bill_entry/search.rs:9–61`, `bill_entry.rs:82–100`, `views/bill.rs:14–30,240–295`, `views/icons.rs:44`; `bill_entry/tests.rs:255`, `device_tests.rs:642`; HTML `3479–3515` | `733408b` |
| Crates component picker native `<select>` vs autocomplete | FIXABLE (fixed) | `views/crates.rs:97–115`, `crates.rs:15–70`, `copy.rs:97–125`, `session_policy.rs`, `lib.rs`; `restart_tests.rs:732`, `screen_tests.rs:1782,2100`; HTML `10217–10239` | `733408b` |
| Order Planner New PO supplier plain input vs autocomplete | FIXABLE (fixed) | `views/order.rs:110–115`, `copy.rs:127–150`, `session_policy.rs`, `lib.rs`; `screen_tests.rs:1782,2100`; HTML `6542–6563` | `733408b` |
| Rate List print / PDF / WhatsApp actions | CLOSED | `views/nav.rs:134`, `render.rs:252–269`, `copy.rs:112–123`, `outputs/platform.rs:75–101`; `screen_tests.rs:855`, `outputs/platform/tests.rs:144`; HTML `11300–11311,11524–11544` | — |
| PO "Close remaining" | CLOSED | `views/purchases.rs:93–100`, `purchases.rs:100–120`, `close_remaining.rs:10`; `screen_tests.rs:718`; HTML `7009` | — |
| Bill image canvas layout vs full-invoice HTML-to-PNG | CLOSED (layout) / OWNER (renderer) | Layout uses `invoice_image.rs:21,203` (`outputs.rs:77`); `screen_tests.rs:1036`, `total_invariant_tests.rs:454`; HTML `4718–4767` (`htmlToPNG` vs Rust display-list renderer) | — |
| Bill image Pack, MRP savings, customer contact, italic | CLOSED (italic/contact/seeded) / OWNER (authority Pack/Unit/MRP) | `image.rs:9–22` (`NotoSans-Italic.ttf`), `bill_image_details.rs:19–85`; `image.rs:265`, `bill_image_tests.rs:117`; `views/products.rs:84–109` & `20261210000000_product_pack_size.sql` lack text pack/UOM/MRP | — |
| Backup Restore read-only vs replacing live billing | OWNER | `backup.rs:113–135`, `views/backup.rs:40`; `batch4.rs:131`, `restart_tests.rs:1468`; HTML `10021–10058` | — |
| Full Settings cards & fields | CLOSED | `views/settings.rs:59–161`; `settings_tests.rs:9`, `screen_tests.rs:1084`; HTML `8981–9400` | — |
| Android keyboard autocomplete placement | CLOSED | `ui/glue.js:209–224`, `ui/alm.css:174`; `glue-behaviour.test.cjs:289` | — |
| Deleting a product that appears on posted bills | OWNER | `product_delete.rs:13–40`, `20261209040000_purchase_and_day_integrity.sql:20–28`, `refusals.rs:56`; `conformance/mod.rs:462`, `boundary_integrity.test.sql:13–14`; HTML `7769–7781` | — |
| Server SQL rules vs core fixtures | CLOSED | `differential_postgres.rs` compares `LocalAuthority` and Postgres across batches, crates, mixed bills, pieces, counts, and imports | — |
| Crate sales via authority / Owner screens via REST | CLOSED | `device.rs:144–214`, `20261126010000_crate_sale.sql`; `differential_postgres.rs:558`, `rest_e2e.rs:142`, `restart_tests.rs:516` | — |
| Customers list mobile/address; crate picker catalog; stock adjust dialog | CLOSED | `views/customers.rs:87–120`, `views/crates.rs:75–90`, `views/stock.rs:155–209`; `screen_tests.rs:1700,1726`, `restart_tests.rs:732` | — |
| Activity Log + local `en-IN` time + `restore`/`sync` entries | CLOSED | `views/settings/hosted.rs:74–104`, `projection.rs:559–580`, `backup.rs:130`, `device.rs:394`; `restart_tests.rs:830,1490`, `device_tests.rs:599`; HTML `9365–9370` | — |
| Clear All, Cloud Sync, Google Sheets, Connect Backup Folder + `clear`/hosted `sync` logs | OWNER | `views/settings/hosted.rs:21–71,106–111` (disabled); `settings_tests.rs:40`; HTML `9394,9660–9988` | — |
| Crate bills in Sales (edit/cancel/image), crate rows & mixed bills on New Bill | CLOSED | `views/sales.rs:158–208`, `views/bill.rs:62–113`, `bill_entry/crate_row.rs`, `20261128000000_mixed_bills.sql`, `20261201000000_crate_only_bills.sql`; `restart_tests.rs:588,911,1022`, `mixed_bills.rs:98,285`; HTML `3640,3755` | — |
| Manager New Bill catalog, customer picker & legacy file picker | CLOSED | `device.rs:77–119`, `bill_entry/search.rs`, `views/legacy.rs:119`, `file_pick.rs:69–168`; `device_tests.rs:506,642`, `screen_tests.rs:1994`, `glue-behaviour.test.cjs:374` | — |
| DEC-035 fractional crates, header role/authority, crate-row/piece totals, empty-row toast, verbatim URL/email/code inputs, Owner review product name | CLOSED | `new_bill.rs:69–157`, `views/nav.rs:150–170`, `crate_checkout.rs:228–240`, `bill_entry.rs:51–59`, `views/widgets.rs:94–106`, `views/drafts.rs:78–84`; `total_invariant_tests.rs:278–453`, `screen_tests.rs:2057`, `refusals/tests.rs:241`, `field_attribute_tests.rs:38`, `rest_e2e.rs:689` | — |

**Gates (post-fix, offline):**
- `cargo fmt --all -- --check`: pass.
- `cargo clippy --locked --offline --workspace --all-targets -- -D warnings`: pass.
- `bash ./scripts/ui_checks.sh`: 42 passed, 0 failed (`tablet-parity.test.cjs` skipped without Chrome).
- `cargo test --locked --offline --workspace --exclude alm-app`: 793 passed, 0 failed, 126 ignored (Postgres/PostgREST integration suites require disposable local services).
- `cargo test --locked --offline -p alm-app`: 202 passed, 0 failed, 7 ignored (combined workspace: 995 passed, 0 failed, 133 ignored).
- `cargo test --locked --offline -p alm-app --lib --features dev-shop-day shop_day`: 4 passed, 0 failed.
- Desktop `--features dev-shop-day` GUI rerun: NOT RUN here (changes verified via unit/UI gates above).


## macOS shop day on the OPEN-013 build

**Shop day: PASS.** A `dev-shop-day` release build of `e10654e` ran the sealed day through the app's own window, using macOS Accessibility only. Every figure matched `OPENING.md` and was unchanged after reopening with the same token: bill #1 at 1,924 paise, the 700 receipt leaving 1,224, bill #2 at 1,349 then cancelled, GST 23,600 / 20,000 / 1,800 / 1,800, cash close 700, lot B at 5 pieces worth 2,000, supplier 2,400 on one order, and the backup at 800 per packet.

**`733408b` changes, in a separate rehearsal: PASS.** Customer suggestions and the balance note show the mobile or the amount due. The crate component and Order Planner supplier pickers work through Browse. An unknown crate item is refused with "Unknown item." and the form keeps what was typed. The GST line amount follows the totals. Copying to the clipboard was not tried.

**Gap found:** New Bill has no walk-in customer choice; see [OPEN-013](OPEN.md#open-013-app-screen-departures-from-the-html).

**CI:** `alm-app builds` failed on `cc9a1bf` because Maven Central answered 429 while Gradle was downloading Kotlin. The Android job passed when run again on `e10654e`.

## Walk-in cash sales

New Bill now offers the HTML's walk-in customer, "🚶 Local - Neighbor (Cash)" with the sub-text "walk-in" (L3480–3492), first in the customer suggestions for the Owner and the Manager. The query is trimmed and lowercased, as in the HTML, and the list stays at 40 options. Picking it stores a typed customer, "Local - Neighbor", which survives save, reopen and restart. When no listed customer is picked, the header shows the HTML's "New / cash customer (not in list)" (L3514, also on a blank bill, L3610).

**Rule:** The core's existing walk-in rule applies unchanged: the exact name, no customer ID, paid in full, nothing due and no customer ledger or balance. The Owner review and the Manager's Post prefill the paid field with the bill total and note "Local - Neighbor is a walk-in cash bill: paid in full, no udhaar." Any other amount is refused with "Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid." Any other typed name is still refused. A listed customer named "Local - Neighbor" has an ID, so it stays a named credit bill on its own ledger.

**Before this change:** Core posting checked every customer against the directory and took a named payment. SQL (`post_piece_sale_body`, the live body behind `post_sale`) refused any bill without a listed customer. The owner book always reported a named payment, and cancelling required a named, part-paid bill.

**Changes on each path:**
- **Core** (`OwnerPosting::prepare`): a walk-in skips the directory check and takes `ProposedPayment::WalkInCash`. Crate rows on a walk-in are refused ("A Local - Neighbor bill holds items only: bill crates to a listed customer."). Cancel and restore move the ledger, the cash and the stock but no balance. The sales CSV names the walk-in. Editing a walk-in stays refused.
- **LocalAuthority:** follows the core.
- **SQL:** migration `20261223000000_walk_in_cash_sales` patches four live function bodies, each at one seam that must be found exactly once:
  - posting accepts the walk-in paid in full, items only;
  - the owner book reports `walk_in` with no customer balance;
  - cancel and restore accept a fully paid walk-in;
  - `edit_sale` refuses a sale with no customer. Its mixed-bill path had let a walk-in be edited above its amount paid.
- **Wire and codec:** unchanged. A walk-in sale keeps the request text `customer=t:Local%20-%20Neighbor` and sends no `customer_id`, so queued requests replay byte for byte.

Sales, the Counter (tag Cash), the Dashboard, Reports, the Cash Book (the sale counts as cash), Customers, the bill image, the estimate and backup/restore all read the walk-in bill. A Manager's pull holds no Owner book or costs.

**Tests:**
- core 7;
- conformance `walk_in_sale_lifecycle` on LocalAuthority, Postgres and REST;
- differential `walk_in_cash_sales`;
- codec 1;
- pgTAP `walk_in_cash_sales` 22/22: both roles, part paid, unpaid, overpaid, wrong case, another name, crate rows, replay, conflict, cancel, restore, edit refused, the namesake, the Manager pull;
- app 5;
- REST end to end 1, now listed in `server_checks.sh`.

No existing test changed.

**Gates:** Formatting and workspace Clippy (`-D warnings`) passed. Workspace tests: 1,009 passed, 0 failed, 137 ignored. That run used `ALM_SKIP_PERF=1` because the one-minute load was 20.67. UI glue: 42 passed. `scripts/server_checks.sh` passed on disposable containers, with every Docker call time-limited: 22 pgTAP files 740/740 and 147 server Rust tests; the script disabled its own timing bounds at load 20.43. CI on `3f30d94`: server checks, app builds and the Windows build all succeeded.

**Hosted, 2026-12-22: NOT RUN.** The hosted test project's API and database hostnames no longer resolve, and the IPv4 pooler answers "tenant/user … not found". Other hosts resolve. `scripts/hosted_check.sh` returned 000 for Auth, REST and the migration RPC. Migration `20261223000000` is therefore not applied on hosted, and the hosted ledger is unchanged at 45.

**Owner questions** (the HTML does these; the core rule forbids them, so they are not implemented):
1. Part payment on a walk-in. The HTML takes any amount and shows the bill's own balance (L6112).
2. A bill to any other typed name, not in the list (HTML "New / cash customer").
3. Crate rows on a walk-in bill.
4. Editing a walk-in bill. In the HTML the amount paid stays as entered, so an edit leaves a due or an overpayment.
5. A walk-in paid online. The HTML label says "(Cash)", but its payment mode can be changed.

**macOS GUI (`ebaf335`): PASS.** A `dev-shop-day` release ran in its own window, driven through the Accessibility API only. Stock came from the received PO.
1. **New Bill:** a blank bill shows "New / cash customer (not in list)". The first suggestion is "🚶 Local - Neighbor (Cash)" with the sub-text "walk-in". The choice survived saving draft 1 and reopening it.
2. **Manager:** Amount paid was prefilled at 13.49 with "Local - Neighbor is a walk-in cash bill: paid in full, no udhaar." Paying 5.00 was refused with "Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid.", and nothing posted. Paying 13.49 gave "Bill #1 posted ✓".
3. **Sales and cash:** Sales shows #1 as Local - Neighbor, Cash, ₹13. The Cash Book system total is "Cash ₹13 · Online ₹0". Customers is unchanged: 1 customer, ₹0 receivable. Cancelling moved stock 3 → 4 and cash to ₹0; restoring moved them back to 3 and ₹13.
4. **Reopen:** after reopening with the token, every figure was unchanged.
5. **Owner:** reviewing a second walk-in prefilled 24.00 and refused 10.00 with the same text. Confirming gave "Bill #2 confirmed in the local simulation.", and system cash reached ₹37 from 2 bills.

**Defect found and fixed (`9a26f0d`):** Sales offered Edit on a walk-in bill. Its Save refused with the unrelated "This bill can't be priced as entered — check its items and crates." Now:
- Sales shows no Edit when the core's `is_walk_in` holds. Estimate, Image, Cancel and Undo stay, and a listed customer named "Local - Neighbor" keeps Edit.
- Opening or saving an edit on a walk-in is refused on the device, before anything is sent, with "A Local - Neighbor bill can't be edited: cancel it and bill again." The wording is the same in the simulation and over REST.
- Tests: two app tests (both roles, and the namesake), plus the REST end-to-end walk-in test, which checks the Sales row and the refusal.
- No SQL change.

Gates: fmt and Clippy passed; workspace tests 1,011 passed, 0 failed, 137 ignored, with `ALM_SKIP_PERF=1` at load 22.88; UI glue 42.

**Hosted, 2026-12-23:** The project was resumed with its data intact at 45 migrations. `20261223000000` was applied in one transaction with its ledger row, and `hosted_check` matched 46/46. pgTAP passed 740/740 across 22 files, each run in a rolled-back transaction, and row counts were identical before and after. The first run gave 729, with `incremental_pull`, `piece_projection` and `projection_history` failing: the test reset did not clear the sync history in `alm_private.projection_log`, `projection_lists` and `projection_rows` left by the earlier real-account pulls. Clearing those tables inside the rolled-back transaction gave 740/740. No product code changed for this.

**Android (`46a61b9`):** A release APK was signed with a disposable key outside the repository. It ran on a headless `alm-trial` emulator (Android 15, API 35) with fresh disposable userdata, driven by adb and uiautomator only. The run used the offline trial in the built-in simulation; it opens as "trial · Owner" and can switch to Manager.

| Check | Observed | Result |
| --- | --- | --- |
| Walk-in first, tappable | "🚶 Local - Neighbor (Cash), walk-in" above "Synthetic Customer, 90000 00001" and "Synthetic Market". Tapping it filled "Local - Neighbor" | PASS |
| Note | "New / cash customer (not in list)" on a blank bill and after picking. It survived saving draft 1, "＋ Fresh Bill" and "Open #1" | PASS |
| Prefilled amount (Manager) | "Posts at today's rates: ₹120.50", "Paid ₹" 120.50, "Local - Neighbor is a walk-in cash bill: paid in full, no udhaar." | PASS |
| Part payment | 50.00 refused with "Local - Neighbor is a walk-in cash bill: enter the full bill amount as paid."; Sales still 0 bills | PASS |
| Full amount | "Bill #1 posted ✓". Sales: #1 Local - Neighbor, Cash, ₹121. Cash Book system total "Cash ₹121 · Online ₹0 — from 1 bills/receipts" | PASS |
| Sales actions | "🖨 Estimate 🖼 Image Cancel", with no Edit for the Manager or the Owner | PASS |
| Cancel (Manager), Undo (Owner) | Cancel: "#1 CANCELLED", Synthetic Lime 49 → 50, cash ₹0 "no records", receivable ₹0, 2 customers. Undo: active again, stock 49, cash ₹121 | PASS |
| Force-stop and reopen | "trial · Owner", checkpoint 3: #1 Local - Neighbor active, ₹121 collected, stock 49, cash ₹121 | PASS |
| Owner posting a walk-in through review | not done on Android; the macOS check covers it | NOT RUN |

For that run the emulator was rotated to portrait to reach Stock, because a swipe in the side menu did not seem to scroll it. A later measurement on the same APK showed that the landscape menu does scroll (see below). The New Bill preview shows ₹118.00 against "Posts at today's rates: ₹120.50": the existing difference between the provisional rate and today's rate, not new. No new defect.

Cleanup: the app was uninstalled, and only this emulator was stopped. The APK copies, the key, the userdata and this run's Gradle and Kotlin daemons were removed. The original AVD files are unchanged.

**Side menu on the tablet, measured (2026-12-23, the same `46a61b9` APK; `94ef395` changes docs only).** A fresh headless `alm-trial` ran with disposable userdata and key, driven by adb and uiautomator. The screen is 2560×1600 at density 320.
- **Landscape:** the WebView is 2560×1488 px (CSS 1280×744), between the status bar (0–48) and the navigation bar (1536–1600). The menu's own `overflow-y:auto` scrolls: a slow swipe inside it moved the items while the brand stayed put. At first only Counter through Suppliers are fully visible, with Stock a 2 px sliver at the edge. Scrolled to the end, Settings sits at 1334–1430, above the footer (1478–1510) and above the system bar.
- **Every item:** Counter, New Bill, Owner review, Sales, Receive Payment, Purchase Orders, GST Sales, Cash Book, Customers, Products, Crates, Suppliers, Stock, Godown, Reorder, Order Planner, Rate List, Dashboard, Reports and Settings were each scrolled into view, tapped, and opened their screen (Reorder's title is "Reorder Planner"). The tapped item stayed in view at the same place afterwards: the menu keeps its scroll position and does not jump.
- **Font scale 1.3, landscape:** the menu starts at 214 and the footer text at 1468. All 20 items were reached, tapped, opened their screen and stayed in view. Owner review was confirmed separately, because the first read caught the screen mid-render.
- **Portrait:** the WebView is 1600×2448 px (CSS 800×1224). All 20 items fit without scrolling, with Settings at 2302–2400 above the footer (2438) and the navigation bar (2496). All 20 opened their screen.
- **Manager, landscape:** the same 20 items. All were reached, tapped and stayed in view; Owner-only items open their screen with "Only the owner can do this."

The earlier "clips the side menu" note was wrong: nothing is out of reach, so no code changed. The emulator, the APK copies, the key and the userdata were removed.

## Product details, loose pieces and typed rates

Implements [DEC-038](DECISIONS.md#dec-038-screen-departures-from-the-html-open-013) (dead Settings controls, empty shop details on the bill image) and [DEC-039](DECISIONS.md#dec-039-product-details-loose-pieces-and-rates-on-new-bill). Synthetic development data only.

**Settings (DEC-038):** Cloud Sync, Google Sheets, Connect Backup Folder and the Danger Zone's Clear All are removed with their markup, their only helpers and their inert hint text. Data Safety now lists only the device database and the on-device backups. The REST connection, Backup & Restore, exports and the activity log are unchanged. The tests that pinned the inactive cards now assert that they are absent.

**Bill image (DEC-038):** With no shop mobile set, neither the shared full-invoice PNG nor the canvas layout prints "Mob:". The estimate already printed FSSAI and GSTIN only when they are set, and the tagline and address lines draw nothing when empty.

**Products (DEC-039):** The form has Pack Size, Unit, Pcs/Packet and MRP ₹ (HTML L7628–7700), prefilled on edit. A new product starts with the Unit "ml", as in the HTML. The list shows `500 ml Bottle × 6` and `₹12.5` or `—` (L7532–7535).
- MRP is exact rupees: blank means not set, and negative or sub-paisa values are refused with "MRP must be an amount in rupees (0 or more), or blank."
- The core, the built-in simulation and SQL (`products.pack_label`, `uom`, `mrp_minor`) store all three.
- The request text and wire add `label=pack:uom:mrp` and `"label"` only when sent. An older queued save replays byte for byte and leaves the stored values alone.

**Piece price:** It was `round(sell ÷ pack)` and is now the MRP, or 0 while none is set. The only readers are `review_checkout`'s Piece lines, the dashboard's checkout prices and the frozen checkout snapshots. Posted bills keep their stored prices, so no posted value changes.

**Where the HTML reads them:**
- the bill image's Pack, MRP and "You saved" (each line's snapshot);
- the receive form (the PO view's Pack and MRP) and the PO print;
- the Rate List picker and print (`500 ml Bottle ×6`, `₹12.5`);
- the workbook's Products sheet and the Sales CSV Pack cell (through the archive);
- the crate component suggestions (`MRP ₹12.5`) and the crate suggested price (a Piece component at the MRP, falling back to the earlier crate-only piece MRP);
- the GST item fill (`p.sellRate || p.mrp`).

**Posted lines:** Each posted line keeps the pack text, unit, MRP and pack size it was sold with. This covers the core's `PostedLineItem.label` and the SQL `sale_lines.pack_label`, `uom`, `mrp_minor` and `pack_size`, and carries through the owner book `items`, the archive lines and `line_labels`. Bills posted before this have no snapshot and show no Pack or MRP; nothing is filled in from the current product. Older archives keep taking the MRP from the product, as they did.

**New Bill (DEC-039):** Each ordinary line has the HTML's MRP, Pcs/Pkt, Packet/Piece select and an editable rate (L3684–3750, `fillItem` L3994–3999).
- Changing the unit resets the rate to that unit's default: the sell rate for a Packet, the MRP for a Piece.
- A rate typed in the box is kept as typed, even when it equals the default. A cleared box goes back to the default.
- A Piece line with no MRP, or an MRP of 0, cannot be priced or saved until a rate is typed: "Enter a rate for the Piece line: this item has no MRP to sell a piece at."
- A typed 0 posts as a free line, as the HTML's `rate: +li.rate || 0` does. A negative or overflowing typed rate is refused.
- The GST split is left out of the preview once any line has its own unit or rate, because the split prices every line of a product alike. The bill total is unaffected.
- The unit and typed rate survive save, reopen and restart (`provisional_draft_line_terms`, created on older draft files too) and the pending Owner approval (outer prefix `12|`, unused by earlier snapshots).

**Posting:**
- The request marks a line `:pc` or `:typed` in its text and `"piece"` or `"typed"` in its JSON, only when set. Earlier queued requests therefore replay byte for byte.
- A typed rate posts as typed for both roles. An untouched rate must still be the current price (the MRP for a Piece), or the post is refused as a stale review, as before.
- SQL `post_piece_sale_body` checks the typed rate (never negative, no line overflow) and the Piece MRP. Refusals name no cost.
- Stock, FIFO, cost and movements are kept exactly in pieces. Loading is charged per packet with DEC-035's per-bill rounding.
- Edit keeps each line's unit (SQL `edit_mixed_sale_body`). Cancel and restore move the exact pieces.

**Pulls:**
- Both roles' pulls carry the product label in `catalog` and `products`, the piece flag and frozen `line_packs` on book sales, and the line snapshots.
- A Manager's pull still holds no cost, buy rate, FIFO lot or allocation.
- A device projection file from before the label tables gains them and is rebuilt from the authority on its next pull, for either role.

**Migration:** `20261224000000_product_details_and_loose_pieces` adds the columns and `alm_private.sale_line_terms`. It patches six live function bodies, each at seams that must be found exactly once: `save_product_api`, `post_piece_sale_body`, `edit_mixed_sale_body`, `owner_book_before_pieces`, `pull_projection_body` and `pull_projection_api`. The seams were read from a fully migrated disposable database. No earlier migration changed.

**Tests:**
- core 11 (`tests/dec039_loose_pieces.rs` 9, the pending snapshot 1, the empty mobile 1);
- request text and wire 2;
- draft file 1;
- device projection upgrade 1;
- conformance `loose_pieces_and_typed_rates` (LocalAuthority and Postgres);
- differential `loose_pieces_and_typed_rates`;
- pgTAP `product_details_loose_pieces` 35/35;
- app 5 (`dec039_tests.rs`) and refusal wording 1;
- glue 1;
- REST end to end `loose_pieces_and_typed_rates_post_through_rest`, now in `server_checks.sh`.

The core test covers a pack of six at ₹12.50 MRP with 4 loose pieces sold: 26 pieces left; cost 4/6 of ₹30 = ₹20; profit ₹30; loading 4/6 × ₹1.49 = ₹0.99; cancel and restore exact. It also covers a typed rate for each role, the stale untouched price, a Piece without an MRP and the Manager pull with no cost.

**Changed expectations:**
1. `settings_tests`, `field_attribute_tests`: the removed controls are asserted absent (DEC-038).
2. The trial bill PNG height in `screen_tests`, 1166 → 1154 px: no "Mob:" line (DEC-038). It then goes to 1044 px: the line's MRP savings now use its stored Pcs/Packet, 1 for the seeded Lime (the directory's 24 was display only), so no "You saved" box shows.
3. The `batch3` PNG height, for the same two reasons: 1274 → 1242 → 1132 px.
4. `pcs_packet.rs` (4 asserts) and pgTAP `product_pack_size` (4 asserts): the piece price is 0 without an MRP, instead of sell ÷ pack.
5. `product_rename_operational`, `dead_stock_tests/history`: a posted line carries its label snapshot.
6. `bill_entry/tests`: the rate is an input box showing `59.00`.
7. `products_pack_tests`: the Pack cell is `packSize + " " + uom + " × 6"`.
8. The crate autocomplete test: a Manager now sees `MRP ₹6`, not a cost, and it is still checked to show no buy rate.
9. The Rate List screen test: the picker's Pack column.
10. `manager_projection_tables` and six Manager draft-file schema allowlists (`common/manager_sqlite.rs`, `crate_checkout/sqlite_records.rs`, `fifo.rs`, `sqlite_restart.rs`, `sqlite_restart/customer.rs`, `sqlite_restart/reconnect.rs`): the new cost-free tables.

No test was deleted, ignored or weakened.

**Gates (offline cargo, from `phase2-local`):**
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: 1,034 passed, 0 failed, 141 ignored. The one-minute load was 5–8, so `ALM_SKIP_PERF` was not set.
- `scripts/ui_checks.sh`: 43 passed (`tablet-parity.test.cjs` skipped without Chrome).
- `scripts/server_checks.sh`: passed on disposable loopback containers, with every Docker call time-limited. 23 pgTAP files passed 775/775, and 152 server Rust tests passed, including 19 differential scenarios and the new REST test.

**Not run:** the hosted project (the migration is not applied there), the macOS and Android GUIs, and the Chrome tablet-parity check. *Superseded on 2026-12-24 for the hosted project, Android (partly) and tablet-parity: see the follow-up below. The macOS GUI is still not run.*

**Owner questions:**
1. A Manager may type a rate (the reviewer's recommendation under DEC-039). Confirm, or restrict typed rates to the Owner.
2. A typed 0 posts a free line, as the HTML does. Confirm, or refuse a 0 rate.
3. Existing `checkout_terms.piece_minor` values on hosted stay at sell ÷ pack until the product is next saved. Nothing prices from them now. A migration could reset them to the MRP if wanted.
4. The PO supplier print and the Rate List header still print "Mob:" with an empty mobile, as the HTML does. DEC-038 named the bill image and the estimate. *Done in `d73d893`, below.*

### Follow-up, 2026-12-24

**Empty shop details (DEC-038, `d73d893`):** The Rate List header and the supplier PO print no longer show "Mob:" when no shop mobile is set. An empty tagline (Rate List) or address (PO print) also leaves nothing behind. With every detail set, both print as before, and the frozen PO golden still matches. One case differs: with a mobile but no tagline, the Rate List line is now "Mob: …" instead of " · Mob: …". Tests: `dec038_supplier_print_leaves_out_empty_shop_details` (new), and the Rate List test now covers a mobile, no mobile, and neither detail.

**Android, partly run:** Release APKs were signed with a disposable key outside the repository. They ran on a headless `alm-trial` emulator (Android 15, API 35) with disposable userdata, driven by adb and uiautomator only. The run used the offline trial as Owner, in landscape unless stated. It was stopped early because the emulator used too much of the Mac's memory. The checks still to run, with steps and expected figures, are in [ANDROID_PENDING](ANDROID_PENDING.md).

| Check | APK | Observed | Result |
| --- | --- | --- | --- |
| Settings | `d73d893` | No Clear All, Cloud Sync, Google Sheets or Backup Folder. "💾 BACKUP & RESTORE", "⬇ Full Backup (.json)", "📂 Choose a backup file…", "📊 Export Excel (.xls)" and "⬇ Sales CSV" remain | PASS |
| Products | `d73d893` | "Dec Juice saved ✓". The list shows DecCo, "200 ml × 6", MRP ₹15, Buy ₹60, Sell ₹72, Margin 20.0%. Edit is prefilled: 200, ml, 6, 60.00, 12.00, 72.00, 15.00 | PASS |
| Negative MRP | `d73d893` | −5 refused: "MRP must be an amount in rupees (0 or more), or blank." | PASS |
| Typing a price | `d73d893` | In Products, clearing Sell Rate and typing 72 gave 720.00 | FAIL, fixed in `805edb7`; not rechecked on Android |
| PO and receipt | `d73d893` | PO-001 for 5 Dec Juice and 3 Plain Snack, ₹360. "Goods received ✓ — stock and lots updated", Completed, 8 / 8. Stock Value ₹5,380 | PASS |
| PO print preview, no shop mobile | `d73d893` | Shop name, address, PO number and lines, with no "Mob:" | PASS |
| New Bill, landscape | `d73d893`, `da3e9b3` | The row shows MRP 15, Pcs/Pkt 6, Packet, Rate 72.00, Qty 1 and ₹72.00. Nothing is cut off or overlapping, and every control is at least 48 px | PASS |
| Sell 4 pieces | `d73d893` | Choosing Piece makes the rate 15.00; 4 pieces are ₹60.00. Review: "4 pc", ₹15.00, "Owner total ₹60.00". "Bill #1 confirmed in the local simulation." Sales: ₹60, 0.67 pkt, Est. Profit ₹20. Stock: "4 + 2pc", ₹5,340 | PASS |
| Cancel | `d73d893` | "#1 CANCELLED", Sales ₹0. Stock is back to 5 and ₹5,380 | PASS |
| Piece with no MRP | `d73d893` | Totals: "Totals unavailable: Enter a rate for the Piece line: this item has no MRP to sell a piece at." Save is refused with the same sentence. With 9 typed, 2 pieces are ₹18.00 | PASS in the draft; posting NOT RUN |
| Typed rate as Owner | `d73d893` | 14 on a Piece line, 4 pieces: ₹56.00 in the saved draft | Posting NOT RUN |
| Draft kept | `d73d893` | Draft #2 after a force-stop and an emulator restart: Piece 14.00 × 4 = ₹56.00, Piece 9.00 × 2 = ₹18.00 | PASS |
| New Bill, portrait | `d73d893` | The page was wider than the screen: amounts, Set, ×, ＋ Add Item, the totals and Save were cut off | FAIL, fixed in `da3e9b3` |
| New Bill, portrait | `da3e9b3` | Everything fits, but the "PCS/PKT" header ran into "UNIT" | FAIL, fixed in `a0318fe`; not rechecked on Android |
| Manager: typed rate, no costs shown | none | | NOT RUN |
| Share the bill image | none | | NOT RUN |

**Defects fixed:**
- **Price boxes (`805edb7`):** After a 250 ms pause, the screen put the formatted value back into the box being typed in. On New Bill, clearing 60.00, pausing and typing 14 charged ₹1,460.00. On Products, 72 became 720.00; those boxes had the fault before DEC-039. A box now keeps its text until it is left, as in the HTML (L3716–3720). Android showed the Products case. Both cases were then reproduced, and checked after the fix, with real keystrokes in headless Chrome against the real handlers. Two of the three new glue tests fail without the fix; the third checks that the other boxes still update.
- **New Bill in portrait (`da3e9b3`, `a0318fe`):** The item rows forced the page wider than an 800 px screen. Below 1000 px the item name now takes its own line. Landscape is unchanged. The new test is in `tablet-parity.test.cjs`, which needs Chrome and is not part of `ui_checks.sh` or CI.

**Gates at `805edb7` (offline cargo, from `phase2-local`):**
- Formatting and workspace Clippy: passed.
- Workspace tests: 1,035 passed, 0 failed, 141 ignored, with `ALM_SKIP_PERF=1` at load 29.64.
- `scripts/ui_checks.sh`: 46 passed. `tablet-parity.test.cjs`, run separately with Chrome: 4 passed.
- `scripts/server_checks.sh`: not run, because no SQL or sync code changed.

**Hosted (2026-12-24):** 20261224000000 applied in one transaction with its ledger row; hosted_check matched 47/47; pgTAP 775/775 across 23 files, each rolled back; row counts identical before and after.

**Cleanup:** The emulator was stopped, and the scratch AVD with the app and its data, the APK copies and the key were deleted. The original AVD's configuration is unchanged, but **its saved user data was deleted**: the first two launches passed `-wipe-data` to it instead of to a copy. There was no backup to restore it from.

### Owner review and New Bill fixes, 2026-12-25

- **Paid box:** Owner review started every ordinary bill with ₹20.00 filled in as paid, a value left over from the demo, and went back to it after "Review sale terms". It now starts at 0, as the HTML's bill does (`newDraft`, L3425), and keeps the date and amount last reviewed for that bill. Walk-in bills still start at their full total.
- **Save straight after typing:** Save pressed within 250 ms of typing a quantity or rate kept the old value in the saved draft; the typed value arrived afterwards and made the draft unsaved again, so it could not post wrongly. The typed line is now sent before the action.
- **Set and ×:** they sit side by side on a tablet, so a landscape line is one control high. In portrait they are at the end of the item name's line.

Each has a test that failed before the fix. App tests: 216 passed, 0 failed, 9 ignored. UI glue: 48 passed. `tablet-parity.test.cjs`, run separately with Chrome: 4 passed. Formatting and app Clippy passed. The real New Bill and Owner review screens were also rendered in headless Chrome at 800×1224 and 1280×744 and looked at. Not run on Android or in the macOS app.

The same work found features the OPEN-013 audit missed; they are listed in [OPEN-013](OPEN.md#open-013-app-screen-departures-from-the-html).

## Payment on a bill

Implements [DEC-040](DECISIONS.md#dec-040-payment-on-a-bill-and-walk-ins-paying-online) and the "Payment on a bill" item of [OPEN-013](OPEN.md#open-013-app-screen-departures-from-the-html). Synthetic development data only.

**Before this change:** every bill was recorded as cash. The core had `ReceiptMode` on a review and its readers (Cash Book, Dashboard, Sales collected) already split by it, but nothing set it: the app sent no mode, the request text, wire and SQL had none, and the owner book and the Owner's Sales rows always said `"online": false`. Owner review offered "Paid in cash" only; New Bill said "Set during Owner review". Paying more than the bill was refused by the core, `LocalAuthority` and SQL, and so were edits below the amount paid and cancelling such a bill.

**Payment Mode (HTML L3421, L3524-3533):** a bill is Cash, Online or Credit.
- **Core:** `PaymentMode` replaces the review's `ReceiptMode`. `SaleTerms` and `CrateSaleTerms` carry it; `OwnerPosting::prepare` and `sell_crate` set it. `Review::payment_mode()` still answers where the money counts (Credit counts as cash) and `Review::mode()` gives the mode chosen.
- **Readers:** the Cash Book, the Dashboard's collected figures and Payment mix, and Sales' collected split count Online as online and Cash and Credit as cash (HTML L3159, L3346-3350, L8588). The Counter tag, the Sales Mode tag and the Sales CSV Mode column show the mode chosen (HTML L2444, L6131, L10069), and a backup's records keep it. The workbook's Sales sheet has no mode, as in the HTML (L10093). The customer ledger and Reports show no mode, as in the HTML.
- **Built-in simulation and `LocalAuthority`:** follow the core. The simulation's journal replays each request's text, so it keeps the mode across a restart.
- **Request text and wire:** ` mode=online` or ` mode=credit` and `"payment_mode"` are written only when the bill is not cash, for `post_sale` and `sell_crate`. Cash requests, including every request queued before this, keep their text and terms byte for byte. `mode=cash` is not canonical, so it is not read.
- **SQL:** `sales.payment_mode` (`cash`, `online` or `credit`, existing rows `cash`). `post_piece_sale_body` stores the terms' mode, refuses any other value with "payment mode", and refuses Credit on a walk-in. The owner book (and the Manager's book made from it) reports `"online"` from the sale, and `"credit": true` inside a Credit bill's payment. The Owner's Sales rows report `"online"` from the sale and `"credit": true` only on a Credit bill. Every other row is unchanged, so its row hash is too.
- **Pulls and device files:** both roles' books and the Owner's Sales rows carry the mode. A device projection file gains `projected_credit_sales`; a file from before keeps its rows (all cash or online) without a rebuild. A Manager's pull still holds no cost, buy rate, lot or allocation.
- **Pending Owner approvals:** Credit is the new outer prefix `13|` and an online walk-in is `8|7|…`. Earlier snapshots decode as they did.
- **Edit, cancel and restore** keep the mode: an edit changes lines only, and cancel and restore move the bill's payment out of and back into the drawer it went to.

**Credit:** in the HTML, Credit is a label: whatever is paid on a Credit bill counts as cash, and the tag shows the label whatever is due. The app used to tag a bill Credit whenever something was still due. It now stores the label and shows and counts it as the HTML does. So a part-paid Cash bill, which includes every bill recorded before this, is tagged Cash, and a Credit bill paid in full is tagged Credit. The HTML's Collected breakdown table ("Credit — part paid") is not in the app, as before.

**Taking the payment (HTML L3853-3939):** Owner review, the Manager's Post on New Bill, and a one-crate bill's Post now have Payment Mode, Paid Now, Paid Full, Full + Old and On Credit, and Bill Amount, Old Balance (when not zero), Paid and New Balance.
- An ordinary bill starts unpaid in cash (`newDraft`). Owner review keeps the mode, date and amount last reviewed for that bill; a refused review clears the previous one.
- The buttons fill Paid Now with amounts Rust rendered (glue `data-set`); typing or a button sends `pay_live`, which returns only the totals. A typed amount that is not rupees counts as 0 there, as the HTML's `+draft.paid || 0`; posting still refuses it.
- Balances follow DEC-034: the Owner and a Manager with its book see them; a Manager device holding no balances shows neither Old nor New Balance nor Full + Old.
- Full + Old is the bill plus the old balance. When an advance is larger than the bill it fills 0: the HTML would fill a negative amount, which no authority here accepts.
- The New Bill header says "Set during Owner review" for the Owner's ordinary bills and "Set below, when the bill is posted" for a Manager and for a one-crate bill. The Edit Bill dialog names the mode: "Paid ₹300 (Online) stays as entered on the bill."

**Paid above the bill (DEC-040):** a listed customer may pay more than the bill. The bill's due is negative, so the extra clears the old balance or becomes an advance, everywhere balances are read: the ledger, Customers, Sales' Balance ("₹180 adv"), the estimate and bill image ("Balance Due" below zero, as the HTML prints it), the ageing and the Counter's debtors. In the core, `LocalAuthority` and SQL, such a bill can be edited below what was paid (the extra grows the advance), cancelled and restored. `edit_sale_body`, `edit_mixed_sale_body`, `edit_mixed_sale_packets_body`, `edit_crate_sale_body` and `set_sale_cancelled_body` no longer refuse it. The app's "The new total is below the amount already paid." could no longer occur and is removed.

**Walk-ins (DEC-040):** "Local - Neighbor" pays exactly in full, in cash or online. Owner review and Post offer Cash and Online only, Paid Full only, and no Old or New Balance. Credit is refused with "A Local - Neighbor bill is paid in cash or online: choose Cash or Online."; any other amount with "Local - Neighbor is a walk-in bill: enter the full bill amount as paid.", in the core and in SQL. The note reads "Local - Neighbor is a walk-in bill: paid in full, in cash or online, no udhaar." The suggestion label stays the HTML's "🚶 Local - Neighbor (Cash)". The core's `ProposedPayment::WalkInCash` is now `WalkIn`, with the review's mode beside it; the simulation's state keeps the old serde name, and walk-ins recorded before load as cash. Items only, no editing, no ledger or balance and no other typed names stay as they were. The app also maps SQL's earlier "walk-in cash bill" wording, from an authority not yet migrated.

**Migration:** `20261225000000_payment_on_a_bill` adds the column and patches eight live function bodies, each at seams found exactly once: `post_piece_sale_body`, `set_sale_cancelled_body`, `edit_sale_body`, `edit_crate_sale_body`, `edit_mixed_sale_packets_body`, `edit_mixed_sale_body`, `owner_book_before_pieces` and `pull_projection_body`. The seams were read from a disposable database with all 47 earlier migrations applied, and the patched bodies were compared with the originals. No earlier migration changed.

**Tests:**
- core: `tests/dec040_payment_on_a_bill.rs` 10 (an online bill in every reader and both books; an online part payment; Full + Old; an advance; cancel and restore of each; Credit; walk-ins; edit below paid; crate and mixed bills; book rows from before) and the pending snapshots 1;
- request text and wire 1, including earlier requests replaying byte for byte as cash;
- `LocalAuthority` journal 1 (an earlier cash line beside online and Credit sales, across a reopen);
- conformance `payment_on_a_bill` on `LocalAuthority`, Postgres and REST (a Manager's online part payment with both books and no cost, Credit, Full + Old, an advance, cancel and restore, walk-ins);
- differential `payment_on_a_bill`;
- pgTAP `payment_on_a_bill` 38/38;
- device projection upgrade 1;
- app 6 (`dec040_tests.rs`: Owner review with Full + Old online across a restart, with the Cash Book, Sales, Counter, Dashboard, Sales CSV and backup; a Manager posting online with no cost; walk-ins; an advance with estimate, image, edit, cancel and restore; Credit; a crate bill);
- glue 1 (`data-set`); tablet-parity 2 (the payment form at 800×1224 and 1280×744);
- REST end to end `payment_on_a_bill_through_rest`, now in `server_checks.sh`.

**Changed expectations.** Paying above the bill, or editing below what was paid, is no longer refused for a listed customer (DEC-040). Each of these pinned that refusal; where the test went on from it, its refusal now uses an amount still refused, and the new behaviour is checked instead:
1. `owner_billing_tests::manager_and_stale_serial_cannot_change_authority`: 120.51 on a 120.50 bill now reviews; the refusal that clears a pending review uses −0.01.
2. `owner_billing_tests::refused_crate_sales_leave_the_registered_review_usable`: 200.01 on a 200 crate is no longer refused; −0.01 is.
3. `pending::tests::online_snapshot_rejects_undated_and_invalid_named_payments`: a snapshot paying 1.26 on 1.25 now decodes, and is asserted.
4. `tests::checkout_guard::rejected_review_does_not_replace_valid_approval`: the rejected review pays −0.01 instead of above the bill.
5. `tests::customer_ageing::customer_ageing_replays_openings_thresholds_and_identity`: reviewing 1.02 on 1.01 now succeeds.
6. `tests::named_payment::invalid_named_input_and_manager_review_do_not_post`: 2.51 on 2.50 now reviews; −0.01 is still refused.
7. `edit_lines_tests::in_place_edit_moves_stock_lots_balance_and_keeps_the_frozen_unit_cost` and 8. `tests::mixed_bills::a_mixed_bill_is_edited_cancelled_and_restored_in_place`: an edit below the amount paid leaves an advance.
9. Conformance `edit_crate_sale`: its invalid edit is a negative rate instead of a total below paid.
10. Differential `batch2`: "overpaid refused" is "paid above the bill", accepted by both.
11. Differential `l10_crate_fifo` and 12. `l10_mixed_bills`: the "paid above total" step pays −0.01; the "edit below paid" step is accepted by both.
13. Differential `crate_only_bills`: "crate rows edit below paid" is accepted by both.
14. `batch1_edit::in_place_line_edit_flows_through_sales_customers_cash_book_and_dashboard`: its refused edit (₹40 on ₹50.01 paid) is a negative rate.
15. `restart_tests::a_crate_bill_is_listed_viewed_edited_cancelled_restored_and_imaged_in_sales`: its refused edit is a zero quantity, since "below the amount already paid" no longer occurs.

The tag and the Sales CSV now show the mode chosen, as the HTML does, not "Credit" for anything still due:
16. `counter::recents_tests::recents_tag_unpaid_remainders_as_credit_without_amounts_or_effects` is now `recents_tag_each_bill_with_its_payment_mode_without_amounts_or_effects`, with an Online and a Credit bill added.
17. `billing_tests::counter_lists_counts_and_recent_bills_without_amounts` and 18. `billing_tests::sales_balance_column_shows_the_core_balance_side`: a part-paid cash bill is tagged Cash.
19. `batch1_edit::edited_bill_conflicting_request_and_latest_estimate_balance_reconcile` and `in_place_line_edit_flows_through_sales_customers_cash_book_and_dashboard`: the Sales tag is Cash.
20. `screen_tests::structured_exports_follow_the_read_model_and_deny_the_manager`: the Sales CSV Mode is Cash.

The walk-in messages are reworded for an online walk-in:
21. `walk_in_tests::an_owner_walk_in_survives_restart_and_posts_paid_in_full_on_every_screen`: the note.
22. pgTAP `walk_in_cash_sales`: three assertions of the refusal text.

Otherwise the test changes only add the new field to struct literals as cash (`mode: PaymentMode::Cash`, `mode: String::new()`) and rename `ProposedPayment::WalkInCash` to `WalkIn` in two tests. No test was deleted, ignored or weakened.

**Looked at:** Owner review (a listed customer, after Review sale terms, a walk-in), the Manager's New Bill with its Post form, Sales, the Edit Bill dialog, the Counter, the Cash Book day card and the Dashboard were rendered from the app's real HTML in headless Chrome with the app's shell, CSS and glue, at viewports of 1280×744 and 800×1224, and the screenshots were looked at. A script also measured them: nothing leaves the view, nothing overlaps and every control is at least 48 px. The first render showed the payment fields stacked in a narrow column; a grid now puts them in a row, beside the totals in landscape and above them in portrait.

**Gates (offline cargo, from `phase2-local`):**
- `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: passed.
- `cargo test --workspace`: 1,057 passed, 0 failed, 145 ignored. The one-minute load was 12.6, so `ALM_SKIP_PERF` was not set.
- `scripts/ui_checks.sh`: 49 passed. `tablet-parity.test.cjs` with Chrome: 6 passed.
- `scripts/server_checks.sh`: passed on disposable loopback containers, with every Docker call time-limited: 24 pgTAP files 813/813, and the server Rust suites (148 tests, plus the seed runs), including 47 conformance cases on Postgres and 50 on REST, 20 differential scenarios and 10 REST end-to-end tests. The load stayed under 16, so the timing bounds stayed on.
- CI on `61817e2`: server checks, app builds (Android and macOS) and the Windows build all succeeded.

**Not run:** the hosted project (the migration is not applied there), Android (checks 11 to 19 in [ANDROID_PENDING](ANDROID_PENDING.md#payment-on-a-bill-dec-040)) and the macOS app.

**Owner questions:**
1. The HTML's Edit Bill also changes a bill's Payment Mode and amount paid; the app's edit keeps both, as before. Add them to Edit Bill?
2. Cancelling a bill with nothing paid (On Credit) stays refused, as before; the HTML cancels any bill.
3. Full + Old fills 0 when the customer's advance is larger than the bill (the HTML fills a negative amount). Confirm.
4. Bills recorded before this are cash, so part-paid ones that the Counter and Sales tagged Credit are now tagged Cash, as the HTML would tag them. Confirm.

## Cancelling and editing any bill

Implements the "Cancelling and restoring a bill" and "Editing a bill" items of [OPEN-013](OPEN.md#open-013-app-screen-departures-from-the-html): any posted bill can be cancelled, restored and edited as the HTML allows (`cancelSale` L6190-6226, `undoCancelSale` L6228-6239, `editBill` L4137-4198 over `buildBillForm` L3440-3940 and `saveBill` L4022-4132). This also settles owner questions 1 and 2 of [Payment on a bill](#payment-on-a-bill). Synthetic development data only.

**Before this change:** a bill could be cancelled only when something had been paid and no later stock movement had happened, so an earlier bill could not be cancelled after the next sale. Sales cancelled at once with no Reason, and Undo restored at once. Edit Bill changed only the quantity and rate of the existing lines; the customer, date, Payment Mode, amount paid, loading and items stayed as posted.

**Cancel (HTML L6190-6226):** any bill not already cancelled, whatever was paid or has moved since: unpaid, walk-in, crate, mixed and imported bills alike. Its pieces go back to the lots they came from. Cancel Bill has the HTML's text and an optional Reason ("e.g. entry mistake / order returned"). The Reason is trimmed, and a blank one counts as none. It is stored with the bill, added to the activity log entry ("… — order returned", as the HTML's `logAct`) and set as the CANCELLED tag's title (HTML L6118-6122). Cancelling a cancelled bill again changes nothing and keeps its Reason. The Owner and a Manager may cancel (DEC-034).

**Undo (HTML L6228-6239):** the Owner only, after the HTML's question "Restore bill #N?". The bill takes back the same pieces from the same lots, and what those lots no longer hold from the oldest lots left; its cost as sold does not change. When a product does not hold enough in total, Undo is refused with "Not enough stock for this bill." and nothing changes (see owner question 2). The Reason goes with the CANCELLED mark.

**Edit Bill (HTML L4137-4198):** the whole bill, on a copy of its own, so a bill on the New Bill tab is untouched. It has a listed customer, the date, Payment Mode, Paid Now with Paid Full, Full + Old and On Credit, the loading charge, lines (Unit, Rate, Qty, remove, add an item) and crate rows (add, remove, crates, rate). Bill Amount, Old Balance, Paid and New Balance follow the typing.
- Saving replaces the bill and keeps its number. Removed and reduced lines give their pieces back first, then increased and new lines take theirs in order; the customer's balance and the Cash Book follow.
- A kept line keeps its cost, pack and Pack Size, Unit and MRP as sold; changing its Unit makes it a new line. A new line without a typed rate sells at the current price.
- Walk-in bills (DEC-038), cancelled bills, and walk-in or unlisted customers are refused.
- A save from a copy older than the bill (another device's edit, say) or at a price no longer current is refused with "The bill or a price changed since this edit was opened — close it and edit the bill again."
- Closing a changed dialog with Esc or the backdrop asks "Discard changes?" (the HTML's `guard`, L1536-1595). Errors show inside the open dialog.

**Movement epoch:** still recorded, and still moved by counts, receiving and product saves, but nothing is refused by it any more.

**By layer:**
- **Core:** `cancel_sale_with_reason`, a lot-exact restore with the oldest-first fallback, `edit_bill` taking a `BillEdit` made from the bill at its `revision` (the bill's edits so far), and `bill_edit_amounts` for the dialog's totals. A sale, an edit and a restore share one stock check, `check_stock` in `catalog.rs`.
- **Request text and wire:** `cancel` gains ` reason=` and `"reason"` only when a Reason is given. A whole-bill edit is the new `editbill` request. It goes through the same `edit_sale` function with a `revision` key, so the permission matrix is unchanged. Cancel, restore and line-only edit requests queued before this keep their text and terms byte for byte.
- **Built-in simulation and `LocalAuthority`:** follow the core, and the journal replays the earlier requests beside the new ones.
- **SQL:** migration `20261226000000_cancel_and_edit_any_bill`:
  - adds `sales.cancel_reason` (set only on a cancelled bill);
  - adds `alm_private.require_stock`, the one stock rule, now used by `allocate_pieces` and `allocate`;
  - rewrites `set_sale_cancelled_body`, and adds `edit_bill_body`, which `edit_sale_api` calls when the terms carry `revision`;
  - puts the Reason in the activity log (`on_sale_state`);
  - keeps a crate checkout only while the bill holds crate rows alone (`crate_rows`);
  - carries the Reason in both roles' books (`sale_cancel_reasons`, from `pull_projection_api`) and in the Owner's Sales rows (`pull_projection_body`). Every other row is unchanged, so its row hash is too.

  The patches replace seams found exactly once in bodies read from a disposable database with all 48 earlier migrations. No earlier migration changed.
- **Device files:** a projection file gains `projected_cancel_reasons`; a file from before keeps its rows without a rebuild.
- **App:** Sales' 🚫 Cancel opens Cancel Bill, Undo opens its question, and Edit opens the whole bill. The glue gains three generic behaviours, each driven by Rust markup:
  - `data-dismiss` marks the control that Esc and the backdrop press;
  - `data-flush` sends a form's pending typing before any other action;
  - messages show inside an open dialog.

**Tests:**
- core: `confirmation/tests/any_bill.rs` 8 (an unpaid bill cancelled with its Reason and restored; an old bill cancelled after later sales, a receipt and a count; a restore after its lots sold; a restore refused for a short product; walk-in, crate, mixed and piece bills; a whole-bill edit; its refusals; a 400-step random sequence that conserves lots, value and ledgers) and `tests/cancel_and_edit_any_bill.rs` 2 (every reader before and after; piece lines);
- request text 3, including earlier requests byte for byte, and the `LocalAuthority` journal 1;
- conformance `cancel_any_bill` and `edit_whole_bill` on `LocalAuthority`, Postgres and REST;
- differential `cancel_and_edit_any_bill`;
- the randomized test now also edits whole bills (some from stale copies), cancels any bill with or without a Reason, restores after other sales, and checks that no piece or its cost leaves the lots and the active bills;
- pgTAP `cancel_and_edit_any_bill` 42/42;
- device projection upgrade 1;
- app `sale_edit_tests.rs` 8 (Cancel with a Reason; Undo's question and roles; Undo refused for stock; the whole-bill edit; a stale save, and a bill cancelled while its edit is open; Discard changes?; a Manager; the New Bill draft untouched);
- glue 4 (Esc and the backdrop with and without `data-dismiss`, `data-flush`, messages in a dialog);
- REST end to end `cancel_restore_and_edit_any_bill_through_rest` (two devices, a stale save, a Manager), now in `server_checks.sh`.

**Changed expectations.** Cancel and Undo no longer depend on later stock movements or on a payment:
1. `confirmation::tests::cancellation::intervening_stock_movement_rejects_cancel_and_undo_atomically` is now `intervening_stock_movement_no_longer_blocks_cancel_or_undo`. It checks that the pieces go back to their own lots, and that a restore after the oldest lot sold takes the rest oldest first and keeps the bill's cost.
2. `tests/l11_02.rs`: `l11_02_only_real_correction_invalidates_cancel_undo` is now `l11_02_a_count_no_longer_blocks_undo_of_a_cancelled_sale`. It checks which lot the packet comes back from.
3. Differential `l10_crate_fifo`: "crate cancel unpaid", refused by both before, is now accepted by both and followed by a restore.
4. Conformance `draft_sale` loses the comment "The development core cancels only bills with a part payment"; the sale is unchanged.
5. The randomized test no longer aims cancels and restores at the bill moved last.

Edit Bill is now the HTML's form, and Cancel opens a dialog:

6. `walk_in_tests::sales_offers_no_edit_on_a_walk_in_and_the_edit_commands_refuse_it`: Cancel is `sale_cancel_open`.
7. `dec040_tests::an_advance_shows_on_sales_customers_the_estimate_and_edit_and_moves_on_cancel`: instead of "Paid ₹300 (Online) stays as entered on the bill.", Edit Bill shows Paid Now 300.00 and Online, both editable.
8. `batch1_edit::in_place_line_edit_flows_through_sales_customers_cash_book_and_dashboard`: the quantity box is "Quantity for item 1".
9. `dec039_tests::four_loose_pieces_of_a_six_pack_post_from_owner_review_exact_in_stock_cost_and_loading`: the Unit is a Packet or Piece choice.
10. `restart_tests::a_crate_bill_is_listed_viewed_edited_cancelled_restored_and_imaged_in_sales`: the crate line reads "📦 Party Crate".
11. `glue-transport.test.cjs` checks the ID sent by `sale_cancel_open`, `sale_restore_open` and `sale_restore`; `sale_cancel` is now the dialog's form.
12. `rest_e2e::a_signed_in_manager_works_the_shop_through_rest_without_costs` loses the comment "Only the bill whose stock moved last can be cancelled"; its steps are unchanged.

`a_signed_in_manager_works_the_shop_through_rest_without_costs` and `two_devices_through_rest_see_the_same_posted_rows` now save their edits as whole-bill edits, with the same expectations. Otherwise the test changes add `reason: None` or `cancel_reason: None` to struct literals. No test was deleted, ignored or weakened.

**Looked at:** these screens were rendered from the app's real HTML in headless Chrome with the app's shell, CSS and glue, at 1280×744 and 800×1224:
- Sales with a cancelled bill, Cancel Bill and Undo's question;
- Edit Bill for the Owner and a Manager, and a bill of 14 lines and a crate row scrolled to its end;
- "Discard changes?".

The screenshots were looked at, and a script measured them: nothing leaves the view or overlaps, and every control is at least 48 px. The first render cut off the customer's name in portrait. Edit Bill's header now gives the customer box more room, and the new-item box says "Type item…", as on New Bill and in the HTML. In portrait the Sales table scrolls sideways inside its own frame, as before.

**Gates (offline cargo, from `phase2-local`):**
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `scripts/ui_checks.sh` (54 passed) passed after the last change. `tablet-parity.test.cjs` with Chrome: 6 passed.
- `cargo test --workspace`: 1,081 passed, 1 failed, 151 ignored. The one-minute load was 9.4 at the start, so `ALM_SKIP_PERF` was not set.
  - The failure was a timing bound in `alm-sync --test scale`: the local legacy import took 114,866 ms, over five times the recorded 7,305 ms, as other sessions pushed the load to 277 during the run. That test binary then passed on its own at load 8.5, with the bounds on.
  - No test changed after this run.
- `scripts/server_checks.sh` on this Mac, with the one-minute load between 25 and 408 from other sessions (261 at the start, so the timing bounds were off): 25 pgTAP files 855/855, conformance on Postgres 49, permission matrix 4, differential 21, `dec035` 3 and piece projection restore 1. The randomized comparison agreed on seeds 0x5eed0001 (1,549 steps) and 0xc0ffee (1,461 steps), then stopped on 0x0badcafe with "pull: Unavailable".
- **Why it stopped:** Docker Desktop was quit from its Dock menu at 00:52:54 IST (the macOS log shows "Handling Quit AppleEvent").
  - It powered off its VM by 00:53:08, taking the database container with it; the script ended at 00:53:10.
  - The test's Postgres authority reports `Unavailable` only for an error without a SQLSTATE, or when the savepoint, role or rollback statement around a call fails. A statement timeout arrives with SQLSTATE 57014 on a connection that stays usable, so it would read as `Rejected`. No statement timeout is configured.
  - The VM's logs show no out-of-memory kill and an orderly power-off.
  - Docker stays off by the owner's decision. The planned before/after timing of a full pull was dropped, and the whole of `server_checks.sh` runs in CI instead.
  - The run's containers `alm-checks-43692-db`, `alm-checks-43692-rest` and `alm-checks-43692-auth` and its network `alm-checks-43692-net` could not be removed with Docker off and were left alone.
- Before the app work, the same SQL passed on a disposable database with all 49 migrations: pgTAP 855/855, conformance on Postgres 49, differential 21, `dec035` 3, piece projection restore 1, permission matrix 4, `postgres_authority` 2 and `postgres_replay` 5.
- CI on the side branch `verify/any-bill` at `bf4548d`, which was then pushed to main unchanged:
  - Server checks (run 51843593818): passed. 25 pgTAP files 855/855 and the server Rust suites (154 tests, plus the seed runs), including 49 conformance cases on Postgres and 52 on REST, 21 differential scenarios, the randomized comparison on all three seeds (0x0badcafe agreed over 1,549 steps) and 11 REST end-to-end tests.
  - App builds, Android and macOS (run 51843593941): passed on a second attempt. On the first, no hosted macOS runner took the job (GitHub's macOS arm64 capacity), so only that job was rerun.
  - Windows build (run 51843593816): passed.

**Not run:** Android (checks 20 to 26 in [ANDROID_PENDING](ANDROID_PENDING.md#cancelling-and-editing-any-bill)), the hosted project (the migration is not applied there) and the macOS app.

**Owner questions:**
1. The Reason shows only as the CANCELLED tag's title, as in the HTML. A title does not show on a touch screen, though a screen reader reads it from the tag's label. Show the Reason as text on the row?
2. DEC-041 (the owner's "always allow" for selling beyond the recorded stock) is the next round. Until it is built, an Undo or an edit that needs more than a product holds is refused with "Not enough stock for this bill." The rule is in one place per layer: `check_stock` in the core's `catalog.rs` and `alm_private.require_stock` in SQL.
3. The HTML takes stock back by totals, so after a cancel or an edit it can value the remaining stock differently from the app. The app returns each piece to the lot it came from and keeps each bill's cost as sold. Record this as a known departure?

### Hosted test project at 49 migrations (2026-12-26)

`20261225000000_payment_on_a_bill` and `20261226000000_cancel_and_edit_any_bill` were each applied in one transaction with their ledger row. `hosted_check.sh` matched 49/49. pgTAP passed 813/813 across 24 files after the first and 855/855 across 25 files after the second, each file rolled back, with row counts identical before and after.

## Selling more than the recorded stock

Implements [DEC-041](DECISIONS.md#dec-041-selling-more-than-the-recorded-stock): a bill is never refused for lack of stock, for the Owner or a Manager, as in the HTML (`saveBill` L4022-4132 has no stock check). This settles owner question 2 of [Cancelling and editing any bill](#cancelling-and-editing-any-bill). Synthetic development data only.

**Before this change:** a sale, a crate or mixed bill, a walk-in, a line edit, Edit Bill or an Undo that needed more than a product held was refused ("Not enough stock for this bill.", `InsufficientStock`, SQL `ALM04 insufficient_stock`), and a count could not go below zero.

**The rule:**
- Every way of billing posts beyond the stock: Owner review, a Manager's Post, crate and mixed bills, walk-ins, Piece lines, the line edit, Edit Bill and Undo, offline and through REST.
- Pieces beyond the lots are short. The line holds them as a short entry, costed per packet as `fifoCostOf` costs a shortfall (L1290-1299): the buy price, else the newest lot's rate, else 0. The bill's cost is frozen with them.
- Stock is the lots less what bills and counts are short, so it can be below zero. Nothing is short while a lot holds pieces.
- A receipt, a count that raises stock, and pieces a cancel or an edit gives back cover the shortage at once: a count's own shortage first, then the bills' oldest first. A covered piece becomes the bill's piece of that lot, so a later cancel returns it there. The bill's cost does not change.
- Cancel gives lot pieces back to their lots and short pieces back to the shortage. Undo takes back the same pieces where it can, the rest oldest lot first and then short, and keeps the cost. An edit gives back short pieces first, then the newest lots.
- A count may be below zero, as the HTML's `adjustStock` (L8184) allows, down to −4,294,967,295 pieces; loose pieces stay 0 or more. What a count takes beyond the lots is the count's own shortage.
- Below zero, packets round down as the HTML's `stockLabel` (L1151-1157): −15 pieces of a 6-pack read "-3 + 3pc". On hand at or below zero is OUT and counts as low (Products, Reorder, Counter). Reorder suggests reorder × 3 − on hand. Dead stock leaves out items at or below zero. A receipt's running average counts stock below zero as zero (`applyReceiptCost`).
- Pcs/Packet still changes only at zero stock. A first declaration converts a shortage with the stock.
- A Manager sees the same stock and no cost or shortage.

**By layer:**
- **Core:** `Product.stock` is signed; short entries and the count's own shortage are kept per line and per product (`catalog/shortage.rs`). `InsufficientStock` is gone. The book adds a product's `count_short`, a sale's `shorts` and `next_short`, each only when there is one, so a book without a shortage reads and writes as before. The Manager's book drops `shorts`.
- **Request text and wire:** `count` carries signed counted, on-hand and piece figures. Earlier requests keep their text and terms byte for byte. Pulled stock rows read signed figures.
- **Built-in simulation and `LocalAuthority`:** follow the core.
- **SQL:** migration `20261227000000_selling_more_than_stock`:
  - drops the non-negative checks on `products.piece_qty`, `products.stock` and `stock_counts.piece_qty`; adds `products.count_short_qty`, `authority_state.next_short` and `sale_line_shorts` (RLS on, no API grants);
  - adds `short_unit`, `add_short`, `settle_shorts`, `settle_products` and `shortage_rows`; rewrites `allocate_pieces`, `release_pieces`, `allocate`, `release`, `take_lot_pieces`, `count_stock_api`, `set_sale_cancelled_body` and `count_quantity_label`; drops `require_stock`;
  - patches by seam `product_piece_sync`, `receive_purchase_order_body`, `receive_purchase_order_api`, `edit_bill_body`, the three packet edit bodies, `edit_mixed_sale_body`, `checkout_pack_sync`, `pull_projection_api` and `manager_book`.

  Each seam was checked to match exactly once in bodies read from a disposable database with all 49 earlier migrations. No earlier migration changed.
- **Device files:** no schema change. A Manager file refuses rows that carry `shorts`.
- **App:** stock labels take signed pieces, the count form accepts a count below zero, and "Not enough stock for this bill." is gone.

**Found by the new differential and fixed:** a line's first in-place edit froze its unit cost from its current lots, which a cover had re-costed at the receipt's rate (core 511, SQL 500 paise a piece). It now freezes the cost as sold, as SQL does (`81d7d28`).

**Found and not fixed (it exists on main):** when a product's Pcs/Packet is first declared after a bill with a Piece line holds it, SQL rewrites that bill's line pack and the core keeps the old one, so the book's `line_packs` differ ([12, 6] against [1, 6]). Stock and cost agree. The differential declares Pcs/Packet before the Piece line is added.

**Tests:**
- core `tests/selling_more_than_stock.rs` 8: no stock at all, lots then short at the newest lot's rate, a pack's loose lot then short at the buy price, a crate, receipts covering some, all and more (and the first edit after a cover), cancel, Undo and edits before a cover, counts through zero, and the book;
- pgTAP `selling_more_than_stock` 37/37;
- conformance `selling_more_than_stock`, and `legacy_import_below_zero` (a backup with stock below zero imports and its stock lines reconcile), on `LocalAuthority`, Postgres and REST;
- differential `selling_more_than_stock`: a pack of six, Pieces, crates, a mixed bill, a walk-in, receipts by both roles, counts below zero, cancel, Undo, line and whole-bill edits before and after a cover, and Pcs/Packet;
- randomized `bills_beyond_the_stock_match_the_model_*`: three seeds of 1,000 commands by both roles, each step checked against a model of its own (lots, stock, the count's shortage, each bill's pieces by lot, short pieces and frozen cost, the Stock value), locally and against Postgres;
- request text 1, pulled rows 1, device projection file 1, `quantity_display` 1, and app `dec041_tests.rs` 2 (every way of billing for both roles; Stock, Lots, Adjust, Products, Reorder, Order Planner, Counter, Reports, Rate List, the workbook and the Manager's screens);
- REST end to end `bills_beyond_the_stock_post_through_rest`, now in `server_checks.sh`.

**Changed expectations.** Each test below expected a refusal for stock. It now checks the post below zero, or refuses on another ground so the refusal path is still tested:
1. core `confirmation/tests.rs`: two tests renamed; the bill beyond the stock and the second of two competing bills post (stock −1 and −2).
2. core `tests/any_bill.rs`: the restore refused for a short product now takes what is left and the rest short and keeps its cost; the edit refusals drop short stock; `consistent` checks the new stock rule; the randomized receipts are 1 to 40 packets instead of 1 to 4, so stock still recovers now that sales never fail.
3. core `tests/edit.rs`: the Manager's append beyond the stock saves (stock −1, the third piece short); the Owner's second save of that edit is stale, as the bill changed.
4. core `tests/edit/creation_key.rs` and `normal_creation_key.rs`: the failed save that must not assign a creation key fails by overflow (a price of `i64::MAX`) instead of stock.
5. core `tests/fifo.rs`, `tests/multiline.rs` (2), `tests/named_payment.rs`, `owner_billing_tests.rs` (500 crates, on a copy) and `tests/l10_crate_fifo_replay.rs`: each posts short with its exact cost and stock.
6. core `tests/l11_01_shortage.rs`: posts at −1. Its "correct the draft and reuse the request" recovery went with the refusal; a replay of the same request is checked instead.
7. core `tests/l11_02.rs`: "-1" is a valid count; "-4294967296" is invalid; −4,294,967,295 is an endpoint; a sale of 8 against 7 on hand posts at −1 and the fridge figure stays display-only.
8. store `confirmation_restart`: `checkout.rs` and `crate_checkout.rs` post the rest short; in `competing.rs` both bills for the last stock post, in both delivery orders; `walk_in.rs` rejects its walk-in as stale (the price changes to ₹1.26) instead of for stock.
9. conformance: `post_sale`, `sell_crate`, `sell_piece_crate`, `mixed_sale_lifecycle` and `crate_only_bill` use a payment below zero as their definite rejection instead of a quantity beyond the stock; `cancel_any_bill`'s short restore succeeds at −1.
10. `local_authority.rs`: the failed post pays −1 instead of selling 500 packets.
11. differential: in `l10_crate_fifo`, `l10_mixed_bills` and `crate_only_bills` the former shortages post (drafts 701, 702 and 33) and are cancelled, and the edits beyond the stock save and are edited back; `l10_crate_fifo` now counts two active and one cancelled "Lime Twins" bills; in `cancel_and_edit_any_bill` the short restore succeeds.
12. app: `undo_is_refused_while_the_stock_it_needs_is_sold` is now `undo_takes_stock_below_zero_when_the_stock_it_needs_is_sold` (−5); the REST any-bill test's Undo restores at −1; `refusals/tests.rs` loses `InsufficientStock` and uses "Unexpected reason {x}" as its unknown sample instead of "Insufficient stock {x}".
13. pgTAP: `authority_commands`' rejected post pays −1 (ALM05) instead of 999 packets (ALM04); `post_sale` (plan 18) posts the 4 against 3 at −1, so the next invoice is 3; `piece_billing` posts the short sale at cost 60 and its cancel gives the pieces back; `cancel_and_edit_any_bill` (plan 44) restores short at −2 and saves the edit beyond the stock, and no longer checks `require_stock`'s privileges; `count_stock_loose_pieces` loses its two counts below zero from the invalid list.

Otherwise the test changes widen stock figures from `u32` to `i64`. No test was deleted or ignored.

**Looked at:** Stock (with Lots and Adjust), Products, Reorder, Order Planner, Counter, Reports (overview and Daily Movement), Rate List, Sales, a New Bill, its Owner review and its Edit Bill of 14 lines and a crate row scrolled to the end, and the Manager's Stock, Reorder and Counter, below zero, rendered from the app's real HTML in headless Chrome with the app's shell, CSS and glue at 1280×744 and 800×1224. The screenshots were looked at and a script measured them: nothing leaves the view or overlaps, and every control is at least 48 px. In portrait, wide tables scroll inside their own frames, as before. The one finding is on the unchanged Rate List: in portrait the "💬 WhatsApp" header button's text is 2 px wider than the button.

**Left as is:** Reports' movement tables write a figure below zero as minus and magnitude ("−3 + 4pc" for −22 pieces of a 6-pack), as they already wrote negative adjustments. The other screens use the HTML's `stockLabel` ("-4 + 2pc").

**Gates (offline cargo, from `phase2-local`):** `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed. `cargo test --workspace`: 1,099 passed, 0 failed, 158 ignored, with the timing bounds on (one-minute load 3.0). `scripts/ui_checks.sh`: 54 passed. `tablet-parity.test.cjs` with Chrome: 6 passed. `server_checks.sh` was not run on this Mac (Docker stays off); it ran in CI.

**CI** on the side branch `verify/dec041` at `b18eb46`, which was then pushed to main unchanged:
- Server checks (run 51928147742): passed. 26 pgTAP files 896/896, and 161 server Rust tests plus 11 seed runs: 51 conformance cases on Postgres and 54 on REST, 22 differential scenarios, both randomized comparisons on all three seeds, and 12 REST end-to-end tests.
- App builds, Android and macOS (run 51928147770): passed on a second attempt. On the first, no hosted macOS runner took the job, so only that job was rerun.
- Windows build (run 51928147825): passed.
- Earlier runs on the branch found the `l10_crate_fifo` count (run 51863814663, fixed in `fa39e4a`) and the first-edit cost and `line_packs` differences above (run 51882640504). Run 51892503502 failed on a registry pull limit ("Data limit exceeded") and passed when rerun.

**Not run:** Android (checks 25 and 27 to 34 in [ANDROID_PENDING](ANDROID_PENDING.md#selling-more-than-the-recorded-stock-dec-041)), the macOS app, and the hosted project, which stays at 49 migrations without this one.

**Owner questions:**
1. Make the core follow SQL for a Piece line's pack after a first Pcs/Packet declaration, or the other way round?
2. Should Reports' movement tables write figures below zero as Stock does ("-4 + 2pc") rather than as minus and magnitude ("−3 + 4pc")?

**Hosted (2026-12-26):** `20261227000000_selling_more_than_stock` was applied in one transaction with its ledger row. `hosted_check.sh` matched 50/50. pgTAP passed 896/896 across 26 files, each rolled back, with row counts identical before and after.

## Features the first audit missed

The first HTML audit missed these features. This round (branch `verify/features`) adds them, then the fixes from five reviews, the Android Back key (J), three leftovers (J2) and a second comparison with the HTML (K, [next section](#html-comparison-second-pass)). Synthetic development data only.

**Added, with the HTML they follow:**
- **Suppliers** (`VIEWS.suppliers` L10362, `editSupplier` L10433-10518): Mobile, Note / Area, Edit with rename (orders and quotes follow the new name), and Delete. A deleted supplier is kept: adding the name again, or a purchase order naming it, brings it back. Supplier names on orders are matched ignoring case. Owner only. `94c179d`, `e871eb3`.
- **WhatsApp** (`waReminder` L5846, `waInvoice` L4768, `waPO` L6806): the bill shares its picture where files can be shared; where it can only be saved, the customer's chat opens to attach it; with no picture the bill goes as text. Reminders and the udhaar list use whole-rupee balances. On Windows a link too long to open whole opens its chat after the message is copied; if it cannot be copied, nothing opens and the app says so. `bb46c7a`, `7560614`, `2ed5d2d`, `8cdf03c`.
- **The saved bill** (`showInvoice` L4360): opens after posting, and once this device holds it when the connection dropped; opens from Sales, the customer ledger, the Counter and the Dashboard, and Close returns there; Edit Bill's Save Changes opens it, but not while the device still holds the bill as it was before the edit. `bb46c7a`, `7560614`, `fac162b`.
- **Products** (`editProduct` L7657-7684, L7805-7814): GST %, Cess % and HSN / SAC (blank = automatic), Avg Cost and Opening Stock Cost. Owner only. A bill keeps the cost it was sold at, also when the opening cost changes and when Pcs/Packet is first declared. `b2bc1fb`, `e9b923e`, `190b170`.
- **Crate builder** (`openCrateBuilder` L10115-10352) on New Bill and on Edit Bill, with "✎ edit" on a crate row. A crate changed only in price or name stays the posted crate; one with other contents is a new row. `99ab284`, `d736fd3`, `4abde38`.
- **Adjust Log** (`showAdjustLog` L8266-8303), the Owner's, with ±Pkt and Change in packets (`fmtN`: 15 pieces of a 6-pack are -2.5). `7fd3295`, `c6017ef`.
- **Order Planner** (`VIEWS.order` L10577-10816): By Brand and By Supplier groups, Low / Out only first, the search filters as typed, ➕ and ➕ Add all take the quantity typed in each row and keep it while the list is drawn again, rows by packets on hand, "— no supplier price —" first. `8b75f6c`, `3d04902`, `6b41505`.
- **Rate List** (`VIEWS.ratelist` L11295-11420): brand chips, ticks by brand, Select / Clear shown, the search filters as typed. `74ad785`, `3d04902`.
- **Cash Book notes** (`goodsDesc`, `miscDesc`): the notes beside Goods Purchase and Misc Expense. `e0b45fa`.
- **Dialogs** (`modal(..., {guard: true})` L1536, `dismissModal` L1573-1593): the supplier form, crate builder, customer form, Cash Book entry and Stock Adjust ask "Discard changes?" before Esc, the backdrop or Back throws away what was typed; any other dialog closes. Esc is heard with nothing focused (the HTML listens on `document`, L1599). `d16143e`, `ee7faf3`.
- **J, Android's Back key:** the page decides (`window.almBack` in `ui/glue.js`): an open list or dialog closes as Esc closes it, else the screen before comes back; on the first screen the app moves to the background, keeping an unsaved order cart. A screen drawn by a list's own Close is going back, and a new sign-in, account or role starts with no screens behind it (DEC-034). `MainActivity.kt` only asks the page. `ec0ab47`, `96edad7`.
- **J2:** (1) a bill keeps the pack each line was sold with through a first Pcs/Packet declaration, and an edit counts a kept line's pieces from what the bill holds now (`cb5a3a2`, `c28c6ea`); (2) Reports write a figure below zero as Stock and the HTML do, "-4 + 2pc" (`f059f2d`); (3) the top actions keep their text inside them: they wrap and the header grows, and on a phone the bar scrolls (`cf75669`, `944233b`).
- **Whole rupees** (`custBalanceMap` L1125, `custBalance` L1172): Total Receivable, Advances, the Dashboard's Receivables, Only Due, the Balance column, a listed customer's balance on Sales, "Old balance", the Old Balance line and "due ₹X" in the customer lists, for the Owner and a Manager. Stored balances stay exact; Full + Old and New Balance stay exact so that paying them clears the balance. `2ed5d2d`, `63959df`, `bd7324a`.
- **Account switch** resets this round's screen state (supplier form, dashboard list, saved-bill state, crate builder, Cash Book notes, Adjust Log, order quantities). `5f88ea2`.

**Fifth review (both faults are on main too):** a name typed over the customer already on New Bill or Edit Bill saved to that customer, and Post ignored a customer, date or loading charge changed after the save. One rule now reads the box: the hidden id's customer while its own name is in it, else the one listed customer of exactly the typed name (trimmed), else no one and Save refuses ("Select a connected customer." on New Bill, "Select a listed customer." on Edit Bill). The walk-in holds only while its own name is in the box, and never on Edit Bill (DEC-038). Two customers of one name bind no one, where the HTML takes the first ([row 253](#html-comparison-second-pass)). A name that binds no one stays in the box through a redraw, and the earlier customer goes. New Bill's header sends what is typed (`bill_header_live`), so the totals follow the loading charge and a changed header leaves the bill unsaved: Post and Post crate bill answer "Save the bill as a draft first." and Owner review "Save or reopen the Manager draft first.". Edit Bill keeps such a name beside the last listed customer, so its totals still show and Esc asks. `6535b22`, `a68c00d`, `b3eb3b9`.

**Data:** four migrations, only on this branch: `20261228000000_supplier_contacts`, `20261229000000_product_tax_and_costs` (with `sale_line_lots.cost_minor`, so a sold piece keeps its cost), `20261230000000_cash_book_notes` and `20261231000000_as_sold_packs` (`sale_lines.sold_pack`, set when a first declaration converts a line; the book reports each line's pack as sold; `kept_pieces` in every edit). No earlier migration changed. New stored fields go through the core, `LocalAuthority`, request text, wire, SQL, both roles' pulls, the device projection and backups; earlier device files and requests load unchanged.

**Tests added:** core `supplier_contacts`, `product_tax_and_costs`, `as_sold_packs` (2), the customer book and projection in whole rupees, a bill's cost through a first declaration and edits after it, the contact by id, a GST pick filling its own line; pgTAP `supplier_contacts`, `product_tax_and_costs`, `cash_book_notes`, `as_sold_packs` (10); conformance (suppliers, a one-off crate alone on a bill); differential `suppliers`, `product_tax_and_costs` (a sale, an opening cost change, a Piece line, then the first declaration, cancel, restore and edit), `one_off_crate_bills`, `cash_day_notes` and `first_pack_after_sales` (loading ₹2 a packet; date-only edits move nothing, 2 pieces to 3 take 6, a crate of loose pieces doubled, cancel and Undo); app `supplier_tests`, `whatsapp_tests`, `product_tax_tests`, `crate_builder_tests`, `adjust_log_tests`, `order_groups_tests`, `rate_select_tests`, `cash_notes_tests`, `second_audit_tests` and cases in `device_tests`, `refusals/tests.rs`, `outputs/platform/tests.rs`; REST end to end for suppliers and for a bill sold before the first declaration; glue tests for the WhatsApp order of copy and open, the guarded dialogs, live searches, typed quantities, retyping a picked name and Back; Chrome tests for Esc and Back with nothing focused and for the top actions. Fifth review: app cases for the typed customer on New Bill (Save, Set customer and date, the header as typed before each Post for both roles) and Edit Bill, with a different listed name, an unlisted name, two customers of one name and the walk-in, and in `walk_in_tests` and `device_tests` (a Manager's pulled names); glue tests for a name typed over the customer Rust drew, each header box typed just before Post, Post crate bill and Owner review, a late header reply dropped, and no update from the GST, crate builder and Edit Bill search boxes; the refusal of the SQL's "Invalid receipt". A one-off headless Chrome run of the committed glue with the header's markup sent the loading charge from outside the form tag, sent the header before Post crate bill, and dropped a reply that came after a redraw (not kept as a test).

**Changed expectations, with reasons:**
1. Customers, core `customer_book_tests` and `projection_models`, app `screen_tests`, `batch1.rs`, `dec040_tests`, and core `dec040_payment_on_a_bill`: totals, Only Due and each side are whole rupees (`custBalanceMap` L1125): receivable 25,050 → 25,100 paise, a ₹0.49 advance → none, ₹0.40 due no longer in Only Due (test renamed `only_due_uses_whole_rupees_as_the_debtor_count_does`), ₹30.50 adv → "₹30 adv", ₹179.50 adv → "₹179 adv" (`Math.round(-179.5)` is -179), also on Sales.
2. `billing_tests`: Receive Payment's list says "₹70 due", the HTML's words (L5881), not "balance ₹70".
3. `screen_tests`: the Receivables card is a button with "· tap for the list"; the Collected sub-line's amounts are masked; Products' Buy cell shows "avg ₹70"; Suppliers rows have Mobile and Note / Area cells; the Order Planner opens on Low / Out only and shows "best: … @ ₹69" under the item; the Rate List rows are the HTML's picker rows; a ledger bill is a link that opens the saved bill (`data-from="customers"`).
4. `batch1_edit.rs`: the same ledger bill link.
5. `dec039_tests`, `dec041_tests`: the Rate List and Order Planner row markup as above; Reports' closing "−3" is "-3" (J2 (2)).
6. `order_groups_tests`: rows by packets (`a.st.onHand - b.st.onHand`), not pieces; the quantity box has an id so a redraw keeps its focus.
7. `device_tests`: the Order Planner's default is Low / Out only.
8. Glue: `glue-share.test.cjs` expects `link_paste` before `open_url`; `glue-behaviour.test.cjs`: Esc now closes a dialog with nothing typed (it was left open), and the key listener is the document's.
9. Signatures only: `order_add` takes the plan form (tests call `order_add_line`), `crate_item_options` takes a submit intent, `bill_image_details` takes the customer's id, New Bill's `Header` has the typed name `customer_q` (`None` where tests build it), and the conformance, differential and pg seed lists name the new supplier and cash-note commands.

No test was deleted or ignored.

**Looked at:** the saved bill and New Bill with 30 lines, the crate builder over New Bill, Edit Bill, the Dashboard and its Receivables list, Sales, Customers and a ledger, Suppliers and its form, the "Discard changes?" question, Stock and the Adjust Log, the Order Planner, the Rate List, the Cash Book entry, Products and its form, Reports, and the Manager's Sales and Customers, rendered from the app's real HTML with its shell, CSS and glue in headless Chrome at 1280×744 and 800×1224. Nothing overlaps. In portrait, wide tables (Order Planner, Products) scroll inside their own frames, as the HTML's `tableWrap` does. Two things were changed after looking: the top actions now wrap instead of hiding WhatsApp off the bar, and the Order Planner's row button is the HTML's "➕".

**Gates (offline cargo, from `phase2-local`):** `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed. `cargo test --workspace`: 1,163 passed, 0 failed, 173 ignored, at `757798b` (alm-app 273). Glue tests 75 passed; with Chrome, `tablet-parity` 8 and `esc-parity` 1 passed. `server_checks.sh` runs in CI only (Docker stays off on this Mac).

**CI** on `verify/features`: all three workflows passed at `386493e`, the fifth review's fixes (server checks run 51986346588, app builds 51986346518, Windows 51986346504), and at `c28c6ea` (server checks run 51967584760, app builds 51967584773, Windows 51967584759), with `first_pack_after_sales`, pgTAP `as_sold_packs` 10/10 and the REST test of a bill sold before the first declaration. Earlier: `21d9690` failed `product_tax_and_costs` as intended, showing the two differences that `190b170` fixed; `cb5a3a2` failed `first_pack_after_sales` on a crate's packs, fixed in `c28c6ea`; `4abde38`'s server job hit the image registry's "Data limit exceeded" and its macOS job got no runner. At `bebbd64` server checks (run 51972019896) and Windows (51972019982) passed and Android built, but no hosted macOS runner took the macOS job ("not acquired by Runner", GitHub's macOS arm64 capacity), so app builds (51972020007) shows as failed.

**Not run:** Android (see [ANDROID_PENDING](ANDROID_PENDING.md#features-the-first-audit-missed)) and the macOS app.

**Hosted (2026-12-27):** the four migrations were applied in order, each in one transaction with its ledger row. `hosted_check.sh` matched 54/54. pgTAP passed 964/964 across 30 files, each rolled back, with row counts, `authority_state` and the invoice counter identical before and after.

**Left as is:** a crate line converted by a first declaration before `20261231000000` and edited after it reports today's pack instead of the one it was sold with; the hosted project has no such rows. The legacy single-line edit still refuses a bill whose lines carry frozen packs.

**Owner questions:** the "Owner?" column of the [second pass](#html-comparison-second-pass) lists them. Among them: in the Cash Book table an amount with no note shows an empty cell though it counts in the month's expenses (HTML L8467, kept); Full + Old and New Balance are exact where the HTML uses the rounded old balance (L3829); the Dashboard counts Piece sales in packets where the HTML leaves them out (L3036-3041).

## HTML comparison, second pass

The second audit (K). The HTML (`ALM_Business_Manager.html`) was read function by function, every `VIEWS.*` and every dialog, beside the Rust that draws the same screen and the core behind each figure, in six areas. A seventh pass listed every refusal the core, the app and SQL can return. Each row below was read on both sides; a row is not marked equal unless both sides were read. The rows marked **Fixed** were changed in this round with a test each (`bebbd64`, `6b41505`, and rows 41 and 42 in `6535b22`, `a68c00d`, `b3eb3b9`); the others are recorded as read and were not reproduced in the running app. Rows fixed later name their commits; [round 1](#html-comparison-round-1) is the first such round. Synthetic development data only.

**Fixed in this round from this pass:** typing over a picked customer no longer keeps the earlier pick's id, so a payment or bill never goes to the customer picked before (Receive Payment, New Bill, Edit Bill); Enter in the Cash Book entry no longer runs "Use system figures" over the typed Cash, Paytm and PhonePe, and in the GST form it no longer adds a line; the rate list and purchase order print pages lost a Share button that shared a GST invoice; the rate list (print, copy, WhatsApp), the purchase order print and the GST invoice take the shop's name, tagline, address, mobile, FSSAI and GSTIN from Settings' Business Profile; Confirm sale leaves New Bill fresh behind the saved bill; the saved bill and purchase order pages have their own titles; Purchases no longer counts deleted suppliers; the Collected card's amounts are masked with privacy on; the ledger's Opening Balance box shows the saved opening, so saving it unchanged no longer clears it; a picked GST item fills only its own line; the saved bill's customer contact is the bill's listed customer by id, never a namesake; and the refusals below no longer show "ALM05 invalid_terms" or "ALM08 invalid_state", "Pick the order date" is no longer shown as "Pick the bill date", and the authority's own sentences ("Enter supplier", "Type an item name") reach the screen.

**Sizes:** small = a few lines in one view; large = a new feature or a stored field. **Owner?** says whether the owner needs to decide, and why.

#### Counter and Dashboard

| # | Screen or dialog | HTML | What the HTML does | What the app does | Size | Owner? |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | Counter: header subtitle | L2320 | Shop name · today's date | Fixed "What to do next · counts only" (`alm-app/src/views/nav.rs:48`) | small | **Fixed (`545ff24`)** |
| 2 | Counter: greeting | L2310, 2331 | h3 is "Good morning" (<12h), "Good afternoon" (<17h) or "Good evening" | h3 is "Counter" (`counter.rs:58`) | small | **Fixed (`545ff24`)** |
| 3 | Counter: Rate List action | L2356 | Third big button, "Rate List / Send today's prices" | Missing; only New Bill and Receive Payment (`counter.rs:58-73`) | small | **Fixed (`545ff24`)** |
| 4 | Counter: tiles | L2361-2364 | Four tiles: Sales, Stock, Purchase Orders, Customers | Only Sales and Customers (`counter.rs:74-75`) | small | **Fixed (`545ff24`)** |
| 5 | Counter: New Bill | L2354, 3368-3400 | Unsaved draft with work: asks "Unsaved bill" (Cancel, or discard and start fresh). No work: starts a fresh draft | Opens the Bill screen with whatever draft is current, without asking; fresh only if none (`counter.rs:65`, `alm-app/src/bill_entry.rs:167-169`). The Bill screen has "＋ Fresh Bill" | small | **Fixed (`28673ce`)** |
| 6 | Counter: Receive Payment | L2355, 5860 | Opens a modal over the Counter | Goes to the Receive Payment screen (`counter.rs:72`) | small | **Fixed (`28673ce`)** |
| 7 | Counter: low-stock flag | L2390 | Button; opens Reorder | Plain `div`, not clickable (`counter.rs:79-94`) | small | **Fixed (`545ff24`)** |
| 8 | Counter: open-PO flag | L2391 | Button; opens Purchase Orders | Plain `div`, not clickable (`counter.rs:95-105`) | small | **Fixed (`545ff24`)** |
| 9 | Counter: recent bill "when" | L2424-2427 | Bill dated today with a `created` stamp shows the time (hh:mm, en-IN); else the date | Always the date (`counter.rs:131-133`; `CounterRecent` carries no time, `alm-core/src/confirmation/counter.rs:52-57`) | large (needs a creation time through core) | **Fixed (`545ff24`)** |
| 10 | Counter: recent bill with no name | L2435, 2440 | Name "—", avatar "?" (empty string is treated as no name) | Unassigned: name "—", avatar "—". An empty typed name would show blank (`counter.rs:130,144`). Whether such a bill can be posted: not determined | small | **Fixed (`545ff24`)** |
| 11 | Dashboard: top buttons (KNOWN) | L2692-2699 | New Bill and Receive Payment in the header | None (`alm-app/src/views/nav.rs:110-153` has no dashboard actions) | small | **Fixed (`28673ce`)** |
| 12 | Dashboard: header subtitle | L2691 | Shop name · period label | Fixed "Sales, collections and udhaar" (`alm-app/src/views/nav.rs:51`) | small | **Fixed (`545ff24`)** |
| 13 | Dashboard: no data | L2702-2721 | If no products, sales and customers: one card "This device has no data yet" with Open Settings; nothing else | No such branch; draws the full dashboard with zeros (`dashboard.rs:79-104`) | small | Yes: the HTML text mentions Cloud Sync (removed, DEC-038), so wording is needed |
| 14 | Dashboard: unsupported records | L2725-2726 | Totals any record, with missing values as 0 | A non-cancelled sale with no bill date or `Legacy` payment, or (in window) no received amount or receipt mode, fails the whole screen (`alm-core/src/confirmation/dashboard.rs:145-186`). Whether real data can reach this: not determined | small | **No change:** no such record can exist. Posting and editing refuse a bill without a date, the paid amount and mode cannot be empty, and the import places old bills in a table of their own |
| 15 | Dashboard: hero date line | L2747-2766 | No date range shown | Extra line "start to end" (`dashboard.rs:119,126-127`) | small | Yes: keep or remove the addition |
| 16 | Profit card: tap, and Profit Breakdown dialog (KNOWN) | L2790-2791, 3042-3114 | Card opens per-item Qty / Revenue / Cost / Profit, sorted by profit, with totals | Card is not tappable, no dialog (`dashboard.rs:129-137`) | large | **Fixed (`545ff24`)** |
| 17 | Profit card: sub-line | L2790 | "N% margin · tap for breakdown" | "N% margin · estimated from FIFO cost" (`dashboard.rs:133`) | small | **Fixed (`545ff24`)** |
| 18 | Profit card: unknown cost | L3008-3027 | Always shows a figure: line with no `costAtSale` uses the product's buy rate | If any bill in the current or previous window has no frozen cost (or history errors), shows "Unavailable", no delta or margin (`insights.rs:210-233`; `alm-core/src/confirmation/sales_history/profit.rs:30-32`) | small | Yes: fallback cost vs "Unavailable"; an unknown cost in the previous window also hides the current figure |
| 19 | Collected card: tap, and Collected list (KNOWN) | L2792-2797, 3151-3250 | Card opens dated rows (bill paid and receipts) with Source, Customer, Mode, Note; Cash / Online / Total footer; bill link | Card is not tappable, no dialog (`dashboard.rs:138-148`); core already returns `collected_detail` | large | **Fixed (`545ff24`)** |
| 20 | Collected card: sub-line | L2792 | "N% of what you billed · tap for detail" | "N% of what you billed · bills ₹X · receipts ₹Y" (`dashboard.rs:141-146`) | small | **Fixed (`545ff24`)** |
| 21 | Collected sub-line in privacy mode | L2792 | Sub-line has no money | The two ₹ amounts in the sub-line have no `priv` class, so stay readable with privacy on (`dashboard.rs:74-75,141-146`) | small | **Fixed (bebbd64)** |
| 22 | Collected %: negative collections | L2786 | Shows a negative % (negative receipts are accepted) | Negative rate becomes 0% (`insights.rs:204-208`) | small | **Fixed (`545ff24`)** |
| 23 | Packets Sold, hero "pkt", Top products | L3036-3041, 3138-3147 | Whole Packet lines and Packet crate components only; Piece lines and Piece components excluded | Counts every line and component as pieces ÷ pack, so Piece sales add fractional packets and add their ₹ to Top products; products sold only by piece can appear; the delta changes too (`insights.rs:318-375`; `dashboard.rs:123,156-161,176-184`). DEC-035 does not mention excluding or including them | small | **Yes**: the HTML comment records an owner rule to exclude piece lines |
| 24 | Packets Sold: sub-line | L2799 | "whole cases billed · {period}" | "packets billed · {period}" (`dashboard.rs:159`) | small | No (follows the row above) |
| 25 | Payment mix card | L2816-2826, 2977-2982 | Donut and legend with %, nothing else | Also two rows "Cash ₹" / "Online ₹" that include receipts, so they do not match the donut (bills only); shown even with "No sales in this period" (`dashboard.rs:168,170-171`) | small | Yes: keep or remove the addition |
| 26 | Trend chart in privacy mode | L2972, 1669-1745 | Canvas; axis amounts are not blurred | Y-axis labels carry `priv` and blur (`alm-app/src/views/dashboard/charts.rs:23`) | small | **Fixed (`545ff24`)** |
| 27 | Privacy peek (all cards) | L1505-1512 | Tapping a blurred figure reveals that figure and does not open its card | CSS for `.reveal` exists (`alm-app/ui/alm.css:306`) but no script sets it; a tap on a blurred figure inside a card opens the card (`alm-app/ui/glue.js`) | small | **Fixed (`545ff24`)** |
| 28 | Top debtors: name tap | L2883 | Opens the ledger modal over the Dashboard | Switches to Customers and opens the ledger there (`dashboard.rs:194`; `alm-app/src/customers.rs:34-45`) | small | **Fixed (`545ff24`)** |
| 29 | Top customers: name tap | L2958 | Same: ledger over the Dashboard | Same switch to Customers (`dashboard.rs:242`) | small | **Fixed (`545ff24`)** |
| 30 | How old is the udhaar: bars (KNOWN) | L2928-2931 | Coloured proportional bar in each band | No bar (`dashboard.rs:211-222`) | small | **Fixed (`545ff24`)** |
| 31 | How old is the udhaar: help line (KNOWN) | L2935-2938 | "Tap a band to see exactly who owes it…" | Missing (`dashboard.rs:201-225`) | small | **Fixed (`545ff24`)** |
| 32 | Name order and ties (KNOWN: name sort) | L2876, 3261, 2584, 2669, 3148 | Equal values keep stored order (customers as added; sales newest first). Name sorts use `localeCompare` | Names sort by bytes (`alm-core/src/confirmation/owner_billing/customer_book.rs:144`). Ties: Top debtors by exact paise, then name (`customer_book.rs:75`); Receivables by name (`dashboard.rs:290`); age rows by customer id (`alm-core/src/confirmation/customer_ageing.rs:72-81`); top products and customers by draft-id order (`insights.rs:235,256,286`) | small | **Fixed (`545ff24`)** |
| 33 | Receivables and age dialogs: empty table | L3314-3316, 2646 (tableWrap 2270) | Empty row has a 📭 icon above the text | Text only (`dashboard.rs:295,374`) | small | **Fixed (`545ff24`)** |

#### New Bill, Edit Bill and the saved bill

| # | Screen or dialog | HTML | What the HTML does | What the app does | Size | Owner? |
| --- | --- | --- | --- | --- | --- | --- |
| 34 | New Bill: starting a new bill (KNOWN) | L3373-3410 | A started, unsaved bill gets "Unsaved bill": Cancel / Discard it & start new / Continue that bill. An untouched one is replaced by a fresh one. | No question. "Open #n" drops unsaved work (alm-app/src/bill_entry.rs:365-373). Counter and Sales "New Bill" just show the current draft, even an untouched one with an old date (views/counter.rs:60-66, views/sales.rs:262). | small | **Fixed (`28673ce`, `a4a1857`)** |
| 35 | New Bill: entry points | L2694, L7353, L11646 | "New Bill" on Dashboard; "New Bill" on a customer profile with the customer pre-filled; Alt+N anywhere. | None of the three (no match in views/dashboard.rs or views/customers.rs; ui/glue.js has no Alt handler). | small | **Fixed (`28673ce`)** |
| 36 | New Bill: header | L3442-3445, L3949 | Shows "Estimate #N" (next number) while billing. | "Draft #n / Provisional · Not posted" (views/bill.rs:318). The number is assigned at posting. | small | yes: follows from draft/post |
| 37 | Save Bill | L3978-3984, L4022-4132 | One press saves the bill: number, stock, balance; then the invoice opens. | "Save Bill as Draft" posts nothing (views/bill.rs:50). Owner: Save, Owner review, Review sale terms, Confirm sale (views/drafts.rs:161-229). Manager: Save, then Post bill (views/bill.rs:54-66). | large | yes: the design is documented (README, DEC-008); confirm the owner accepts the extra steps online |
| 38 | New Bill: saved drafts list | L3414-3427 | No such list; one in-memory draft. | "Saved drafts: Open #n" lists every draft ever saved, including posted ones; drafts are never deleted (views/bill.rs:320-330, alm-app/src/trial.rs:294-302; no delete in alm-store). | small | **Fixed (`28673ce`)** |
| 39 | After Owner "Confirm sale" | L3980 | `DRAFT=null`: a fresh form sits behind the invoice. | `current` is not cleared (alm-app/src/billing.rs:157-165; compare :267), so Close on the saved bill returns to the already-posted draft's form. | small | **Fixed (bebbd64)** |
| 40 | Saved bill: page header | L4430 | Titled "Estimate #N". | The "estimate" tab has no title, so it falls back to "New Bill / Provisional only; not posted", also for posted bills (views/nav.rs:87). | small | **Fixed (bebbd64)** |
| 41 | New and Edit Bill: typed customer name | L3499-3504 | Typing changes the bill's customer at once; an exact name binds that customer. | Only a pick sets the hidden id. Typing over a picked name keeps the OLD id, so Save silently uses the previous customer; typing an exact name binds nothing (views/bill.rs:304; alm-app/src/bill_entry.rs:286-298; alm-app/src/sale_edit.rs:196-215). Refusing unlisted names is settled. | small | **Fixed (`6535b22`, `a68c00d`): the typed name is read against the id; another listed name binds that customer, else Save refuses. Two customers of one name: row 253** |
| 42 | New Bill: date and loading rate | L3516-3522, L3846-3852 | Apply at once; totals follow the loading rate. | Apply only on "Set customer and date" (extra button), a customer pick, or Save. Add/remove/Set on a line redraws and drops the typed date and loading; a live row update reverts loading (views/bill.rs:318, 423-431; ui/glue.js `sendEdits`). | small | **Fixed (`6535b22`, `b3eb3b9`): the header goes to Rust as typed, the totals follow the loading charge, and a changed header leaves the bill unsaved, so Post, Post crate bill and Owner review ask for a save. "Set customer and date" stays** |
| 43 | New Bill: payment and balances | L3524-3533, L3854-3943 | Payment Mode, Paid Now, Paid Full / Full + Old / On Credit, Old Balance, Paid, New Balance are all on the form while billing. | Owner: none on New Bill ("Set during Owner review", views/bill.rs:311-319). Manager: only after Save, in the Post card (views/bill.rs:54-66). | large | yes: tied to draft/post |
| 44 | New Bill, Edit Bill, saved bill: Note | L3834-3839, L4115, L4314 | "Note (optional)" is saved with the bill and printed. | No note field anywhere (views/bill.rs, views/sale_edit.rs, alm-core bill_edit.rs:33-43, invoice_image.rs). | large | **Fixed (`64b8ae2`, `e1759b7`, `d57fe15`)** |
| 45 | Autocompletes: opening | L1646 | List opens on focus. | Opens only on typing, arrow keys or the Browse button (ui/glue.js `onInput`, `onSearchKey`, `onClick`). | small | **Fixed (`a555484`)** |
| 46 | Customer list order (KNOWN) | L3486 | `localeCompare`. | Byte order (alm-core owner_billing/directory.rs:180, :324). | small | **Fixed (`a555484`)** |
| 47 | New Bill: "＋ Add Item" / "📦 Add Crate" | L3553-3592 | Add Item appends a blank row (the lower one also focuses and scrolls to it). Both buttons appear above and below the list. | Add Item submits the picker row; with nothing picked it refuses "Add at least one item with quantity". Top pair only (views/bill.rs:108, 281-286). | small | **Fixed (`a555484`)** |
| 48 | New and Edit Bill: item suggestions | L3663-3670 | Each row shows "company · stock N". | Name only (alm-app/src/bill_entry/search.rs:102-108; alm-app/src/sale_edit.rs:626-631). | small | **Fixed (`a555484`)** |
| 49 | New and Edit Bill: unlisted or retyped item | L3679-3688, L4098-4099 | An item box is editable on every row; a typed name with no product is billed as typed. | Catalog products only; a row's name is fixed text (views/bill.rs:403; views/sale_edit.rs:167). | large | yes: does the shop bill items not in Products? |
| 50 | New Bill: focus after picking | L3672-3677 | Focus goes to that row's Qty. | Screen is redrawn; focus is not restored (ui/glue.js `show`). | small | **Fixed (`7d0bd41`)** |
| 51 | Rate and Qty boxes: focus | L3718, L3729, L3784, L3794 | Focus selects the whole value, so typing replaces it. | No select on focus (ui/glue.js). | small | **Fixed (`7d0bd41`)** |
| 52 | Lines: Pcs/Pkt | L3695-3698 | "—" when the product has no pieces per packet. | Shows 1 (alm-core owner_billing/new_bill.rs pack `unwrap_or(MIN)`; views/sale_edit.rs:96). | small | **Fixed (`a555484`)** |
| 53 | Lines: quantity | L3724-3739, L4010-4012, L4093, L4106 | Any number, including decimals (0.5 crate) and negatives; rows with 0 or blank are dropped at save. | Positive whole numbers only; 0 or blank is refused (alm-app/src/bill_entry.rs:377-381; alm-app/src/sale_edit.rs:76-78, 233-242). | large | yes: does the shop bill fractions or negative (return) lines? |
| 54 | Lines: blank rate | L4092, L4105 | A blank rate saves as ₹0. | A blank rate goes back to the default price (alm-app/src/bill_entry.rs:146-154; alm-app/src/sale_edit.rs:266-271). | small | no: the app is safer; keep or match |
| 55 | Paid Now: odd input | L3863, L4114 | Blank or non-numeric counts as 0; negative is accepted. | Negative and non-numeric are refused; blank is refused on Owner review (views/payment.rs:78 `required`; alm-app/src/billing.rs:85). | small | no |
| 56 | New Bill: crate row | L3780-3803 | Rate and Qty are editable and update totals live. | Rate is read-only (change it via ✎ edit); Qty needs "Set" (views/bill.rs:193-216). Edit Bill matches the HTML. | small | **Fixed (`7d0bd41`)** |
| 57 | New Bill: totals card and money format | L394-401, L3900-3915 | "Items total (N pkt)", "Loading/Delivery", "Bill Amount" in whole rupees; amounts without trailing ".00". | No packet count; "Loading"; extra Taxable/CGST/SGST rows when GST splits exactly; Bill Amount with paise; amounts always 2 decimals (views/bill.rs:378, 415-455). Edit Bill also shows 2 decimals. | small | yes: keep the GST rows on an estimate? |
| 58 | Full + Old, New Balance (KNOWN) | L3829, L3887, L3930 | Use the rounded old balance. | Exact, on purpose: the exact amount clears the balance (views/payment.rs:26-30, 111-121; views/sale_edit.rs:291-301). An advance larger than the bill gives 0, not a negative Paid. | small | no: kept on purpose |
| 59 | Save refusals | L4027-4038 | Order: items, then "Choose a customer (or 'Local - Neighbor')", then "Pick the bill date". | Customer first ("Select a connected customer."), also for "Set customer and date", so date/loading cannot be set before a customer; then date, loading, "Add at least one item before saving." (alm-app/src/bill_entry.rs:292-327). | small | **Fixed (`a555484`)** |
| 60 | Edit Bill: customer note | L3506-3515 | Phone, Old balance/Advance, duplicate-name warning. | Balance only; no phone, no duplicate-name warning (views/sale_edit.rs:242-252). | small | **Fixed (`a555484`)** |
| 61 | Saved bill on screen, Print, Save PDF | L4235-4320, L4436-4457 | Full estimate: shop name, tagline, address, mobile, ESTIMATE, customer mobile and address, # / Item / Pack / MRP / Pcs/Pkt / Rate / Pkt / Amount, crate contents, loading "(N pkt × ₹r/pkt)", running-total note, Note, footer (slogan, E& OE, Proprietor); `fmtN` money. | Bare four-column table (Item, Quantity, Rate, Amount) with FSSAI/GSTIN lines only. No shop name, address or mobile, none of the other items above; money is "₹1234.00" with no grouping (alm-core estimate.rs:179-273; views/invoice.rs:50-52). Print and PDF print this page. | large | **Fixed (`f8b205d`, `09f6dc1`, `8ac55ff`)** |
| 62 | Print / PDF file name | L4442, L4453 | Window title "Estimate-N-Customer" names the PDF. | Android passes that title; desktop `print_page` does not set it (alm-app/src/commands.rs:189-198; ui/glue.js `print`). Resulting desktop file name not verified. | small | **Fixed (`09f6dc1`, `8ac55ff`)** |
| 63 | Saved bill: customer contact | L4237, L4769-4770 | Mobile and address by customer id. | Looked up by NAME, first match (alm-core bill_image_details.rs:38-42; alm-app/src/outputs.rs:77-79, 130-132). With duplicate names, WhatsApp can open the wrong person's chat. | small | **Fixed (bebbd64)** |
| 64 | Image and WhatsApp: blank shop details | L4282-4286, L4462 | Uses `DB.meta`; blank stays blank. | Blank name or address falls back to the synthetic trial seller (alm-app/src/outputs.rs:226-243). | small | **Fixed (`a555484`)** |
| 65 | WhatsApp share of the image | L4775-4802 | Shares with title and text "Shop — Estimate #N"; file "Estimate-N.png". | No title or text; file "Bill-N.png" (ui/glue.js `share_file`; alm-app/src/outputs.rs:93). | small | **Fixed (`09f6dc1`)** |
| 66 | Saved bill: buttons | L4404-4429 | Modal: Close, Print, Save PDF, WhatsApp, Next Bill. | A full screen with the same buttons plus "🖼 Image" (views/invoice.rs:45-52). | small | no |

#### GST invoices, Sales, Receive Payment, Cancel and Undo

| # | Screen or dialog | HTML | What the HTML does | What the app does | Size | Owner? |
| --- | --- | --- | --- | --- | --- | --- |
| 67 | Receive Payment: retyping the customer | L5887-5891 | Typing in the box drops the earlier pick; only a unique exact name re-selects. | The hidden `customer` id keeps the earlier pick while the visible text is edited. Save uses the id only (`customer_q` is ignored), so **the payment goes to the previously picked customer** (app/views/receipt.rs:21; app/receipts.rs:16-22; ui/glue.js:415 does not clear it). | small | **Fixed (bebbd64)** |
| 68 | GST form: bill total with paise | L5038-5039, L5086, L5746 | Grand total is rounded to the rupee; invoice prints a "Round Off" row. | Any total that is not a whole rupee is refused: "Totals unavailable: check the amounts", and Save says "This amount can't be split into exact GST." (core/gst_standalone_totals.rs:104-106; app/refusals.rs:65). No Round Off row (app/gst_print/parts.rs:138-159). Recorded as tested behaviour in docs/RESULTS.md:216; no DEC found. | small-medium (core + print) | **Fixed (`6805793`)** |
| 69 | GST form: picking an item | L5220-5231, L5661-5664 | Fills only the picked line. | Refills **every** named line: HSN, GST %, pack and product are reset, rate if 0. Manual HSN/GST overrides on other lines are lost (core/gst_standalone/form.rs:234-260; app/gst_sales.rs:107). | small | **Fixed (bebbd64)** |
| 70 | GST form: GSTIN drives state | L5385-5391, L5421-5455, L5575-5579 | GSTIN is uppercased; its first two digits set State, State Code and Place of Supply, and lock State/Code. Notes show "auto-set", "not recognised" and the live 15-character warning. | None of it. State stays UP/09 unless typed, so an out-of-state buyer is taxed CGST+SGST instead of IGST. No uppercasing (app/views/gst_sales/form.rs:54-77; app/gst_sales.rs:217-226 refreshes lines only). | medium (state table + live header) | **Fixed (`6805793`, `aaa2867`)** |
| 71 | GST invoice: seller block | L4990, L4999, L5076, L5097 | Name, address, FSSAI, GSTIN and seller state code come from the business profile (`DB.meta`). | Hard-coded synthetic `SELLER`; editing the profile in Settings does not change the invoice (app/render.rs:279; app/trial.rs:22-27; app/outputs.rs:207; app/outputs/regen.rs:33). Seller code is fixed "09". | small | **Fixed (`bebbd64`, `6805793`)** |
| 72 | GST invoice: buyer fallback | L5049-5056 | Blank address/GSTIN/phone on the bill are taken from the linked customer. | `party(None)`: no fallback (app/gst_print/parts.rs:88). | small | **Fixed (`aaa2867`)** |
| 73 | GST form: pick customer | L5371-5393 | Fills GSTIN from the customer and derives state; suggestion sub-line is GSTIN or mobile. | GSTIN is always cleared (the directory holds none); sub-line is mobile only; no state derivation (core/owner_billing/directory.rs:203-216; app/gst_sales.rs:35). | medium (needs customer GSTIN) | **Fixed (`aaa2867`, `28673ce`)** |
| 74 | GST form: typed customer name | L5459-5463 | Editing the name keeps `customerId`. | Changing the name clears `customer_id` (app/gst_sales.rs:50-55). No visible effect today because of the missing fallback above. | small | no: kept on purpose. With the link kept, a blank address or GSTIN would print the earlier customer's under the new name |
| 75 | GST form: invoice number | L5501-5505 | Editable free text; Owner can set the number. | Read-only; the authority allocates it (app/views/gst_sales/form.rs:51,78; app/gst_sales.rs:123-131). | medium (authority) | yes, manual numbering against server allocation |
| 76 | GST form: quantity and rate input | L5683-5700, L5773 | Decimal quantity (e.g. 2.5 cases); negative qty/rate are accepted. | Quantity and pack are whole numbers only; negative rate refused; rate over 2 decimals refused (core/gst_standalone/form.rs:83-92, 270-274). | medium | yes, are fractional or negative GST lines used? |
| 77 | GST form: E-Way warning | L5535-5544 | Live red warning while the number is not 12 digits. | Only refused on Save (app/views/gst_sales/form.rs:93-98). | small | **Fixed (`aaa2867`)** |
| 78 | GST form: Enter key | L5457-5575 | Enter in a field does nothing (no form). | Implicit submit presses the first submit button, "＋ Add Line", adding a blank line (app/views/gst_sales/form.rs:47,127). | small | **Fixed (bebbd64)** |
| 79 | GST form: header and topbar | L5346-5350 | Title "GST Invoice", sub "ALM/yy-yy/N · not linked to stock or dues", "← Back to list". | Title stays "GST Sales"; "＋ New GST Invoice" stays on the form (resets it); no Back button in the topbar (app/views/nav.rs:83-86, 110-111). | small | **Fixed (`aaa2867`)** |
| 80 | GST Sales: leaving the form | L5233 | Returning to GST Sales always shows the list; the draft is dropped. | `gst_form` survives navigation; the form reappears, holding only what was last submitted (app/commands.rs screen handler; app/render.rs:81-83). | small | **Fixed (`aaa2867`)** |
| 81 | GST form: after Save | L5618-5619, L5841-5843 | Button "Save & View Invoice"; toast "GST invoice saved ✓ (stock & dues unchanged)"; opens the invoice. | Button "Save GST Invoice"; returns to the list with "GST invoice X saved ✓"; invoice not opened (app/views/gst_sales/form.rs:117; app/gst_sales.rs:138-139). | small | **Fixed (`aaa2867`)** |
| 82 | GST form: items grid and totals | L5593-5597, L5629-5637, L5714-5766 | "＋ Add Item"; no Pack column; money as `fmtN` (₹1,250); "Invoice Total" rounded to rupee. | "＋ Add Line"; extra "Pack" column; "Rate ₹ (incl.)"; always 2 decimals; label "Total" (app/views/gst_sales/form.rs:127-150, 172-181). | small | **Fixed (`aaa2867`)**; the Pack column stays |
| 83 | GST view dialog | L5135-5163 | Modal "GST Tax Invoice — INV-N" with GST 2.0 rates help text; Close, Print, Save PDF. | Full screen "GST invoice" / "Standalone synthetic invoice"; other help text; extra "Share" (plain-text summary) (app/views/gst.rs:4-11; app/views/nav.rs:81,113-114; app/commands.rs:202-218). | small | **Fixed (`aaa2867`)**; still a page, with its Share button |
| 84 | GST invoice: odd-basis-point rate | L5042, L5046 | CGST/SGST rate column shows exact half (0.25% gives 0.125%). | Integer halving shows 0.12% (app/gst_print/parts.rs:57). Label only. | small | **Fixed (`aaa2867`)** |
| 85 | GST list: Cancel | L5275-5287 | Confirm dialog explaining number stays used, stock/dues unaffected; Cancel / Yes, continue. | Inline `<details>` with one confirm button; explanation shortened (app/views/gst_sales.rs:48). | small | **Fixed (`aaa2867`)** |
| 86 | GST list: Delete | L5289-5297 | Confirm dialog "Delete this GST invoice permanently?… Use Cancel instead…". | Inline `<details>` "Delete permanently"; no warning text (app/views/gst_sales.rs:54). | small | **Fixed (`aaa2867`)** |
| 87 | GST list: help text | L5250 | "…never changes stock, dues, or the dashboard. Day-to-day billing stays in New Bill / Sales." | "…never changes stock, customer balance (udhaar) or sales reports." (app/views/gst_sales.rs:27). | small | **Fixed (`aaa2867`)** |
| 88 | Sales: Export (known) | L5981-5984 | "⬇ Export" on Sales. | None on Sales (app/views/sales.rs:262); "⬇ Sales CSV" only on Reports (app/views/nav.rs:131-132). | small | **Fixed (`a555484`)** |
| 89 | Sales: Profit breakdown (known) | L6097-6100, L3042 | Est. Profit KPI is tappable, "tap for breakdown ▸". | Not tappable, blank sub-line (app/views/sales.rs:143). Dashboard's one also missing. | large | **Fixed (`a555484`)** |
| 90 | Sales: Collected list (known) | L6101-6109, L3151 | Collected KPI opens every bill and payment behind it. | Not tappable, no "▸" (app/views/sales.rs:137-141). Dashboard's one also missing. | large | **Fixed (`a555484`)** |
| 91 | Sales: live search (known) | L6003-6007 | Filters as you type (also Customers/Products/Stock). | Needs Enter or "Filter" (app/views/sales.rs:264-268). | medium | **Fixed (`a555484`)** |
| 92 | Sales: date filters | L6014-6027 | Changing From/To re-filters at once. | Needs "Filter" (extra button) (app/views/sales.rs:266-268). | small | **Fixed (`a555484`)** |
| 93 | Sales: New Bill | L5979, L3373-3410 | Starts a fresh bill; if one has unsaved work, asks Cancel / Discard it & start new / Continue that bill. | Opens the New Bill tab with whatever is there; no question (app/views/sales.rs:262). Button sits in the page body, not the topbar. | medium | **Fixed (`28673ce`)** |
| 94 | Sales: extra elements | L5976-6069 | None. | "Owner review" button and "Synthetic development records · posted data…" line (app/views/sales.rs:262-263). | small | yes, keep them in production? |
| 95 | Sales: KPI icons | L6097-6110 | Each KPI has an emoji icon. | No icons (app/views/sales.rs:151). | small | **Fixed (`a555484`)** |
| 96 | Sales: Balance tooltip | L6138 | Title says customer's current balance or this bill's balance. | No tooltip (app/views/sales.rs:234). | small | **Fixed (`a555484`)** |
| 97 | Sales: Balance of an unlisted typed name (known) | L6112-6115 | Shows the bill's own balance. | Same rendering, but such a bill cannot be made in the app (DEC-038) (app/views/sales.rs:214-226). | n/a | no |
| 98 | Sales: row actions | L6142-6161 | View, ✎ Edit, WA, 🚫 Cancel. | View, 🖼 Image (extra), WA, "Edit" (no ✎), 🚫 Cancel (app/views/sales.rs:196-203). | small | **Fixed (`a555484`)** |
| 99 | Receive Payment: Note | L5921-5927, L5950 | Optional Note saved on the payment. | No field; not stored (app/views/receipt.rs:19-25; app/receipts.rs:17-22). | medium (intent, store, SQL) | **Fixed (`54f0889`, `28673ce`)** |
| 100 | Receive Payment: preselected customer | L5870-5871, L7360 | Opened from a customer's ledger with that customer filled and balance shown. | Ledger button opens a blank screen (app/views/customers.rs:203). | small | **Fixed (`28673ce`)** |
| 101 | Receive Payment: balance line | L5893-5898 | "Current balance: ₹X" under the chosen customer. | None; "₹X due" appears only in the suggestion list (app/views/receipt.rs). | small-medium | **Fixed (`28673ce`)** |
| 102 | Receive Payment: exact typed name | L5887-5891 | A unique exact name selects the customer without picking. | Must pick from the list, else "Choose a customer." (app/receipts.rs:50). | small | **Fixed (`28673ce`)** |
| 103 | Receive Payment: entry points | L2695-2699, L7096-7099 | Topbar button on Dashboard and Customers; opens over the current screen. | Sidebar tab, Counter and ledger only; no Dashboard or Customers topbar button (app/views/nav.rs:119-121). | small | **Fixed (`28673ce`)** |
| 104 | Receive Payment: dialog | L5928-5964 | Modal with × and "Discard changes?" guard; after save closes and refreshes the screen underneath. | Full screen, no guard; stays on the blank form (app/render.rs:203-206; app/receipts.rs:75-76). | medium | **Fixed (`28673ce`)** |
| 105 | Receive Payment: amount rules | L5935 | Refuses only zero/blank/non-number. Negative (a correction) and any decimals accepted. | Refuses negative and more than 2 decimals (app/receipts.rs:63-64; core receive_payment.rs:104). | small (SQL already allows negative) | yes, are negative receipts used as corrections? |
| 106 | Receive Payment: messages | L5932-5955 | "Pick a customer", "Enter amount", "Payment of ₹X recorded ✓". | "Choose a customer.", "Enter a positive amount with up to two decimal places.", "Standalone payment recorded <authority>." (no amount) (app/receipts.rs:48-50,69). Extra "Local simulation only" line even on a REST authority (app/views/receipt.rs:20). | small | **Fixed (`28673ce`)**; the refusal of a negative amount keeps its own words (row 105) |
| 107 | Customer suggestions order (known) | L5371, L5877 | `localeCompare` order. | Byte order, so capitals sort before lowercase (core/owner_billing/directory.rs:180). | small | **Fixed (`a555484`)** |

#### Purchase orders and Customers

| # | Screen or dialog | HTML | What the HTML does | What the app does | Size | Owner? |
| --- | --- | --- | --- | --- | --- | --- |
| 108 | Print screen: Share button | L6903-6906 | PO dialog offers only Close, Save PDF/Print, WhatsApp | The PO print reuses the GST screen, so it has a Share button that calls `share_text`, which shares a **GST invoice summary** (or errors "GST bill missing"), not the PO (alm-app/src/views/gst.rs:4-10; alm-app/src/commands.rs:202-219; alm-app/src/render.rs:320-332) | small | **Fixed (bebbd64)** |
| 109 | Printed PO: shop details | L6778-6790 | Shop name, address and mobile from Settings (`DB.meta`) | Always the synthetic `SELLER` name and address with a blank mobile; the saved business profile is ignored (alm-app/src/outputs/purchase.rs:85-91). WhatsApp text does use the profile name | small | **Fixed (bebbd64)** |
| 110 | List: Suppliers KPI | L6316 | Counts suppliers on file; deleted ones are gone | `suppliers.len()` includes soft-deleted suppliers (core/purchase_orders/order_list.rs:88; core/purchase_orders/supplier_prices/contacts.rs:131) | small | **Fixed (bebbd64)** |
| 111 | Receive: blank Rate ₹ | L7031-7043 | Blank or 0: receipt logged at 0; PO line rate, buy price, margin and supplier price untouched | Blank means "use the PO line rate", which then **overwrites** buy price, margin and supplier quote. Typed 0 matches HTML (core/purchase_orders/receive_form.rs, `line_from_text`; core/purchase_orders/receiving.rs) | small | **Fixed (`3a457b6`)**: blank is 0 (DEC-042) |
| 112 | Receive: quantity and rate input | L6981-6984, 7027 | `+value\|\|0`: fractions allowed (2.5 cases); junk or negative silently skipped; keyboard `decimal` | Whole digits only; anything else refuses the whole save with "Enter at least one quantity to receive". Keyboard `numeric`. A junk rate also refuses (core/purchase_orders/receive_form.rs `line_from_text`; vP receive_form) | small | yes: are fractional cases received (since `3a457b6` a quantity that is not a whole number is refused in those words) |
| 113 | New / Edit PO (known) | L6301, 6340, 8058, 8325; form 6521-6776 | ＋ New Purchase Order; Edit while Pending; also started from Stock and Reorder. Form: PO number, supplier autocomplete, date, item lines with "buy ₹ · stock" hints and rate prefill, add/remove line, guard, refusals "Enter supplier / Add at least one item with an order quantity / Pick the order date", new supplier auto-added | No New or Edit button in Purchases (vP:80-101). Only the Order Planner creates a PO (alm-app/src/order.rs `order_po`) | large | **Fixed (`484e659`, `3a457b6`)** |
| 114 | List: empty text | L6322 | "…click ＋ New Purchase Order to place one…" | "…plan one in the Order Planner…" (vP:67) | small | **Fixed (`3a457b6`)** |
| 115 | List: View dialog (`showPO`) | L6332, 6848-6922 | Header (PO no, supplier, date, status); table Item, Pack, MRP, Ordered, Received, Cancelled, Remaining; Print, WhatsApp, Receive Goods | No View. Completed and Cancelled orders' lines cannot be seen on screen (print shows ordered only); Cancelled quantity is shown nowhere (vP:75-116) | large (new dialog) | **Fixed (`3a457b6`)** |
| 116 | List: ✕ Delete PO | L6342-6356 | Confirm, with a stock-goes-back-down warning if anything was received; removes PO, reverses receipts, logs `po-delete` | No delete button or command (core has `legacy_delete.rs`, not wired). Note: the app's PO number is list position (order_list.rs:56), so a delete would renumber later POs; HTML keeps `po.no` (6244-6249) | large | **Fixed (`ed7f481`, `82ef3f5`)**: the Owner may (DEC-042) |
| 117 | List: Recv / Ordered cell | L6364 | "4 / 10 · 6 left" | "4 / 10", no "left" (vP:110-116) | small | **Fixed (`3a457b6`)** |
| 118 | List: Value column | L6369-6383 | No value column | Extra "Value" column for the Owner (vP:71, 102-106) | small | **Fixed (`3a457b6`)**: dropped |
| 119 | List: status badge colours | L6285-6296 | Pending amber, Partially Received blue, Completed green, Cancelled red | Pending **red** (`low`), Partially amber (`credit`), Completed green, Cancelled red (vP:14-21) | small | **Fixed (`3a457b6`)** |
| 120 | List: Print / WhatsApp placement | L6897-6910 | Inside the View dialog | On every list row (vP:78-83) | small | **Fixed (`3a457b6`)** |
| 121 | WhatsApp PO | L6811-6837 | Renders the order as a PNG: native share, else download it and open the supplier's chat. Text only if the image fails | Text message only, never an image (alm-app/src/reminders.rs:62-128) | large | **Fixed (`fbbdaea`)** |
| 122 | Print: how it opens | L6905 | Popup titled `Order-PO-001-<supplier>` (the PDF name) | In-app tab with no Close/Back; print title is `PO-001`; the page header reads "New Bill / Provisional only; not posted" because `poprint` has no title entry (alm-app/src/render.rs:320-332; alm-app/src/views/nav.rs:87) | small | **Fixed (`3a457b6`)**; still a page, with Close |
| 123 | Receive: container | L6935-7065 | Guarded modal (asks before discarding typed values) | Inline card above the list; no discard question; leaving the screen loses typed values and the card is still open on return (vP:120-183; cP:75-90) | small | **Fixed (`3a457b6`)** |
| 124 | Receive: heading and help | L6936-6955, 7061 | Title "Receive Goods — PO-001"; help explains stock and rate write-back and names PO and supplier; date hint "backdate if the truck came earlier — keeps FIFO order right" | "Receive goods — <supplier>"; **no PO number**, no help, no hint (vP:136) | small | **Fixed (`3a457b6`)** |
| 125 | Receive: columns and buttons | L6956-7006, 7059 | Item, Ord, Recvd, Remaining (red if >0), Rate ₹, Receive now; "Close", "Receive Goods" | Adds Pack and MRP; Rate after Receive now; no red; "Cancel", "Save receipt" (vP:136, 182) | small | **Fixed (`3a457b6`)** |
| 126 | Receive: cleared date | L7040 | Blank date saves as today | Field is `required`, so save is blocked (vP:136) | small | **Fixed (`3a457b6`)** |
| 127 | Receive: success toast | L7054 | "Goods received ✓ stock & supplier rates updated" | "Goods received ✓ — stock and lots updated" (cP:70) | small | **Fixed (`3a457b6`)** |
| 128 | Close Remaining | L7007-7021, 7069-7088 | Button in the Receive dialog; confirm "Close remaining quantity? … marked Cancelled … PO becomes Completed. Stock is not changed."; toast "Remaining closed — PO completed"; closes dialog | A disclosure on the list row, "Close N unreceived (no stock change)"; no confirm text, no success message; an open receive card for that PO stays open (vP:93-99; cP:100-119) | small | **Fixed (`3a457b6`)** |
| 129 | Supplier "bought" value (`liBought`) | L6257-6261 | A receipt with rate 0 is valued at the line rate | Valued at 0 (core/purchase_orders/supplier_book.rs:40-62) | small | **Fixed (`f06df4d`)** |
| 130 | Ledger: Opening form wipes the balance | L7241-7245, 7306 | Edit shows the current opening balance prefilled | "Save opening" has an empty amount and date; pressing it blank **saves 0** and clears the date. Current value is not shown in the form (vC:216; cC:128-152; core/customer_opening.rs) | small | **Fixed (bebbd64)** |
| 131 | Ledger: same-day order | L7395 | Date, then creation time (oldest first) | Once a customer has any receipt, same-day bills (no creation key) all sort before receipts and in **reverse invoice order**; without receipts, ascending. Running balances differ mid-day (core/customer_accounts.rs:244-262) | small | **Fixed (`54f0889`, `57cf353`)** |
| 132 | Ledger: bill item count | L7379 | "(X items)" counts crate lines too | `draft().lines().len()` leaves out crate rows; a crate-only bill would read "0 items" (vC:228). By code reading only | small | **Fixed (`28673ce`)** |
| 133 | Ledger: Opening row | L7369-7375 | Always present, dated the customer's creation date | Only if an opening was saved; date is whatever was typed (blank allowed). A new customer's ledger is an empty table with no "No transactions" (core/customer_accounts.rs:232; vC:218-250) | small | **Fixed (`398b498`, `28673ce`)**; without a date unless one was saved before. The HTML never stores a customer's creation date, so its own is blank too |
| 134 | Add / Edit: Opening Balance | L7241-7265, 7306 | In the form, with help text; can be set while adding | Not in the form; add first, then set it on the Ledger (Owner only) (vC:168-183, 216) | small | **Fixed (`28673ce`)**, the Owner's (DEC-042) |
| 135 | Add / Edit: rename (known) | L7308, 776-783 | Name editable; old bills and payments follow | Name is read-only (vC:169-171) | large | **Fixed (`398b498`, `54f0889`, `28673ce`)**, the Owner's (DEC-042) |
| 136 | Add / Edit: GSTIN (known) | L7246-7262, 7307 | Optional GSTIN, shown on GST invoices | No field (vC:171) | large (new stored field) | **Fixed (`398b498`, `54f0889`, `28673ce`)**, the Owner's (DEC-042) |
| 137 | Edit: Delete (known) | L7269-7286 | Delete with confirm; refused while a balance or advance remains | No delete (vC:171) | large | **Fixed (`398b498`, `54f0889`, `28673ce`)**, the Owner's (DEC-042) |
| 138 | Top: Receive Payment (known) | L7096-7099 | Button opens the payment dialog | Only ＋ Add Customer (alm-app/src/views/nav.rs:119-121) | small | **Fixed (`28673ce`)** |
| 139 | Search (known) | L7129-7132 | Filters as you type | Needs Search or Enter (vC:84) | small | **Fixed (`a555484`)** |
| 140 | Search: spaces | L7155 | No trimming; name or mobile contains the text | Name is trimmed, mobile is not; all-spaces shows everyone (vC:30; alm-core/src/projection.rs:420-450) | small | **Fixed (`a555484`)** |
| 141 | Only Due: search box | L7136-7140 | Box keeps its typed text | Box is cleared (cC:25-30) | small | **Fixed (`a555484`)** |
| 142 | Sort (known) | L7156 | `localeCompare` | Byte order (projection.rs:455) | small | **Fixed (`a555484`)** |
| 143 | Ledger: New Bill (known) | L7349-7355 | Opens New Bill for this customer | Missing (vC:203) | small | **Fixed (`28673ce`)** |
| 144 | Ledger: Receive Payment (known) | L7356-7362 | Closes ledger; payment dialog with this customer chosen | Goes to Receive Payment with no customer; the ledger reopens on returning to Customers (vC:203; `customers.open` is not cleared) | small | **Fixed (`28673ce`)** |
| 145 | Ledger: payment note (known) | L7389 | "Payment (Cash) — note" | No note (vC:230-233) | large (new stored field) | **Fixed (`54f0889`, `28673ce`)** |
| 146 | Ledger opened from Dashboard | L7325-7437 | Modal over the current screen | Switches to Customers and opens the ledger there; closing leaves you on Customers (cC:34-45) | small | **Fixed (`545ff24`)** |

#### Products, Crates, Stock, Reorder and the Cash Book

| # | Screen or dialog | HTML | What the HTML does | What the app does | Size | Owner? |
| --- | --- | --- | --- | --- | --- | --- |
| 147 | Stock: Stock Value and Lots after a count raises stock | L8071-8077, 1308-1337, 8233-8248 | An adjustment is not a lot (it only changes how much of the lots is consumed). Stock Value and lot values are always numbers. | An upward count adds a lot with no cost (catalog/physical_count.rs:270-280; SQL 20261227000000 count_stock). Stock Value becomes "Unknown" (catalog/stock_list.rs:86-94; SQL 20261207030000:127-133), and Lots shows "—" and "Remaining value Unknown" (catalog/stock_lots.rs:98-113). Opening Stock Cost cannot fill it (it touches undated lots only, catalog/product_costs.rs:115-124). | large | **Fixed (`c62f046`, `24db6e0`)**: the last buy price, else the newest lot's rate, else 0 (DEC-042) |
| 148 | Cash Book: Enter key in Add/Edit Entry | L8535-8661 | No form; Enter does nothing. | "Use system figures" is the form's first submit button (views/cashbook.rs:174-177, 241), so by HTML form rules Enter in any box runs it and overwrites Cash, Paytm and PhonePe. Not run. | small | **Fixed (bebbd64)** |
| 149 | Products compare: first quote for a product | L7738-7765, 7864 | A quote can be typed in the product form, or in the per-product compare (row ⚖), which lists the product even with no quotes. | Compare lists only products that already have a quote (catalog: purchase_orders/supplier_prices.rs:278-287), and the product form has no quote boxes. A first quote can only arrive by receiving goods. | large | **Fixed (`0fe0142`)** |
| 150 | Products: Supplier Buy Prices in form (known) | L7715-7765 | Per-supplier price boxes and "＋ Supplier". | Missing (views/products.rs:121-165). | large | **Fixed (`0fe0142`)** |
| 151 | Products: "⚖️ Compare Suppliers" and row "⚖" | L7464-7467, 7558-7561 | Top button and per-row button open the compare dialog. | Neither exists (views/nav.rs:128-130; views/products.rs:84). Compare is an inline card on Suppliers (views/suppliers.rs:83-130). | large | **Fixed (`0fe0142`)** |
| 152 | Price compare: saving | L7845, 7906-7913 | Saves on each cell change; "Edit any supplier's buy rate — saved automatically. Green = cheapest." | Per-row "Save" button (views/suppliers.rs:86, 125). | small | **Fixed (`0fe0142`)** |
| 153 | Price compare: figures, supplier add, empty state | L7846-7863, 7899, 7888-7890, 7926 | Our Buy "—" when 0; Best "name ₹38.5" (exact); "＋ Supplier" in dialog; empty text "No supplier price data — …". | Our Buy "₹0"; Best "name @ ₹39" (rounded to rupees); no "＋ Supplier" here; no empty row (views/suppliers.rs:91-130). | small | **Fixed (`0fe0142`)** |
| 154 | Products and Stock: duplicate-names banner | L7447-7461, 7474-7475, 8062-8063 | Red card listing duplicate product names. | No equivalent. New duplicates are refused (catalog/product_entry.rs:375-383; SQL 20261124000000:686). Whether any path can still create them was not determined. | small | **Fixed (`0fe0142`)** |
| 155 | Products and Stock: search (known) | L7491-7494, 8093-8096 | Filters as you type. | Needs Enter (Stock also has a "Search" button) (views/products.rs:58; views/stock.rs:137). | small | **Fixed (`a555484`)** |
| 156 | Products: Enter in search with a brand chip on | L7491-7510 | Search and brand filter are independent. | "All" is the first submit button and sends brand="" (views/products.rs:58), so Enter clears the selected brand. Not run. | small | **Fixed (`a555484`)** |
| 157 | Products: "All" chip highlight | L7497-7503 | "All" is a pill, lit when no brand is chosen. | Plain button, never lit (views/products.rs:58). | small | **Fixed (`0fe0142`)** |
| 158 | Products: name sort (known) | L7476 | Listed as localeCompare vs bytes. In L7447-8718 there is no localeCompare call; brand chips use plain `.sort()`, which matches the app's byte order. | catalog/product_list.rs:164-206. The localeCompare sites are outside this area. | small | **Fixed (`a555484`)** |
| 159 | Products list: Margin colour | L7545-7547 | Green when above 0. | No colour (views/products.rs:84). | small | **Fixed (`0fe0142`)** |
| 160 | Products list: Stock cell | L7524, 7550-7555 | Stock text is red when low; no unit suffix. | Not red; adds " pkt" (views/products.rs:84). "low" tag is equal. | small | **Fixed (`0fe0142`)** |
| 161 | Add/Edit Product: container | L7829-7832 | Guarded modal titled "Add Product" / "Edit Product"; Esc or backdrop asks to discard. | Inline card titled "🥤 Product"; no Esc, backdrop or discard question (views/products.rs:151). Enter saves. | small | **Fixed (`0fe0142`)** |
| 162 | Add Product: defaults | L7610-7618, 7637-7668 | Reorder Level prefilled with the default (5); number boxes show "0". | Reorder Level blank (catalog/product_entry/supplier_prices.rs:29; saving still applies the default). Money boxes show "0.00". | small | **Fixed (`0fe0142`)** |
| 163 | Add/Edit Product: Opening Stock Cost blank or 0 | L7661-7665, 7806, 1234 | Blank clears it (auto = avg cost); 0 also means auto. | Blank leaves the old lot cost (catalog/product_costs.rs:80-82; SQL 20261229000000:138). 0 sets the opening lots' cost to ₹0. | small | **Fixed (`0fe0142`)** |
| 164 | Add/Edit Product: bad number input | L7792-7812 | Junk becomes 0 (Pcs/Packet 1); negatives accepted; negative reorder becomes 0; decimals allowed. | Refused with a message (catalog/product_list.rs:125-151; products.rs:49-60, 98-134). | small | Yes: strict refusal vs silent 0. |
| 165 | Product delete: extra refusals and wording | L7773-7779 | Always deletes after confirm. | Also refuses a product with pending PO quantity or in a crate template (catalog/product_delete.rs:26-39; SQL 20261209040000:21-28). DEC-038 records only the posted-bill case. The local message for all three is "This product is on posted bills." (alm-app/src/refusals.rs:58). REST wording not determined. | small | Yes: keep the two extra refusals? Wording needs fixing either way. |
| 166 | Product delete: confirmation | L7773 | Modal "Delete X?". | Inline "Delete X? Yes, delete" (views/products.rs:141-149). | small | **Fixed (`0fe0142`)** |
| 167 | Product rename: Godown rows | L7814, 748-750 | Renames the matching Godown rows (and legacy name-linked crate parts). | Godown rows keyed by name are not renamed (catalog/product_entry.rs:361-481; no SQL update of godown_rows). Crates and stock are id-linked. | small | **Fixed (`0fe0142`)** |
| 168 | Crates: New/Edit container | L7957-7959, 10352-10356 | Large guarded modal "New Crate" / "Edit Crate". | Inline card "📦 Crate template", no discard guard (views/crates.rs:92-119). | small | **Fixed (`0fe0142`)** |
| 169 | Crate: blank name on a real server | L10316 | Blank saves as "Crate". | App sends the blank (crates.rs:103). Simulation defaults "Crate", but SQL refuses (20261124000000:988-991), shown as "Add at least one item to the crate". New Crate also starts blank, where HTML prefills "Mixed Crate" (10119). Not run. | small | **Fixed (`0fe0142`)** |
| 170 | Crate builder: price | L10180-10209, 10278-10283, 10312 | Price auto-follows the contents until typed; shows "Suggested price (sum of contents)" and "Pieces sell near MRP…"; blank or 0 saves the suggestion. | No suggestion or help; blank refused "Enter the crate price in rupees."; 0 saves as ₹0 (crates.rs:94-95; views/crates.rs:93). | large | **Fixed (`0fe0142`)** |
| 171 | Crate builder: new row defaults | L10107-10113, 10248-10251 | Piece, qty 6; options Piece, Case. | Case, qty 1; options Case, Piece (crates.rs:10-12; views/crates.rs:113). | small | **Fixed (`0fe0142`)** |
| 172 | Crate builder: rows | L10172-10179, 10265-10272, 10301 | "×" removes a row; blank or 0-qty rows are dropped; decimal qty allowed. | No "×" (clear the item box instead); 0 or blank qty on a chosen item refused; whole qty only (crates.rs:84-93; views/crates.rs:106). | small | **Fixed (`0fe0142`)** |
| 173 | Crate builder: typed item not picked | L10236-10239, 10306-10309 | Exact typed name is linked by name. | Refused "Unknown item." unless picked from the list (crates.rs:53-59). | small | **Fixed (`0fe0142`)** |
| 174 | Crate builder: Saved Templates dropdown | L10133-10158 | Load a saved crate into the form (template mode too). | None (views/crates.rs:70-120). | small | **Fixed (`0fe0142`)** |
| 175 | Crate builder: Enter key | L10159-10188 | Does nothing. | Adds a component row ("＋ Component" is the first submit) (views/crates.rs:119). Not run. | small | **Fixed (`0fe0142`)** |
| 176 | Crates list: Contents value with a piece item lacking MRP | L7969-7973 | Counts it as 0 and shows the sum. | Shows "—" for the whole crate (alm-core confirmation/crate_templates.rs:104-115; views/crates.rs:62). | small | **Fixed (`0fe0142`)** |
| 177 | Crates list: delete confirm and empty text | L8008-8016, 8035 | Modal "Delete crate 'X'?" + "Only removes the template — old bills that used it are not affected."; empty "No crates yet — press New Crate above…". | Disclosure "✕ → Delete template", no explanation; empty "No crate templates yet" (views/crates.rs:43, 50). | small | **Fixed (`0fe0142`)** |
| 178 | Stock and Reorder: "＋ New Purchase Order" | L8056-8059, 8323-8326 | Top button opens the PO form. | Missing on both (views/nav.rs:140-150). | small | **Fixed (`3a457b6`)** |
| 179 | Stock table: columns | L8125-8131, 8153-8175 | Purchased, Sold, Fridge, On Hand, Reorder, Status, Actions. | Purchased, Sold and Fridge missing (views/stock.rs:140, 222-228). | large | **Fixed (`2d98256`)** |
| 180 | Lots dialog | L1344-1395 | Large; columns Received, From, Bought, Left, Rate, Value; FIFO example text; footer "On hand N pkt · FIFO value ₹"; empty "No unsold lots". | Small; no From or Bought; shorter help; "Remaining value"; no empty row (views/stock.rs:167-201). | large (From/Bought need data) | **Fixed (`ecd53b3`)** |
| 181 | Adjust: In Fridge blank or non-whole | L8251 | Blank saves 0; any number accepted. | Blank keeps the old figure; non-whole or negative refused (stock.rs:99-106). | small | **Fixed (`0fe0142`)** |
| 182 | Adjust Log: order within a day | L8267 | Reverse save order, newest first. | Sorted by date, then each product's own count index, not save time (views/stock.rs:42-54). | small | **Fixed (`09dc2ef`)** |
| 183 | Adjust Log: renamed or deleted product | L8268, 8281 | Keeps the name at the time; entries are permanent, as the help text says. | Shows the current name (views/stock.rs:44-48). Deleting a product removes its entries (SQL 20261124000000:148 `on delete cascade`; catalog/product_delete.rs:47). | small (large to keep history) | Yes: history is described as permanent. |
| 184 | Reorder: supplier and buy rates | L8370-8372 | `fmtN`: "@ ₹480", "buy ₹38". | Always two decimals: "@ ₹480.00" (views/reorder.rs:52, 54). | small | **Fixed (`0fe0142`)** |
| 185 | Cash Book: note cell (known) | L8465-8470 | Amount with no note shows an empty cell but counts in month expenses. | Same as HTML (views/cashbook.rs:26-33). | small | Yes: keep or show the amount. |
| 186 | Cash Book: entry amounts | L8535-8572, 8690-8698 | Boxes show "0"; junk becomes 0; negatives accepted. | Boxes show "0.00"; junk and negatives refused (views/cashbook.rs:179-184; cashbook.rs:29-32). | small | Yes: are negative entries (corrections) needed? |
| 187 | Cash Book: delete confirm | L8666-8676 | Modal "Delete this entry?". | Disclosure "Delete → Delete this entry" (views/cashbook.rs:200). | small | **Fixed (`0fe0142`)** |
| 188 | Toast wording | L7824, 10326 | "Product saved ✓", "Crate saved ✓"; no toast on product delete. | "{item} saved ✓", "Crate template saved ✓", "{item} deleted ✓" (products.rs:164, 308; crates.rs:116). | small | **Fixed (`0fe0142`)** |

#### Reports, Settings, Suppliers, the crate builder, Order Planner, Godown and Rate List

| # | Screen or dialog | HTML | What the HTML does | What the app does | Size | Owner? |
| --- | --- | --- | --- | --- | --- | --- |
| 189 | Rate List header (print, PDF, copy, WhatsApp) | L11507-11508, 11556 | Uses saved business name, tagline, mobile | Hardcoded `SELLER`: "ALM Enterprises (synthetic)", the SELLER **address** in the tagline slot, mobile "". Ignores Settings > Business Profile (`alm-app/src/render.rs:253-260`, `render.rs:107`, `copy.rs:35`, `copy.rs:204`, `trial.rs:22-27`) | small | **Fixed (bebbd64)** |
| 190 | Rate List print page, "Share" button | L11524-11542 | No Share button | `gst_screen` adds Share with no `data-command`, so it calls `share_text`: shares a **GST invoice** summary (or "GST bill missing"; refused for Manager) (`views/gst.rs:4-11`, `ui/glue.js` action `share`, `commands.rs:202-219`) | small | **Fixed (bebbd64)** |
| 191 | Excel export, Products sheet "Stock" | L10090 | On-hand including fraction (4.33) | Whole packets rounded down, loose pieces lost (4; negative rounds further down) (`alm-core/src/confirmation/archive_records.rs:~90` `on_hand: row.on_hand`, `synthetic_read_model/export.rs:177`) | small | **Fixed (`ab5a896`)** |
| 192 | Sales vs Profit chart | L8730-8739, 8947-8958 | 6-month bar chart, Sales and Gross profit | Missing (`alm-app/src/views/reports.rs:29-78`) | large | yes: still wanted? |
| 193 | Top Customers (all time) | L8806-8824 | Top 8 by total | Missing; `customer_ranking` exists in core but no view calls it (`alm-core/.../reporting/monthly.rs:160`) | small | **Fixed (`ab5a896`)** |
| 194 | Top Products (all time) | L8825-8844 | Top 8 by packets with value | Missing (Dashboard has a different top 6 by period) | large | **Fixed (`ab5a896`)** |
| 195 | Outstanding Customers | L8853-8878 | Total receivable, count, top 12 dues; "All clear 🎉" | Missing from Reports | small | **Fixed (`ab5a896`)** |
| 196 | Supplier-wise Purchases | L8879-8903 | Every supplier's total bought, descending | Missing from Reports (the Suppliers screen has the totals, sorted by name) | small | **Fixed (`ab5a896`)** |
| 197 | P&L month order | L8756, 8961-8968 | Oldest month first | Newest first (`views/reports.rs:32` `.rev()`) | small | **Fixed (`ab5a896`)** |
| 198 | P&L / whole overview when a bill has no frozen cost | L8759, 3008-3027 | Falls back to current buy rate | `UnknownFrozenCost`: the whole overview, dead stock included, becomes "This bill can't be shown here." (`reporting/monthly.rs:128-132`, `views/report_movement.rs:40-49`). Not determined whether any real record can lack a cost | small | yes, if imported bills can lack cost |
| 199 | Dead stock "In Stock" | L8938 | "4" or "4 + 18pc" | Appends " pkt"; also adds "Last sold before <date>." (`views/reports.rs:56,65`) | small | **Fixed (`ab5a896`)** |
| 200 | Save Profile: Default Loading | L9091 | Non-number becomes 0; negative accepted | Refused: "Default Loading must be a non-negative amount." (`alm-app/src/settings.rs:72`) | small | no: stricter is reasonable |
| 201 | Save Profile: Default Reorder Level | L9092 | Non-number or negative becomes 0; decimal kept | Refused: "must be a whole number." (`settings.rs:54-55`) | small | no |
| 202 | Appearance help, "Match device" | L9010 | "Your device is currently set to dark/light." | "Following this device's light or dark setting." (`views/settings.rs:112-118`) | small | **Fixed (`ab5a896`)** |
| 203 | Sales CSV / Excel file names | L10070, 10100 | `ALM_sales_<date>.csv`, `ALM_export_<date>.xls`; toasts "Sales CSV downloaded ✓", "Excel exported ✓" | `ALM-sales-<date>.csv`, `ALM-<date>.xls`; note "Saved <path>" (`outputs/export.rs:30-38`) | small | **Fixed (`ab5a896`)** |
| 204 | Sales CSV, names starting `= + - @` | L10060-10063 | Written as is | Prefixed with `'` (formula guard) (`synthetic_read_model/export.rs:28-36`) | small | no: safety addition |
| 205 | Excel Customers "Balance" | L10091 | Rounded to whole rupee | Unrounded paise (`export.rs:196`) | small | **Fixed (`ab5a896`)** |
| 206 | Excel Stock sheet | L10095-10098 | Numbers; no movement = 0 | "4 + 2pc" text; products with no movement rows show "—" (`export.rs:241-257`) | small | **Fixed (`ab5a896`)** |
| 207 | Settings extras (app only) | n/a | n/a | "Estimate balance" and "Privacy" cards, profile version line (`views/settings.rs:129-151,70`) | small | no |
| 208 | Component quantity | L10255, 10301, 10310 | Decimal (and negative) quantities accepted | Whole numbers above zero only (`bill_entry/crate_builder.rs:293-305`, `views/crate_builder.rs:55`) | large | yes: are fractional components (e.g. 0.5 case) used? |
| 209 | Typed item that is not a product | L10236-10239, 10306-10308 | Kept by name (no id, no cost) | Refused "Unknown item: X" (`bill_entry/crate_builder.rs:297-301`) | small | no: stock needs a product |
| 210 | Crate price: bad text / negative | L10312 | Bad text falls back to suggestion; negative accepted | "Enter the crate price in rupees." (`bill_entry/crate_builder.rs:311-318`) | small | **Fixed (`ab5a896`)** |
| 211 | New template (Crates tab): defaults | L10117-10122, 10107-10113 | Name "Mixed Crate", Piece × 6 | Name blank, **Case × 1**; unit list Case first (`alm-app/src/crates.rs:9-11,190-195`, `views/crates.rs:145`) | small | **Fixed (`0fe0142`)** |
| 212 | New/Edit template: suggested price | L10193-10209, 10312 | Live "Suggested price: ₹X", fills price until typed; blank saves the suggestion | No suggestion, no help text; blank price refused (`views/crates.rs:123-152`, `crates.rs:~150`) | small | **Fixed (`0fe0142`)** |
| 213 | New/Edit template: remove a component | L10265-10271 | × on each row | No × (only by clearing the item box) (`views/crates.rs:124-150`) | small | **Fixed (`0fe0142`)** |
| 214 | New/Edit template: load a saved crate | L10133-10158 | "Saved Templates" dropdown here too | Absent (`views/crates.rs:123`) | small | **Fixed (`0fe0142`)** |
| 215 | New/Edit template: typed exact item name | L10308 | Resolved by name | "Unknown item." unless picked from the list (`crates.rs:76-83`); the bill builder does resolve it | small | **Fixed (`0fe0142`)** |
| 216 | New/Edit template: zero quantity row | L10301 | Dropped silently | Refused (`crates.rs:122-134`) | small | **Fixed (`0fe0142`)** |
| 217 | New/Edit template: dialog | L10351-10356, 10326 | Modal "New Crate"/"Edit Crate", asks before discarding; toast "Crate saved ✓" | Inline card "📦 Crate template", Cancel discards at once; "Crate template saved ✓" (`views/crates.rs:123-152`) | small | **Fixed (`0fe0142`)** |
| 218 | Compare Prices | L10364-10367, 7835-7929 | Header button opens a modal | No button; comparison is a card under the list (`views/nav.rs:122-124`, `views/suppliers.rs:83-130`) | small | **Fixed (`0fe0142`)** |
| 219 | Comparison: saving | L7904-7911 | Saves on each cell change | Per-row "Save" button (`views/suppliers.rs:123-128`) | small | yes: an unsaved edit is lost silently |
| 220 | Comparison: "Best" and "Our Buy" | L7884-7897 | Best "Name ₹68.5" (decimals); Our Buy "—" when 0 | `money_r` rounds (₹69); shows ₹0 (`views/suppliers.rs:97,115-121`) | small | **Fixed (`0fe0142`)** |
| 221 | Comparison: ＋ Supplier, empty text | L7845-7865, 7925 | "＋ Supplier" button; "No supplier price data — add prices via a product's edit screen" | Neither (use Add Supplier); empty table body (`views/suppliers.rs:86-130`) | small | **Fixed (`0fe0142`)** |
| 222 | Comparison: negative quote | L7905 | Stored (never cheapest) | Refused (`alm-app/src/suppliers.rs:150-155`) | small | no |
| 223 | Add/Edit: duplicate name | L10485-10500 | Allowed | Refused "Enter a new supplier name." (`suppliers.rs:27`) | small | no |
| 224 | Delete: Cancel | L10470 | Returns to Edit Supplier | Edit form already closed; Cancel returns to the list (`suppliers.rs:103-108`) | small | **Fixed (`ab5a896`)** |
| 225 | Purchases / Total Bought | L10375-10385 | Legacy `DB.purchases` plus POs | POs only (`alm-core/.../purchase_orders/supplier_book.rs:41-73`); matters only for imported old data | small | yes: should imported purchases count? |
| 226 | Name sort (known) | L10374 | `localeCompare` | Byte order (`supplier_book.rs:~83` `a.name.cmp`) | small | **Fixed (`a555484`)** |
| 227 | Copy Plan (known) | L10579-10582, 10821-10843 | Header button copies the plan | Missing; `copy_order_plan` exists in core, not wired (`alm-core/.../order_planner/copy.rs`) | small | **Fixed (`ab5a896`)** |
| 228 | 🗑 Clear cart | L10601-10607 | Empties the cart | Missing (`views/order.rs:138-143`) | small | **Fixed (`ab5a896`)** |
| 229 | → Create Purchase | L10546-10576 | Opens the full PO form on Purchases: PO number, edit item/rate/qty, add/remove lines, paste | Inline "New Purchase Order" card on the planner; lines read-only, no PO number; only supplier/date/note/paste (`views/order.rs:179-206`) | large | **Fixed (`3a457b6`)** |
| 230 | In-cart row | L10740-10771 | Qty box stays and updates the cart live; ✓ button toggles the item out | "in cart" tag only; edit/remove in an extra "Cart" table with Set and × (`views/order.rs:147-164,250-263`) | large | yes: keep the separate cart table? |
| 231 | Order Qty values | L10744, 10747, 10671 | Decimals allowed; box pre-filled with the suggestion | Whole numbers only ("Quantity must be a whole number."); box blank with suggestion as placeholder (`alm-app/src/order.rs:30-38`, `views/order.rs:254`) | small | yes: are part-packet orders needed? |
| 232 | "best: X @ ₹" rate | L10776 | Decimals (₹68.5) | Rounded (₹69) (`views/order.rs:246`) | small | **Fixed (`ab5a896`)** |
| 233 | Typed quantities kept (known) | L10735, 10747 | Kept while the list redraws | Fixed this round: same (`order.rs:73-83,239-246`) | none | **Fixed (6b41505)** |
| 234 | Name sort (known) | L10707 | `localeCompare` | Groups use an approximation, not bytes (`views/order.rs:48-64`) | small | **Fixed (`a555484`)** |
| 235 | Remove a row (✕) | L11080-11087 | Confirm "Remove X from the godown list?" then delete | **No way to delete a row**; no intent exists (`views/godown.rs:27-44`, `alm-app/src/godown.rs`) | large (core, sync, SQL) | **Fixed (`ab5a896`)** |
| 236 | Edit a row (✎) | L11071-11079 | Fills the form with item, qty, note | Missing; retype the name (`views/godown.rs:35-43`) | small | **Fixed (`ab5a896`)** |
| 237 | "Updated" column | L11062-11067 | Date of last change | Missing; not stored (`manual_godown.rs:~22`) | large (stored field) | yes: needed? |
| 238 | Qty (cases) | L10975, 10985-10993 | Decimals ≥ 0 | Digits only (`manual_godown.rs:~165`, `views/godown.rs:22`) | large | yes: are half cases recorded? |
| 239 | Save toast | L11000, 11009 | "X updated → N cases" / "X added ✓" | "X saved ✓" (`godown.rs:25`) | small | **Fixed (`ab5a896`)** |
| 240 | Search | L11036-11041 | Filters on each keystroke | Needs the Search button or Enter (`views/godown.rs:27`) | small | **Fixed (`a555484`)** |
| 241 | Item suggestions | L10965 | Matches item name only | Matches item or brand (`copy.rs:~55-85`) | small | **Fixed (`ab5a896`)** |
| 242 | Empty list text | L11113 | "Nothing recorded yet — add items above" | "Nothing in the godown list yet" (`views/godown.rs:33`) | small | **Fixed (`ab5a896`)** |
| 243 | Copy List, empty | L11122-11124 | "Godown list is empty" | "Copy failed: Godown list is empty" (`ui/glue.js:137-139`) | small | **Fixed (`ab5a896`)** |
| 244 | Name sort, list and copy (known) | L11050, 11121 | `localeCompare` | Byte order (`manual_godown.rs` `a.item.cmp`) | small | **Fixed (`a555484`)** |
| 245 | 📅 Movement Register button | L10933-10939, 11134-11143 | On Godown, with "📦 Storage List" back | No button; register is under Reports, so Owner only (`views/nav.rs:134-136`, `views/report_movement.rs:20-37`) | small | yes: should a Manager see the register? |
| 246 | Register date change | L11158-11167 | Changes on picking a date | Needs "Show" (`views/report_movement.rs:74`) | small | **Fixed (`ab5a896`)** |
| 247 | Live preview | L11475-11493 | Printable list shown under the picker, updates on each tick; "Nothing selected — tick some items above…" | No preview; only "Tick at least one item first." (`views/ratelist.rs:61-69`) | small | **Fixed (`ab5a896`)** |
| 248 | No products | L11312-11321 | "No products yet — add some in Products first." | No such message; empty picker (`views/ratelist.rs:25-62`) | small | **Fixed (`ab5a896`)** |
| 249 | Print / Save PDF | L11524-11542 | Opens print dialog at once; PDF shows "choose 'Save as PDF'" | Both open an in-app page needing a second button; no PDF hint (`views/nav.rs:138`, `render.rs:250-266`) | small | **Fixed (`ab5a896`)** |
| 250 | Pack column, unset pieces | L11516 | "×" with nothing | "×1" (`rate_list.rs:194`) | small | **Fixed (`ab5a896`)** |
| 251 | Item order in picker (known) | L11288 | `localeCompare` within brand | Byte order (`rate_list.rs:116`) | small | **Fixed (`a555484`)** |
| 252 | Copy button (app only) | n/a | None | "📋 Copy" (`views/nav.rs:138`) | none | no |
| 253 | New and Edit Bill: two customers of one name, typed | L1032, L3499-3503 | `custByName` binds the first of them. | Binds no one, and Save refuses (New Bill "Select a connected customer.", Edit Bill "Select a listed customer."); a pick, or the id's own name, still binds (`alm-app/src/bill_entry/search.rs` `box_customer`). | small | no: refusing is safer (fifth review) |
| 254 | GST invoice: the shop's state | L4999-5001 | CGST/SGST or IGST is decided against the state in the shop's GSTIN, or "09" without one. | Decided against a fixed "09" (`alm-core/src/confirmation/gst_standalone/record.rs:18`), though the invoice prints the Business Profile's GSTIN. A shop GSTIN starting with 09 gives the same result. | small | **Fixed (`6805793`)** |

### Refusals the HTML does not have

143 refusals the core, the app or SQL can return have no counterpart in the HTML; 33 others use the HTML's words and 19 differ or match only in part. They are listed by area. `sql MMDDhh:L` is `supabase/migrations/2026MMDDhh0000_*.sql` line L (the first sites; some are superseded by later migrations); `app/` is `phase2-local/crates/alm-app/src/`, `core/` is `phase2-local/crates/alm-core/src/confirmation/`.

Problems this pass found in how refusals reach the screen: (1) bare codes "ALM05 invalid_terms" and "ALM08 invalid_state" were shown, (2) "Pick the order date" showed as "Pick the bill date", (4) many SQL sentences fell back to "That didn't work — check the entries and try again.": these three are fixed (`bebbd64` and the commit after it), and the SQL's "Invalid receipt" reads as the core's `InvalidReceipt` (`757798b`). Fixed in [round 1](#html-comparison-round-1): (3) on the SQL path a duplicate customer name showed "Pick a customer" (`f6ff97b`), and (5) the HTML's paste warning "⚠ Rate × Packet ≠ Total" (L6614) was worked out but not shown (`3a457b6`). The tables below are as this pass read them; since round 1 a GST total with paise is no longer refused (`6805793`).

#### Bill posting

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "A Local - Neighbor bill is paid in cash or online: choose Cash or Online." | core payment.rs:109; app billing.rs:38; sql 122500:45 ALM05 | Walk-in on Credit | DEC-040 |
| "Local - Neighbor is a walk-in bill: enter the full bill amount as paid." (older SQL: "walk-in cash bill") | core payment.rs:106; app billing.rs:35; sql 122500:48, 122300:30 ALM05 | Walk-in part-paid |  |
| "A Local - Neighbor bill holds items only: bill crates to a listed customer." | core payment.rs:112; app billing.rs:37; crate_row.rs:126; sql 122300:24 ALM05 | Crate on a walk-in bill |  |
| "Choose the Payment Mode: Cash, Online or Credit." | app refusals.rs:9; billing.rs:22; sql 122500:41, 122600:255 ALM05 `payment mode` | Unknown mode |  |
| "Enter a rate for the Piece line: this item has no MRP to sell a piece at." (`PieceRateRequired`) | core confirmation.rs:179; new_bill.rs:70; sync local/apply.rs:45,136; sql 122400:101, 122600:297 ALM05 | Piece line, no MRP, no rate |  |
| "Set the item's MRP to price it by the piece." (`MissingPieceMrp`) | app refusals.rs:59; core crate_templates.rs:26 | Piece crate component without MRP |  |
| "Choose Packet or Piece." | app bill_entry.rs:140 | Bad unit value | UI guard |
| "Quantity must be a positive whole number." | app bill_entry.rs:380 | Zero/fraction/blank quantity | HTML drops blank/zero lines |
| "Enter the rate in rupees (0 or more)." | app bill_entry.rs:98 | Bad rate |  |
| "Enter the loading charge in rupees per packet." (`LoadingCharge`) | app refusals.rs:40; bill_entry.rs:308; sale_edit.rs:338; core ProfileError | Bad loading rate | HTML coerces to 0 |
| "Enter the amount paid in rupees." | app billing.rs:256; crate_row.rs:136 | Bad paid amount |  |
| "Select a connected product." (`UnknownProduct`) | app bill_entry.rs:358; refusals.rs:54; core provisional_preview.rs:39 | Item not in catalog |  |
| "This bill can't be priced as entered — check its items and crates." (`InvalidDraft`, `UnsupportedCrateRow`) | app refusals.rs:55; core confirmation.rs:164 | Unpriceable draft |  |
| "The crate's pieces don't make whole packets." | app refusals.rs:104,113,121,134; sql 112601:111 +5 ALM05 `whole packs` | Crate pieces not a pack multiple |  |
| "A bill with items or several crates is posted through Owner review." | app bill_entry/crate_row.rs:112 | Manager direct crate post of a mixed bill |  |
| "The crate changed since it was added to this bill: add it again." | app bill_entry/crate_row.rs:117 | Template edited after adding |  |
| "No such crate on this bill." / "Choose a saved crate." / "Choose a crate." | app bill_entry/crate_row.rs:57,62,79,177; crate_builder.rs:114,232; sale_edit.rs:389,418 | Stale or missing crate row | UI guards |
| "Save the bill as a draft first." (`NoSavedDraft`, `ActiveDraftMismatch`, `DurableStoreRequired`) | app refusals.rs:72; billing.rs:136,243; crate_row.rs:109; core pending.rs:14-15 | Post before save |  |
| "Save or reopen the Manager draft first." | app billing.rs:31 | Same, posting path |  |
| "Review the sale before confirming." (`NoReview`) | app refusals.rs:75; billing.rs:32,73,151; core owner_billing.rs:125 | Confirm without review |  |
| "Review limit reached." / "Too many reviews are open — confirm or clear one first." (`ReviewLimit`) | app billing.rs:33; refusals.rs:79 | Too many open reviews | Two wordings for one kind |
| "Draft limit reached." / "Draft not found." / "No draft is open." / "Invalid draft." / "Unknown line." | app bill_entry.rs:127,172,246,370; commands.rs:61; trial.rs:300 | Draft state guards |  |
| "This bill is already posted." (`AlreadyPosted`, ALM02) / "This draft is already posted." | app refusals.rs:48; device.rs:16; sql 112300:101 +8 ALM02 `draft_already_posted` | Draft posted by another request |  |
| "ALM05 invalid_terms" (raw) | sql 112300:88, 112400:366, 112804:78, 120702:194 +15 ALM05 | Malformed command terms (lines/type/draft) | Raw code shown |
| FB: `lines`, `line`, `crate row`, `component`, `component terms`, `crate bill`, `release`, `piece quantity`, `packet demand`, `loading`, `loading demand`, `loading charge`, `bill`, `draft id` | sql 112400:518,526; 112800:104; 112601:101,191; 112500:135; 120702:180,141,107,113; 120500:33; 112900:29 ALM05 | Server-side shape checks | Shows FB |
| FB: `amount paid` | sql 112500:231, 112800:175 +4 ALM05 | Server paid amount invalid |  |
| `insufficient_stock` ("ALM04 insufficient_stock") | sql 112300:118, 120702:28, 122600:30 +14 ALM04 | (Was) selling beyond stock | Removed by 122700 per its header (L15); HTML also lets stock go negative |

#### Edits / cancel / restore

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "A Local - Neighbor bill can't be edited: cancel it and bill again." | core payment.rs:115; app sale_edit.rs:98 | Edit a walk-in | DEC-038 |
| "This bill is cancelled." (`Cancelled`) | app sale_edit.rs:101,641; refusals.rs:60 | Edit/cancel a cancelled bill | HTML just hides the buttons |
| "This bill was deleted." (`Deleted`) | app refusals.rs:61; core gst_standalone.rs:229 | Act on a deleted GST bill |  |
| "This bill has no date." / "No bill is open for editing." / "Unknown bill." / "No bill selected." | app sale_edit.rs:106,167,173,334,660; render.rs:290 | Dialog state guards |  |
| "Each line needs a whole quantity above zero and a rate in rupees." | app sale_edit.rs:16-17,241 | Bad line on Save |  |
| "Enter the amount paid in rupees (0 or more)." | app sale_edit.rs:336 | Bad paid |  |
| "The bill or a price changed since this edit was opened — close it and edit the bill again." | app sale_edit.rs:21,460 | Stale edit (ALM03) |  |
| `below paid` (FB) | sql 112400:548, 112800:307, 122500:88 +4 ALM05 | Edit total below money already received | Shows FB |
| `only part-paid named bills` (FB) | sql 112500:302 ALM05 | Edit not allowed for this bill | Likely superseded by 122600 |
| "ALM08 invalid_state" (raw) | sql 112400:460,514; 112500:373; 112700:62; 112800:267; 120702:344; 122600:238 ALM08 | Bill state disallows edit/cancel/restore | Raw code shown |
| `stock moved since the bill changed` (FB) | sql 112500:309 ALM08 | Restore/edit after stock moved |  |
| `not_found: sale` (FB) | sql 112400:457, 122600:103 +5 ALM07 | Bill missing at authority |  |
| `revision`, `reason` (FB) | sql 122600:241,97; 122700:560 ALM05 | Bad edit revision / cancel reason |  |

#### Payments, opening balance

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Enter an amount with up to two decimal places (negative for an advance)." | app customers.rs:135 | Bad opening balance |  |

#### Customers, suppliers

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Enter a new supplier name." | app suppliers.rs:27; sync purchasing.rs:244; sql 112400:751, 122800:73 ALM05 | Name taken | SQL path shows FB |
| "Unknown supplier" | app suppliers.rs:28,36,43; sync commands.rs:38 | Stale supplier |  |
| "{supplier}: enter exact rupees, or leave blank to clear." | app suppliers.rs:152 | Bad quote |  |
| "Unknown customer." | app reminders.rs:30 | Reminder for missing customer | HTML L5851 "No valid mobile for {name}" is a different check |
| `not_found: customer` → "Pick a customer" | sql 112400:385 +4 ALM07; sync local.rs:372 | Customer gone | Misleading for a deleted customer |
| `not_found: supplier` (FB) | sql 112400:785, 122800:51 ALM07 | Supplier gone |  |
| `duplicate name`, `rate` (FB) | sql 112400:687 (product), 112400:793 ALM05 | Duplicate product name / bad supplier rate |  |

#### Products

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Pcs/Packet must be a whole number." | core product_entry.rs:12; sql 121000:28 ALM05 | Bad pack |  |
| "Pcs/Packet can only change when this product has no stock on hand (stock keeps the pack size it came in)." | core product_entry.rs:14; sql 121000:59 ALM05 | Pack change with stock |  |
| "MRP must be an amount in rupees (0 or more), or blank." | core product_entry.rs:15; sql 122400:49 ALM05 | Bad MRP |  |
| "GST % and Cess % must be percentages (0 or more), or blank." | app products.rs:49; sql 122900:108 ALM05 | Bad tax override | SQL path shows FB |
| "Costs must be amounts in rupees (0 or more), or blank." | app products.rs:50; sync purchasing.rs:49; sql 122900:120 ALM05 | Bad avg/opening cost | SQL path shows FB |
| "Enter prices in rupees (up to two decimals)." | app products.rs:210 | Bad price in live preview |  |
| "Default Reorder Level must be a whole number." | app settings.rs:55 | Bad setting |  |
| "Default Loading must be a non-negative amount." | app settings.rs:72 | Bad setting |  |
| "This product is on posted bills." (`ProductInUse`) | app refusals.rs:58; core product_delete.rs:39; sql 112400:722 ALM08 | Delete a used product | HTML only confirms "Delete X?" (L7773); SQL path shows FB |
| "Another change got there first — open it again and retry." (`ProductIdInUse`) | app refusals.rs:49; core product_entry.rs:253 | ID collision |  |
| `id in use`, `retained purchase product ID` (FB) | sql 112400:676; 120906:14, 121000:38 ALM08 | New product reuses an ID |  |
| `product`, `item name required`, `reorder level`, `HSN`, `id` (FB) | sql 112400:669,672; 112603:25; 122900:112; 112400:612 ALM05 | Server product checks |  |
| `not_found: product` (FB) | sql 112400:679 +10 ALM07 | Product gone |  |
| "This product is not saved yet." / "No product is open." / "Unknown product." | app products.rs:87,173,291,294; order.rs:27; suppliers.rs:139; stock.rs:51 | State guards |  |

#### Crates, order planner

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Each item needs a whole quantity above zero." | app crates.rs:91; crate_builder.rs:304 | Bad component quantity | HTML drops them |
| "Enter the crate price in rupees." | app crates.rs:95; crate_builder.rs:316 | Bad price |  |
| "Unknown item." / "Unknown item: {x}" / "No such row." / "No crate is open." | app crates.rs:46,70,89; crate_builder.rs:184,269,301 | Builder guards |  |
| `not_found: crate` (FB) | sql 112400:994 +4 ALM07 | Template gone |  |
| "Enter quantity (cases)" (`QuantityOutOfRange`) | app refusals.rs:37; core order_planner.rs:18 | Quantity too large | Wording borrowed from godown L10991 |
| "Quantity must be a whole number." | app order.rs:37 | Bad planner quantity |  |
| "Item is already in the cart." | app order.rs:68 | Re-add |  |
| "Planner unavailable." / "No order plan is open." | app order.rs:53,259,273 | Guards |  |

#### Stock counts, godown, movement

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Enter the actual count in whole packets." | app stock.rs:83 | Non-integer count | HTML accepts decimals |
| "Fridge count must be whole packets." | app stock.rs:104 | Bad fridge count |  |
| "Enter loose pieces (0 if none)." (`MissingLoosePieces`) | app refusals.rs:12; stock.rs:97; sync books.rs:162; sql 120910:59, 122700:435 ALM05 | Pack > 1, count changed, loose blank |  |
| "Loose pieces must be a whole number." | app refusals.rs:13; stock.rs:88,90; sql 120910:62, 122700:438 ALM05 | Bad loose |  |
| "Unknown stock." | app stock.rs:52-53 | Bad hidden on-hand | Guard |
| "Pick a valid date range." (`InvalidRange`) | app views/report_movement.rs:82 | Bad range |  |
| "Movement is unavailable because a sale has no date." | app views/report_movement.rs:84 | Undated sale |  |
| "Movement is unavailable because older records lack exact piece or pack history." | app views/report_movement.rs:90 | Missing snapshots |  |
| "Movement quantities are too large to display." | app views/report_movement.rs:92 | Overflow |  |
| "Pick a valid date." / "Date is out of range." / "Choose a movement report first." / "Unknown movement report." | app views/report_movement_state.rs:35-92; views/report_movement.rs:71 | Report controls |  |

#### Purchase orders, receipts

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "This purchase order is already closed." / "Only pending purchase orders can be edited" (`OrderNotPending`) | app refusals.rs:42; core purchase_orders.rs:171 | Edit/receive a closed PO | Two wordings |
| "This purchase order changed — open it again." / "Purchase order changed; reopen it to edit the note" (`StaleOrderNote`) | app refusals.rs:43; core purchase_orders.rs:172 | Stale note edit | Two wordings |
| "Invalid receipt" (`InvalidReceipt`) | core purchase_orders.rs:177; sql 112400:909, 112500:581 ALM05 | Line count/quantity mismatch | Both paths show "Enter at least one quantity to receive" (`757798b`; after `5fe6fd9` the SQL text showed as written) |
| "Receipt amount or quantity overflow" / "The amount is too large." (`ReceiptOverflow`) | core purchase_orders.rs:178; app refusals.rs:62 | Overflow |  |
| "Only Owner can access purchase orders" | core purchase_orders.rs:169 | Manager action |  |
| "Purchase order unavailable." / "No purchase order is open." / "No purchase order selected." | app outputs/purchase.rs:81; reminders.rs:130; order.rs:109; render.rs:325 | Guards |  |

#### Cash book

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "{label}: enter a non-negative amount with up to two decimals." | app cashbook.rs:31 | Bad amount | HTML coerces to 0 |
| "Unknown entry." / "Not found — it may have been deleted." (`RowNotFound`) | app cashbook.rs:54,92; refusals.rs:52 | Row gone |  |
| "Only the owner can do this." (Manager, past or closed day) | app cashbook.rs:109; sync local/authority.rs:88; sql ALM06 | Manager edits other than today's open day |  |
| `not_found: cash day` (FB) | sql 112400:608, 112500:456 ALM07 | Row gone |  |
| `notes` (FB) | sql 123000:31 ALM05 | Bad note counts |  |

#### GST invoices

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Totals unavailable: check the amounts" | app views/gst_sales/form.rs:189 | Form cannot total |  |
| "This amount can't be split into exact GST." (`UnsupportedRounding`, `InvalidMetadata`, `MissingTax`, `Calculation`) | app refusals.rs:65; core gst_invoice.rs:45-46; bill_math.rs:18 | GST split impossible |  |
| "Select a saved customer." | app gst_sales.rs:106 | Bad customer pick |  |
| "No GST invoice is open." / "Unknown action." / "GST bill missing" | app gst_sales.rs:44,100,145,223; commands.rs:205; outputs.rs:204; render.rs:270; regen.rs:30 | Guards |  |
| `bill line`, `bill line amount`, `GST amount must total whole rupees`, `bill` (FB) | sql 120903:29,37,41,21 ALM05 | Server GST save checks |  |
| `deleted`, `cancelled` (FB) | sql 112400:1183,1222; 120903:44,51 ALM08 | Save over deleted/cancelled GST bill |  |
| `conflict` (FB) | sql 112400:1293,1303 ALM08 | GST import clashes on ID/number |  |
| `not_found: gst bill` (FB) | sql 112400:1249 ALM07 | GST bill gone |  |
| "{n} GST record(s) on this device were not moved to the authority and stay in the device table." | app gst_migration.rs:59 | Migration rejected |  |

#### Sessions, sync, authority, permissions

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Only the owner can do this." (`AccessDenied`, `Denied`, ALM06, 42501) | core permissions.rs:7; app refusals.rs:44; device.rs:20; session_policy.rs:201; trial.rs:356; suppliers.rs:29; views/widgets.rs:137; views/drafts.rs:59; sql 112400:215, 120400:73 +9 ALM06 | Role not allowed | No roles in HTML |
| "Only Owner can open Reports." | app views/report_movement.rs:81 | Manager opens reports |  |
| "The role comes from your account." / "The role comes from your account: sign in as another account to change it." | app session_policy.rs:171; commands.rs:177 | Role toggle when signed in |  |
| "Sign out to switch accounts." / "Use the rehearsal role controls." / "Unknown simulation account." | app session_policy.rs:169; device/account.rs:150-156 | Account switch |  |
| "Sign in first." | app session_policy.rs:185; dev_authority.rs:288,292; trial.rs:352 | Signed out |  |
| "Signed out — sign in again." / "Signed out. Sign in to continue." (`SignedOut`) | app refusals.rs:81; dev_authority.rs:544 | Session ended |  |
| "Your session ended: sign in again." | app dev_authority.rs:241 | Refresh refused |  |
| "Sign-in refused — check the email and password." / "Sign-in refused: {reason}." | app refusals.rs:82; dev_authority.rs:393 | Bad login |  |
| "No answer from the sign-in service." (+ "Try again when it answers." / "sign in again when it answers.") / "The sign-in service sent no session." | app dev_authority.rs:315,394,395,478 | Auth unreachable |  |
| "This account has no role at the authority: ask the Owner." | app dev_authority.rs:409 | No role claim |  |
| "Access to this account was revoked by the authority." / "This account is no longer an Owner on the authority." | app trial.rs:151; device/revoke.rs:36,48 | Revocation |  |
| "This device could not store the sign-in securely, so this session will not be remembered: …" / "This device's credential store could not be read: sign in again." | app dev_authority.rs:246,458 | Keychain failure |  |
| "remove stored refresh token: {e}" / "remove sign-in marker: {e}" | app dev_authority.rs:527-532 | Sign-out cleanup failure | Technical wording |
| "Enter HTTPS authority and sign-in URLs (HTTP is allowed only on loopback)." / "Enter each value on one line." | app dev_authority.rs:31,344 | Bad REST settings |  |
| "This device uses the built-in simulation." | app dev_authority.rs:385,406,542 | Login/logout without REST |  |
| "Invalid hosted configuration" | app hosted_config.rs:10-33 | Bad env at startup |  |
| "This request was already used for a different action." (ALM01) / "Another change got there first — open it again and retry." (`Conflict`, `RequestConflict`) | app device.rs:15,338; refusals.rs:49; sql 112300:97 +19 ALM01 | Request ID reuse |  |
| "The terms changed since your review (prices, stock or the order): review again." (+ " The bill shows the current terms.") (ALM03) | app device.rs:18; billing.rs:279; sql 112300:115, 112400:398 +24 ALM03 | Stale review |  |
| "Prices, stock or the bill changed since this was reviewed — review it again." (`StaleReview`) | app refusals.rs:46; core confirmation.rs:170; physical_count.rs:70 | Stale review (core path) |  |
| "The request was not valid." (`Invalid`) | app device.rs:21 | Unparsable request/reply |  |
| "The authority connection was refused by the gateway. …" / "The authority could not accept this session token. Try again." | app device.rs:27,30 | Gateway/token |  |
| "Outcome unknown for request {id}: check status / retry with the same request." | app device.rs:228 | Same intent still unresolved |  |
| "Nothing to retry." / "The stored intent is unreadable." / "Unexpected outcome." | app device.rs:303-315; billing.rs:167,273; legacy_import.rs:114 | Outbox guards |  |
| "A command stopped unexpectedly. Sign in again to continue." / "The command stopped unexpectedly. Check its status before retrying." / "Unknown command policy." | app ipc.rs:13,28,44; lib.rs:142,159,379 | Panic / unknown command |  |
| `request`, `terms`, `checkpoint ahead` (FB) | sql 112400:240,1352; 112701:22 ALM05 | Protocol checks |  |
| "Posted data is not loaded yet." / "The device date has not been received." / "The device date is not a valid date." / "The device time zone is not valid." | app legacy_import.rs:71; trial.rs:317; commands.rs:155,158 | Startup state |  |
| "The shop-day rehearsal is offline only." / "Shop day requires a desktop build and no hosted authority override." / "Use an opt-in desktop dev-shop-day build with one rehearsal argument." / "Not a rehearsal directory" / "Not a rehearsal lock" / "Not this shop-day fixture" | app dev_authority.rs:335,357; shop_day.rs:25,70,77,91,137 | Dev rehearsal | Dev only |

#### Backup, legacy import, outputs, other

| Refusal | Where | When | Note |
| --- | --- | --- | --- |
| "Unknown backup." / "Saving a backup is unavailable on this device; use Share." / "Sharing backups is disabled during the offline shop day." / "Choose a local save location." / "Choose a location outside this app's data folder." / "The session changed while choosing a location; share the backup again." | app backup.rs:82,181; backup/share.rs:13-72 | Backup save/share |  |
| "Unknown file kind." / "Unknown file." / "The chosen file was not copied." / "Not a backup file name." / "Not a local file." / "Bad target." | app file_pick.rs:26-159 | File picker |  |
| "Unknown legacy backup." / "Run a dry run first." / "Import a legacy file first." / "This file was imported already; run a new dry run." / "The authority holds no such manifest." / "Import the file before deciding its quarantine." / "Not a quarantined entry." / "Choose a decision." / "Give a reason for the decision." / "Unknown entry." | app legacy_import.rs:79-212 | Legacy import |  |
| "This record was already handled." (`NotQuarantined`, `AlreadyResolved`, `AlreadyImported`) / "Enter a reason." (`NoReason`) / "Resolve the held records first." (`Unresolved`) / "The legacy file changed or is missing — choose it again." (`Missing`, `DigestMismatch`) | app refusals.rs:94-99; core legacy/resolve.rs:46-57, legacy/import.rs:419-424 | Legacy resolution/source | `ResolveError::Body` shows FB |
| `no source file`, `source digest`, `not quarantined`, `already resolved`, `reason`, `already imported as %`, `unresolved reference % %`, `decision and body`, `entry`, `plan` (FB) | sql 112801:50,54; 112802:115-158; 112702:65 ALM05 | Server legacy checks | Shows FB |
| `unsupported legacy …` (JSON / shape / numeric / text / boolean / quote map / schema / mapping version), `legacy mapping differs from source`, `ambiguous legacy numeric spelling`, `legacy backup has no products`; sim: `legacy mapping` (all FB) | sql 120907:9-266; 120908:15-75; 120909:107-219 ALM05; sync local/authority.rs:95 | Server import validation | Shows FB |
| "Not found — it may have been deleted." (`NotFound`, `DraftNotFound`, `SaleNotFound`, `ProductNotFound`, `SupplierNotFound`) | app refusals.rs:52-53 | Record gone (core path) |  |
| "The amount is too large." (`Overflow`, `AmountOverflow`, `VersionOverflow`) | app refusals.rs:62-63 | Arithmetic overflow |  |
| "This bill can't be shown here." (`UnsupportedSalesRecord`, `UnsupportedRecord`, `InvalidLineDisplay`, `UnknownFrozenCost`) | app refusals.rs:68-71; core confirmation.rs:165; reporting/monthly.rs:33 | Old record unrenderable |  |
| "Pick the date" (`MissingSaleDate`, `DateOutOfRange`) | app refusals.rs:25; core dashboard.rs:25 | Dashboard/report date |  |
| "Nothing to copy." | app copy.rs:20 | Empty copy |  |
| "External links are disabled during the offline shop day." / "Only WhatsApp links can be opened." | app outputs/platform.rs:83,86 | Link guard |  |
| "Printing on mobile goes through the platform print bridge." / "Image size out of range." / "Estimate unavailable." | app commands.rs:196; image.rs:148; outputs.rs:175 | Output |  |
| "Unknown screen." / "Unknown list." / "Unknown period." / "Unknown field." / "Unknown print view." / "Unknown balance." / "Unknown export." / "Sale not archived" / "No products to list" | app render.rs:333; commands.rs:20,43; copy.rs:114,228; outputs/export.rs:56-125; outputs/regen.rs:46,74 | UI guards |  |
| FB (any unmapped kind, e.g. `UnknownCustomer`, `NameTaken`, `Body`) | app refusals.rs:14,203 | Unmapped error |  |

## HTML comparison, round 1

Branch `verify/parity-1`, 33 commits from `6805793` to `fbbdaea` (2026-12-27). It builds the largest gaps of the [second pass](#html-comparison-second-pass), in five groups. Synthetic development data only.

**Rows:** 68 more rows of that table are fixed, and row 71 is now fixed whole. Of the 254, 86 are fixed (34 only in part), 74 is kept as it is on purpose, 97 and 252 need nothing, and 165 remain, 31 of which ask the owner.

**A. GST invoices** (L4932-5846; 68, 70 to 73, 77, 79 to 87, 254)
- The buyer's GSTIN sets and locks State, State Code and Place of Supply. Tax splits into CGST and SGST, or IGST, against the state in the shop's own GSTIN.
- A total with paise is accepted and rounded, with a Round Off row.
- Save opens the invoice. Cancel and Delete ask first.
- `6805793`, `aaa2867`

**B. Customers and payments** (L5858-5968, L7086-7437; 5, 6, 11, 34, 35, 38, 93, 99 to 104, 106, 131 to 138, 143 to 145)
- The Owner renames a customer, and sets their GSTIN and opening balance, in one form. Delete is refused while a balance remains.
- Receive Payment is a dialog over the screen it was opened from, with a Note.
- New Bill asks before an unsaved bill is thrown away. "Open #n" still does not ask (34).
- A day's bills and payments are in the order they were saved.
- `398b498`, `54f0889`, `28673ce`, `57cf353`, `67dc5a5`, `f6ff97b`, `d3b790a`, `6463f33`

**C. The bill's note and the full estimate** (L3834-3840, L4235-4320; 44, 61, 62, 65)
- The saved bill, Print, Save PDF and the shared picture are drawn from the same data. 600 generated bills drawn by the core and by the HTML's own `invoiceHTML` were the same tag by tag, apart from shop details that are not set (DEC-038).
- `64b8ae2`, `e1759b7`, `d57fe15`, `42d2bfe`, `f8b205d`, `09f6dc1`, `8ac55ff`

**D. Stock** (L1180-1395, L8056-8303; 147, 179, 180, 182)
- A lot names where it came from and what was first put in it. Stock found by a count has a cost (DEC-042), so Stock Value is always a figure.
- The Stock table has Purchased, Sold and Fridge. The Lots dialog and the Adjust Log's order are the HTML's.
- `c62f046`, `24db6e0`, `042aa61`, `2d98256`, `50e8bf3`, `ecd53b3`, `09dc2ef`

**E. Purchase orders** (L6244-7090, L10546-10576; 111, 113 to 129, 178, 229)
- One form makes an order or edits a Pending one. It opens from Purchases, Stock, Reorder and the Order Planner, and fills from a pasted sheet.
- View, Receive Goods with Close Remaining, and Delete with its goods taken back out of stock.
- WhatsApp sends the order as a picture.
- `f06df4d`, `ed7f481`, `484e659`, `9499a91`, `a828262`, `82ef3f5`, `3a457b6`, `fbbdaea`

**Faults found on `main` in this round, and fixed:**
1. Print and Save PDF stopped after one page. A 31-line bill lost its last lines and its balance, and the dark theme printed pale rows (`8ac55ff`).
2. A New Bill date typed slowly became the year 0006, since `b3eb3b9` (`28673ce`).
3. A word typed with an input method (Hindi, most Android keyboards) came out garbled in the product form (`42d2bfe`).
4. A cancel or a product delete could deadlock with a bill for the same product, and the app then said the outcome was unknown (`67dc5a5`).
5. "You saved ₹X on MRP!" left crates out (`8ac55ff`).
6. The activity log wrote PO-1000 as "PO-100", another order's number (`9499a91`).
7. After a supplier was renamed, the server and the device could name different cheapest suppliers when two had the same price (`a828262`).
8. One pull built the owner's book 36 times over; now it builds it once (`3e09ba9`).

**Found while walking the finished app, and not fixed in this round** (the first two were fixed [the next day](#typing-that-was-lost-or-saved-wrong)). All of these are on `main` too; see [OPEN-016](OPEN.md#open-016-typing-that-is-lost-or-saved-wrong) and [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills).
- On New Bill and Edit Bill, fast typing can lose a rate or change a quantity, and a refused quantity can be saved as the earlier one without a message.
- At tablet width the GST form's Item box lies under its Browse button.
- A pull takes longer the more bills there are.

**Data:** 11 migrations, `20270101000000` to `20270107000000`. No earlier migration changed. New stored fields go through the core, `LocalAuthority`, request text, wire, SQL, both roles' pulls, the device projection and backups. A blank new field is left out of the request text, so earlier queued requests replay byte for byte.

**Tests:** 74 Rust tests were added, 3 Chrome suites (`typing-parity`, `dialog-parity`, `print-parity`) and 8 pgTAP files. The `#[ignore]` marks added are on tests that need a server, which `server_checks.sh` runs. No test was dropped. Four more have new names because what they check changed: a GST total with paise, a count's lot, the planner's order form, and the order on WhatsApp.

**Changed expectations, with reasons:**
1. A GST total with paise saves and rounds off, where it was refused (68): core `standalone_gst_edges`, pgTAP `boundary_integrity`.
2. The estimate is `invoiceHTML`'s layout, not a four-column table (61): the estimate tests in the core, `alm-store` and `alm-cli`, `total_invariant_tests`, `dec039_tests`.
3. The ledger's Opening Balance row comes first whatever its date (133): `l14_opening_balance_replay`. A customer on file without bills has an empty ledger, not an error: `milestone_c_replay`.
4. A known customer under another name is a stale review, not "Pick a customer" (135): `owner_billing_tests`.
5. A count's lot costs what a shortage would that day (DEC-042): `l11_02`, `milestone_b_replay`, `any_bill`, the randomized model, pgTAP `piece_billing` and `selling_more_than_stock`.
6. An order counts its changes, so a note save, a close and a supplier rename raise the count (113).
7. A Manager may view an order's quantities, without a cost (DEC-034): core `tests/output.rs`, `partial_po/plan.rs`, `l07_03/branches.rs`.
8. A blank Rate ₹ on Receive Goods is 0 (DEC-042): core `order_list`. Its Pack and MRP are in View, as in the HTML: `dec039_tests`.
9. Names and words: "Estimate-N.png", "Payment of ₹10 recorded ✓", the Lots dialog's text, the Stock table's new cells. Receive Payment is a dialog, not a screen.

**Looked at:** the app's own page in headless Chrome, driven with real clicks and keys and answered by the real Rust commands on a fresh trial. The purchase order screens were walked and viewed at 1280×744 and 800×1224 in both themes. Every fixed row was seen this way or is held by a test. Four orders, one of 30 lines, were drawn by the app and by the HTML's own `poOrderHTML` in the app's font: every line of text breaks at the same place, and the app's picture is 1 to 2% shorter. On 37 screens and dialogs at both sizes, the only control found covered by another is the GST Item box above.

**Gates (offline cargo, from `phase2-local`)** at `fbbdaea`: `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings` passed. `cargo test --workspace`: 1,236 passed, 0 failed, 198 ignored. Page tests 83 passed; Chrome tests 13 passed.

**CI** at `fbbdaea`: all three workflows passed: server checks (run 52117757461, its second attempt: the image registry answered "Data limit exceeded" on the first), app builds (52117756414) and Windows (52117753513). The server checks ran 65 migrations, pgTAP 1,108/1,108 in 38 files, conformance 63 and the differential 33. Earlier pushes failed on five real faults, each fixed in a later commit: the order of pulled GST rows (`aaa2867`), a bill's posting time (`28673ce`), a REST test still expecting the old payment message (`f6ff97b`), the Postgres seed's lot sizes (`042aa61`) and a renamed supplier's place (`9499a91`). Three macOS jobs got no runner (`6463f33`, `9499a91`, `3a457b6`).

**Hosted (2026-12-27):** the 11 migrations were applied in order to the test project, each in one transaction with its ledger row. `hosted_check.sh` matched 65/65. pgTAP passed 1,108/1,108 across 38 files, each rolled back. Row counts, `authority_state` and the invoice counter were the same as before the first migration, except for the two permission rows the migrations add (`delete_customer` and `delete_purchase_order`, both Owner only).

**Not run:** the app on a tablet (see [ANDROID_PENDING](ANDROID_PENDING.md#html-comparison-round-1)), the macOS app and a Windows PC; a real print; a real WhatsApp message.

## Typing that was lost or saved wrong

[OPEN-016](OPEN.md#open-016-typing-that-is-lost-or-saved-wrong), and rows 50, 51 and 56 of the [second pass](#html-comparison-second-pass). Branch `verify/parity-2`, commits `4fb6ac1` and `7d0bd41` (2026-12-28). Synthetic development data only.

**What changed**
- A live request names every box edited since Rust last took them, in the order they were edited. A rate and a quantity typed in one go both count on New Bill, Edit Bill, the crate builder and the product form. A box it does not name may show an old figure, so it is ignored.
- What changes Rust's state goes one request at a time. A form has at most one running and one waiting.
- What is typed while an answer is on its way stays in its box, also when the page is drawn again, but never goes into another row.
- A figure that cannot be read stays as typed, with a message. Nothing that would draw the bill again goes until it is put right, and the cursor goes to the wrong box. Clear, a dialog's own × and Cancel, × on that very line and the menu still work.
- New Bill's crate rows have a rate and a number of crates that update the totals as they are typed (56). A crate whose rate was changed goes through Owner review.
- After an item is picked, the cursor is in its quantity (50). Rate and quantity boxes select what they hold (51).
- Messages are the HTML's toasts (L1407), over the page and over a dialog, and not on paper.
- On a portrait tablet the GST form's Item box no longer lies under Browse.

**Also found on `main` and fixed here**
1. Save pressed straight after typing a margin in the product form saved the old sell rate.
2. A saved crate chosen in the crate builder and added at once was dropped, and an old price on the screen froze the suggested one.
3. Keep editing, after Esc on Edit Bill, brought back the old quantity instead of the one typed. Edit Bill and Cancel Bill now ask on the page, as the HTML does (L1573-1593).
4. Cancel in the crate builder, opened from Edit Bill, went to New Bill.
5. The tag beside "Draft #N" still said SAVED after a saved bill was changed.
6. The crate builder lost its contents when the chosen saved crate was gone.

**Tests:** 10 Rust tests, 10 page tests and 3 Chrome tests were added and none dropped; the page test for messages has a new name. Most page and Chrome tests were seen to fail on the code before the change; of the Rust tests, only the two for points 4 and 5 were.

**Changed expectations, with reasons:**
1. A message is a toast, not a line at the top of the page or dialog: `glue-behaviour`, `glue-share`, `glue-transport`.
2. The product form uses only the prices named as typed: core `preview_recalculates_like_the_price_listeners`, `products_margin_preview_comes_from_core`.
3. Edit Bill and Cancel Bill ask on the page, so `sale_edit_keep` and `sale_cancel_keep` are gone: `closing_a_changed_dialog_by_esc_or_the_backdrop_asks_first`, `the_htmls_guarded_forms_carry_the_discard_question`, and the unlisted customer test in `sale_edit_tests`.
4. A Cancel button carries `data-drop`: `suppliers_add_edit_rename_and_delete_as_the_html_and_survive_a_restart`.
5. `dialog-parity` waits up to 5 seconds for the balance line instead of a fixed 1.6 seconds. With slow replies it failed in 3 of 5 runs on a busy Mac.

**Looked at:** the running app in headless Chrome with real keys, answered by the real Rust commands on a fresh trial, with replies at once and slowed to 600 to 900 ms, as Owner and Manager. Eight keys typed at a person's pace with replies of 900 ms, then Save: saved with the last figure, 1.5 seconds after the press. On 37 screens and dialogs at 800×1224 and 1280×744, no control is covered by another.

**Gates (offline cargo, from `phase2-local`)** at `7d0bd41`: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,246 passed, 0 failed, 198 ignored. Page tests 93 passed; Chrome tests 16 passed. An earlier run, at a load average of 87, failed two speed limits of the scale tests; they passed at normal load.

**CI** at `7d0bd41`: all three workflows passed: server checks (run 52164314761), app builds (52164314647) and Windows (52164314618). The first two passed on their second attempt: the image registry answered "Data limit exceeded", and the macOS job got no runner. The server checks ran 65 migrations, pgTAP 1,108/1,108 in 38 files, conformance 63 and the differential 33.

**Not run:** a tablet ([checks 59 to 62](ANDROID_PENDING.md#typing-that-was-lost-or-saved-wrong)), the macOS app and a Windows PC. An input method on a real tablet keyboard.

## Screens draw from what the device holds

The first part of [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills). Branch `verify/parity-2`, commit `e3eb9f7` (2026-12-28). Synthetic development data only.

**What changed**
- A dialog, a filter, a search, a bill line or the order cart no longer asks the server before it draws. Before, each of them pulled once or twice.
- A saved action pulls once, after the server has confirmed it, and shows the new state (Save Profile sends up to two requests, with a pull each). When that pull gets no answer, the screen says that the bill or invoice appears once the connection is back.
- Still asking first: opening a screen, signing in, switching account or role, checking or retrying a request, a restore, an import, and a stock count, which compares with the stock as it is now.
- The stored book is read once per change and kept in memory. Signing out, losing access, or changing account, role or connection empties it (DEC-034, DEC-037).

**Also found on `main` and fixed here**
1. Every second change downloaded everything again: storing a change threw away the rows the next change is compared with.
2. When the device's copy no longer fitted the server's history, it was deleted before the new one had arrived. With the connection lost in between, the app was empty. The new copy now comes first.

**Times** with 20,000 synthetic bills on the development Mac, a debug build and the built-in simulation, before and after:

| Step | Before | After |
| --- | --- | --- |
| Customers drawn | 2,073 ms | 5 ms |
| Stock drawn | 2,237 ms | 34 ms |
| Sales drawn | 3,138 ms | 1,249 ms |
| A Manager types a quantity on a bill | 2,942 ms | 11 ms |
| A Manager searches a customer | 1,513 ms | 5 ms |
| Owner searches a customer | 101 ms | 3 ms |
| Dashboard drawn | 7,122 ms | 7,777 ms |

The second column was measured on a busier Mac. How long the server takes for a pull has not changed.

**Tests:** 9 Rust tests were added and none dropped. Seven were seen to fail on the old code. Two were not: `role_and_account_boundaries_clear_everything_kept_in_memory` and `rebuild_replaces_copy_and_logs_when_second_pull_answers`.

**Changed expectations, with reasons:**
1. A GST invoice saved with one lost pull shows the list and appears at the next pull, because saving now pulls once and not twice: `a_gst_invoice_saved_with_one_lost_pull_waits_for_the_next_screen_pull` (new name).
2. Seven tests put data straight into the store or the simulation, and now load it once before they look: three in `device_tests`, three in `report_movement_tests` and one in `whatsapp_tests`.
3. `every_registered_command_uses_the_guarded_state` knows the new helper that opens a screen.

**Gates (offline cargo, from `phase2-local`)** at `e3eb9f7`: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,255 passed, 0 failed, 198 ignored. Page tests 93 passed. Chrome tests 15 of 16: the tablet test found no visible focus on a menu button. Run alone it passed 10 times out of 10. It probably measures before the page has the focus.

**CI** at `e3eb9f7`: all three workflows passed: server checks (run 52173210559), app builds (52173210566) and Windows (52173210633).

**Not run:** a tablet, the macOS app and a Windows PC.

## Changes arrive in the background

The second part of [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills). Branch `verify/parity-2`, commit `79b6757` (2026-12-28). Synthetic development data only.

**What changed**
- Opening a screen draws at once from what the device holds and asks the server behind it. The page is drawn again only when something changed.
- The app also asks every 60 seconds while it is in front, 3 seconds after coming back to it, and at once when the connection returns (HTML L9806-9811). One pull runs at a time.
- Neither a background pull nor the renewal of the sign-in holds up a press. With a server that took 6 seconds to answer, screens opened in about 55 ms. A saved action still waits for its own answer.
- An arriving change is never drawn over work: a changed box, an open section, the print view, and the product, crate and GST forms. It shows at the next check once the work is done. Lists keep their scroll place.
- What a press saves is what the page showed. When a price or a bill changed on another device in the meantime, the save is refused with a message and nothing is overwritten.
- The footer says "Synced", "No connection since" or "Sync problem since", with the time.
- Android has the `ACCESS_NETWORK_STATE` permission. Without it the page never hears that the connection is back.

**Also found on `main` and fixed here**
1. After midnight the app went on dating bills, Cash Book days and payments with the day it was opened.
2. A payment could be recorded twice: when the pull after it got an answer the app could not use, the payment was shown as failed.
3. The new sign-in was stored only after the first pull. When that pull's answer could not be used, the stored sign-in was deleted, or the sign-in page stayed up.
4. Saving one supplier's quote put back the other suppliers' old quotes.
5. Changing only Opening Stock Cost put back an old average cost.
6. A default loading charge the server did not take was kept as saved and never sent again.
7. A new product could not be saved when another device had taken its ID.
8. A product form left open overwrote a rate changed on another device.
9. Pressing Save again after the sign-in had expired was refused with "Outcome unknown", although the first press had never run.

**One departure from the HTML:** an empty New Bill that still has the app's own date takes the new day after midnight. A date the user chose stays. The HTML keeps the old one until the bill is cleared.

**Tests:** 36 Rust tests, 4 page tests and 2 Chrome tests were added and none dropped. The page and Chrome tests and 27 of the Rust tests were seen to fail on the code before the change they hold. The other nine were not: the first eight of `sync_tests.rs` (background pull, renewal, footer) and the one for midnight.

**Changed expectations, with reasons:**
1. Opening a screen pulls 0 times and the background check once: `local_commands_do_not_pull_and_saved_actions_pull_once`, `second_device_change_shows_only_after_opening_a_screen`.
2. The footer has the time of the last answer: `the_header_shows_the_signed_in_account_role_and_authority`, and the header check in the REST tests.
3. `tablet-parity` waits until the page has the focus before it measures it.

**Looked at:** the running app in headless Chrome with real keys, answered by the real Rust commands, while a second device changed products, customers, bills and settings: 11 walks as Owner and Manager. All 20 pages of both roles are drawn again when something changed and left alone when nothing did. One walk crosses midnight. The first walk failed once, because the bridge was being built again at that moment; alone it passed.

**Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,291 passed, 0 failed, 198 ignored. Page tests 97 passed; Chrome tests 18 passed. The Android permission was added after that run; `android_policy.py --source` passed with it.

**CI** at `79b6757`: all three workflows passed: server checks (run 52214773155), app builds (52214773203, its second attempt: the macOS job had got no runner) and Windows (52214773159). The server checks ran pgTAP 1,108/1,108 in 38 files, conformance 63 and the differential 33.

**Still open:** the time a pull takes on the server, a Manager's full pull every minute, and opening the app without a connection, which shows only the sign-in page. All three are in [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills) and [OPEN-017](OPEN.md#open-017-opening-the-app-without-a-connection).

**Not run:** a tablet ([checks 63 to 67](ANDROID_PENDING.md#changes-from-other-devices)), the macOS app and a Windows PC.

## The server builds only the bills that changed

The third part of [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills). Branch `verify/parity-2`, commit `e4d96ee` (2026-12-28), migration `20270108000000`. Synthetic development data only.

**What changed**
- The server keeps each bill's finished rows. Changing a bill marks it, and a pull builds only the marked bills. `pull_projection` still builds everything; the tests compare every answer with it.
- A bill saved while a pull is running is in that pull or in the next one, and saving never waits for a pull.
- The answer is put together as text. As one `jsonb` value it took 34 s at 10,000 bills.
- When a later migration changes any private function, every bill is built again at the next pull, 500 at a time.
- A pull carries the last 200 entries of the activity log, not all of them. The app and the HTML (L9349) show 200. The server keeps every entry.
- A Manager's device whose rows are current and from today can get "nothing new", as the Owner's does. The app does not ask for it yet.
- `pull_changes` alone may take 120 seconds and wait 60 seconds for another pull. PostgREST on the test project applies such a setting: a function that sleeps 5 seconds was cancelled without it and answered with it.

**Times** on the hosted test project, everything rolled back. "Before" had one-line bills of one customer; "now" has 3-line bills of 201 customers, half as many payments as bills, and a log, which is more work.

| Pull | 3,000 bills, before | 3,000, now | 10,000 bills, before | 10,000, now |
| --- | --- | --- | --- | --- |
| Owner, after one more bill | 4.8 s | 0.5 to 0.6 s | 37 to 52 s | 1.2 to 2.1 s |
| Owner, after a payment | not measured | 0.5 s | not measured | 1.4 s |
| Owner, everything | 4.2 to 6.4 s | 0.7 s | 25 s at 8,000 | 8.3 s |
| Owner, the first pull, which builds every bill once | none | 7 s | none | 41 s |
| Manager, after one more bill | not measured | 0.2 s | not measured | 0.7 s |
| Manager, nothing changed | 4.4 s, 1.8 MB | 1 ms, 0.1 KB | not measured | 1 ms, 0.1 KB |

The last line counts only once the app sends the time of its last answer.

**Tests:** pgTAP `kept_sale_rows`, 77 checks: after each of 18 kinds of change, for both roles, the full answer and the applied changes equal `pull_projection`. One Rust test for the 200 entries, and one with two connections, a bill saved during an open pull, which runs in the server checks. None was dropped.

**Changed expectations, with reasons:** two checks in `boundary_integrity` cast the answer to `jsonb`, because the function returns `json` now. Nothing else.

**Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,292 passed, 0 failed, 199 ignored. Page tests 97 passed; Chrome tests 18 passed.

**CI** at `e4d96ee`: all three workflows passed: server checks (run 52245599712), app builds (52245599654) and Windows (52245599686). The server checks ran 66 migrations, pgTAP 1,185/1,185 in 39 files, conformance 63 and the differential 33.

**Hosted (2026-12-28):** the migration was applied to the test project in one transaction with its ledger row. `hosted_check.sh` matched 66/66. pgTAP passed 1,185/1,185 across 39 files, each rolled back. Row counts, `authority_state` and the invoice counter were the same before and after, except for the migration's own one-row table. Then two temporary accounts, an Owner and a Manager, signed in and pulled through PostgREST: 13 checks passed, among them that today's app gets the answers it got before, that both roles' rows equal `pull_projection`, and that a Manager's answer has no cost field. No shop command was sent. Both accounts were deleted.

**Seen once:** the test project's database restarted at 11:49 while a comparison built 10,000 bills with `pull_projection` as one value. The computer there is small (224 MB of shared memory), so it was probably short of memory; that was not looked into. The data was unchanged. The app never calls `pull_projection`.

**Not measured:** a paid project's computer, several devices pulling at the same moment, and more than 10,000 bills.

## The app opens without a connection

[OPEN-017](OPEN.md#open-017-opening-the-app-without-a-connection) and the third point of [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills). Branch `verify/parity-2`, commit `8fbc208` (2026-12-29). Synthetic data only. No migration.

**What changed**
- The app opens the last account from the device's own files. The first check in the background renews the sign-in, checks access and brings changes.
- After 72 hours without an answer the device shows only "Connection needed" ([DEC-043](DECISIONS.md#dec-043-how-long-a-device-shows-its-data-without-the-server)). The page names no customer and no figure.
- A save that never left the device says "nothing was saved". One whose answer was lost says that it may have been.
- **Pressing again after a lost answer is safe.** The app asks the server about the first request, then acts by its kind. What can exist only once, such as a bill, opens. A state, such as a cancel, is set anew. A payment, order, crate, Cash Book day, customer, supplier or product is not recorded a second time, and the message says so. It holds after the app was closed.
- "Check status" says what it found. A refused lookup no longer signs the account out.
- When an account's own files cannot be read, nobody is signed in. Before, the app could be signed in as one account over the files of another.
- A restore from a backup waits up to 180 seconds for the full copy, was 20, and changes nothing on the device before it has it.

**Faults found in review and fixed before the commit:** 16 in the first version and 5 in the second, each with a test that failed first. The worst: a payment could be recorded twice after a lost answer, and a bill cancelled again after Undo was reported as cancelled while it still counted as sold.

**In Chrome, on the real Rust commands:** with the server gone, the first screen after opening came in 0.07 to 0.3 s, as Owner and as Manager.

**Changed expectations, with reasons:** the words for a lost answer are new, and pressing again retries the stored request where it was refused before. The tests still check one request and one effect.

**Gates (offline cargo, from `phase2-local`):** `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,351 passed, 0 failed, 199 ignored. Page tests 100 passed; Chrome tests 18. In the reviewer's own run, on a Mac with a load above 60, one timing test and one Chrome test failed; both passed when run again on their own. All 14 browser walks passed.

**CI** at `8fbc208`: the server checks (run 52372856962, passed when run again after the image registry had refused a download) and the Windows build (52372857153) passed. The server checks ran 66 migrations, pgTAP 1,185/1,185 in 39 files, conformance 63 and the differential 33. In the app builds (52372856985) Android passed; the macOS job never got a machine from GitHub.

**macOS, checked on the development Mac instead**, from a clean copy of the commit: the tests above, sign-in without a keychain, the release app bundle, its signature before and after a start, and a start with an empty home folder, after which the app was still running at 10 seconds. The disk image was not built.

**Known limits**
- A GST invoice or a new product typed in again after the app was closed counts as a new one, even when the first was saved. The list shows it.
- Signing out forgets waiting answers that were already found.
- While the device is locked, saves are refused; what was typed stays.

**Not tested:** a tablet, the macOS app and a Windows PC. The hosted test project was used only to show that a request that never left the device is recognised over HTTPS.

## An answer carries only what changed

The last part of [OPEN-015](OPEN.md#open-015-pull-time-grows-with-the-number-of-bills). Branch `verify/parity-2`, commit `282600e` (2026-12-29), migration `20270109000000`. Synthetic data only.

**What changed**
- For each list an answer gives the number of its rows, a checksum, the rows that went and the rows that came. Before, it named every row. A device that cannot prove a list keeps what it has and asks for everything.
- Purchase orders, crate templates and legacy records are followed row by row; they were sent whole.
- The Sales list and the bills' costs are not sent any more. The device computes them from the book, so a payment no longer changes every bill of its customer.
- A device keeps each row once, was three times, and writes only the rows that changed.
- `pull_changes` has a fourth argument that names the format. An app that does not send it gets the same answer as before, and the new app still follows a server without it.
- An older device file is replaced by one full pull. Drafts, waiting requests and settings stay. Opened offline before that pull, the updated app has nothing to show.

**The answer**, hosted test project, 3-line bills of 201 customers, rolled back

| Pull | 3,000 bills, before | 3,000, now | 10,000 bills, before | 10,000, now |
| --- | --- | --- | --- | --- |
| Owner, after one more bill | 184 KB, 0.6 s | 4 KB, 0.3 s | 574 KB, 4.3 s | 4 KB, 1.1 to 1.7 s |
| Manager, after one more bill | 66 KB, 0.2 s | 2 KB, 0.2 s | 196 KB, 1.0 s | 2 KB, 1.1 s |
| Owner, after a payment | 132 KB, 0.5 s | 3 KB, 0.3 s | 405 KB, 1.4 s | 3 KB, 1.3 s |
| Owner, everything | 4.7 MB | 3.5 MB | 15.5 MB | 11.4 MB |

**The device's own work** after one more bill, during which presses wait: release build on the development Mac, measured by the builder

| | 3,000 bills, before | 3,000, now | 10,000 bills, before | 10,000, now |
| --- | --- | --- | --- | --- |
| Owner | 234 ms | 31 ms | 555 ms | 89 ms |
| Manager | 187 ms | 43 ms | 690 ms | 129 ms |

**Tests:** pgTAP `compact_changes`, 64 checks. In Rust, a device follows random commands of 35 kinds as Owner and as Manager and is compared with a full pull each time; a wrong checksum, a missing row, an unknown format, a damaged file and an interrupted write each end in the old state or a full pull. The upgrade is tested on files written by the earlier code.

**Changed expectations, with reasons:** tests of older device files expect one full pull where they expected an upgrade in place. The opt-in scale test wants changes under 16 KB, was a tenth of a full pull. Others only read the new tables.

**Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,369 passed, 0 failed, 201 ignored. Page tests 100 passed; Chrome tests 18. All 14 browser walks passed.

**Hosted, before the commit:** all 40 pgTAP files with the new migration, 1,249/1,249, each rolled back; the data was unchanged.

**CI:** at `282600e` the builds passed. The server checks first could not download the database image, then failed in one test: its search for the figures of a cost in a Manager's file found "3610". The file now holds more checksums, 16 hex digits each, and those can hold any figures by chance. `31c1687` leaves out such checksums and nothing shorter. With it the server checks passed (run 52401719358): 67 migrations, every pgTAP file, and the core compared with SQL in both formats. The builds for Android and macOS passed too (52401719362).

**Hosted (2026-12-29):** the migration is on the test project, 67 of 67 matched, data unchanged. Two temporary accounts, an Owner and a Manager, pulled over HTTPS in both formats and were deleted: everything, nothing new, and a Manager's next day came as expected, no cost was in a Manager's answer, and a call without signing in was refused.

**Not tested:** a tablet, the macOS app and a Windows PC; several devices pulling at the same moment.

## HTML comparison, round 2

The rows still open in the [second pass](#html-comparison-second-pass), built in groups. Each fixed row is marked there with its commit. Synthetic data only.

### Group 1: double taps, Counter and Dashboard

Commit `545ff24` (2026-12-29), 23 rows and [OPEN-018](OPEN.md#open-018-a-double-tap-can-save-twice).

- While a press that saves is on its way, the same press does nothing. Buttons meant for several presses keep every press. Cash Book and Receive Goods save only from their open form.
- The Counter has the greeting, Rate List, four tiles, flags that open their screens, and the time of today's bills. The Dashboard's Profit and Collected cards open the lists behind them; both lists add up to their card. A ledger opens over the Dashboard. With amounts hidden, a tap shows that one amount.
- Row 14 needs no change; its reason is in the table. Rows 13, 15, 18, 23, 24 and 25 wait for the owner.
- **Changed expectations, with reasons:** tests open the Cash Book form and Receive Goods before they save; the Collected card's line is the HTML's.
- **Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,391 passed, 0 failed, 201 ignored. Page tests 104 passed; Chrome tests 18. Browser walks: 15, among them a new one for these screens. Two failed while another project had the Mac at a load of 900 and passed when run again on the same build.

### Group 2: lists, search, New Bill, Sales and Customers

Commit `a555484` (2026-12-29), 21 rows.

- **Names** are in the browser's order in every list that the HTML sorts so: customers, suppliers, the Order Planner's groups, Godown and the Rate List. The order was written for this app, for English, digits, punctuation and Hindi, and is compared with Chrome's over 892 names.
- **Search** filters as it is typed on Sales, Customers, Products, Stock and Godown. The box keeps its focus and its text, and the list its place.
- **New Bill** has blank item rows. A row that is never filled is dropped at save.
- **Sales** has Export, icons and the lists behind Est. Profit and Collected.
- **Shop details:** nothing prints or sends the synthetic shop's name any more. They are saved per device, so on a new device they are blank until they are filled in under Settings. Before real use they must come from the server.
- Kept on purpose: rows 54, 55, 58, 66, 74 and 97. Rows 36, 37, 43, 49, 53, 57, 75, 76, 94, 105 and 112 wait for the owner.
- **Changed expectations, with reasons:** the words and order of Save's refusals, the row's buttons and the title on a balance are the HTML's; tests that print a shop's name save one first.
- **Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,420 passed, 0 failed, 201 ignored. Page tests 105 passed; Chrome tests 20. Browser walks: 16, among them a new one; older ones were pointed at the new item boxes.
- **Found while looking, not fixed yet:** names that open something are drawn as raw grey buttons on Sales, Customers and the Dashboard. Older builds have it.

### Group 3: Products, Crates, Stock, Reorder and the Cash Book

Commit `0fe0142` (2026-12-29), 28 rows; three more were done with group 2. Migration `20270110000000`.

- **Supplier prices:** one compare dialog, opened from Products and Suppliers. A cell is saved when it is left. A lost or refused one keeps its text and is marked, and another device's change beside it stays. A product without prices can get its first one.
- **Products and crates** are added and edited in dialogs that ask before typed text goes. Every delete asks first. New Bill and Crates share one crate builder with the suggested price.
- **Opening Stock Cost** blank or 0 is the average cost, else the buy price, worked out when the product is saved. In the HTML it follows later averages. Posted bills keep their cost.
- **A renamed product** takes its Godown row along. If the new name has a row already, the two become one: the cases are added and both notes kept.
- **The Collected list** behind the Sales card is the Owner's only, because DEC-034 keeps earlier cash totals with the Owner. Group 2 (`a555484`) had opened it to a Manager.
- Rows 164, 165, 183, 185 and 186 wait for the owner.
- **Changed expectations, with reasons:** a cleared opening cost is the average, was the old cost; a piece without an MRP counts as 0 in the suggestion, was a refusal; figures and toasts are written as in the HTML; tests go through the dialogs.
- **Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,447 passed, 0 failed, 204 ignored. Page tests 106 passed; Chrome tests 21. Browser walks: 17, among them a new one.
- **Hosted, before the commit:** the new pgTAP file 28/28 and five related files, rolled back; the data was unchanged.

### Group 4: Reports, Settings, Suppliers, Order Planner, Godown and Rate List

Commit `ab5a896` (2026-12-29), 27 rows; 15 more were done with groups 2 and 3. Migration `20270111000000`.

- **Reports** has Top Customers, Top Products, Outstanding Customers and Supplier-wise Purchases, for the Owner. Top Products counts loose pieces as parts of a packet (DEC-035); the HTML skips them.
- **Exports** hold stock as a number with its pieces, and use the HTML's file names.
- **Godown:** a row can be edited and taken off the list. **Order Planner:** Copy Plan and Clear. **Rate List:** the printable list follows each tick.
- **Print** opens the print dialog with one press. Not tried on a tablet or a Windows PC.
- **Messages** about an action are toasts. **Development words** ("authority", "checkpoint") show only with the built-in simulation. **Names that open something** are drawn as links; they were raw grey buttons.
- Row 209 stays refused, because stock needs a product. Rows 200, 201, 204, 207, 222, 223, 252 and 253 are kept on purpose. Rows 192, 198, 208, 219, 225, 230, 231, 237, 238 and 245 wait for the owner. Row 219's danger is gone: a price is saved when its cell is left.
- **Changed expectations, with reasons:** exported stock is a number, was text; words, toasts, file names and the order of months are the HTML's.
- **Gates (offline cargo, from `phase2-local`)** before the commit: `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,471 passed, 0 failed, 207 ignored. Page tests 112 passed; Chrome tests 26. Browser walks: 18, among them a new one.
- **Hosted, before the commit:** the new pgTAP file 26/26 and four related files, rolled back; the data was unchanged. One of the new checks looked for a Manager's list in the Owner's place and was corrected first.

### After the groups: unsaved bills, the footer

Commit `a4a1857` (2026-12-29).

- **An unsaved bill** goes only after a question: Open #n (row 34), Fresh Bill, Clear, Next Bill and signing out, also when only a blank row holds text. It still goes when the server ends the session (DEC-034) and when the app is closed.
- **The Rate List** keeps its place at a tick. **The footer** says "Synced", "No connection since" or "Sync problem since", without the server's name; the Owner sees that in Settings.
- **Left:** when a saved bill is posted while a blank row holds text without a picked item, the text goes, as in the HTML.
- `ab5a896` failed one server check: without a sign-in, a mix a real device never has, Owner review still offered the simulation's roles and accounts. They show only with the simulation now.
- **Gates (offline cargo, from `phase2-local`):** `cargo fmt` and `cargo clippy` passed. `cargo test --workspace`: 1,482 passed, 0 failed, 207 ignored. Page tests 112 passed; Chrome tests 26. Browser walks: 19.

### Checks of the round

- **CI** at `2fe60f0`: the server checks passed (69 migrations, every pgTAP file, the core compared with SQL). They also passed for groups 1, 2 and 3 on their own.
- **macOS**, on the development Mac, from a clean copy of `2fe60f0`: the release app was built, its signature was valid before and after a start, and it was still running after 10 seconds.
- **Hosted (2026-12-29):** `20270110000000` and `20270111000000` are on the test project, 69 of 69 matched, data unchanged.
- **Not tested:** a tablet, a Windows PC, real printing and a real WhatsApp send. Nothing of this round was tried on a device.

### What is left of the comparison

Every row is fixed, kept on purpose with its reason, or waits for the owner. These wait: 13, 15, 18, 23, 24, 25, 36, 37, 43, 49, 53, 57, 75, 76, 94, 105, 112, 164, 165, 183, 185, 186, 192, 198, 208, 219, 225, 230, 231, 237, 238 and 245.

## One press saves and posts a bill (DEC-044, 2026-12-31)

Rows 36, 37 and 43 of the comparison. New Bill has the HTML's payment form for the Owner and a Manager, and Save Bill keeps the bill, posts it with its payment and opens it. Without a server the bill stays a draft with its payment, and only a press posts it. A device shows its data for 7 days without the server. No SQL changed.

- **Gates** on the development Mac: format and clippy clean; 1,499 Rust tests passed, 0 failed, 207 ignored (they need a database); 112 page tests; 26 Chrome tests.
- **By hand in Chrome on the real commands,** Owner and Manager: unpaid, part paid, Paid Full, Full + Old and On Credit; a walk-in; a bad amount; Save Bill pressed twice at once made one bill. Nothing is cut off at 800 wide. At 390 wide, a phone, the item table runs over the side.
- **Against a test server that counts bills,** both roles: no server (nothing sent, also after the connection came back, until Save Bill was pressed), an answer lost and the app closed and opened, a request that never arrived, and a refusal for changed terms. Each ended with one bill.
- **Not tested:** the hosted project, a tablet, a Windows PC. The Postgres and REST suites run in the GitHub server checks.
- **Known limits:** a bill typed anew after Clear is a new bill, also when the first one was posted without an answer. "Full + Old" uses the balance this device holds; a payment taken on another device at that moment leaves the customer an advance.

## Half crates and part packets (DEC-044, 2026-12-31)

Rows 53, 76, 112, 208, 231 and 238. A quantity of packets, cases or crates takes up to three decimals when it comes to whole pieces for every product in it; anything else is refused with the product and its pack size. Quantities are exact thousandths, never floating point, and stock stays in whole pieces. GST cases and the Godown list keep decimals as typed: neither moves stock.

- **Gates:** format and clippy clean; 1,539 Rust tests passed, 0 failed, 220 ignored (they need a database); 112 page tests; 26 Chrome tests.
- **Database:** migration `20270112000000_part_quantities.sql`. All 43 pgTAP files, 1,374 checks, passed on the hosted test project with it, rolled back. Two older checks that expected 1.5 cases to be refused were changed.
- **Found in review and fixed:** an import without a version was no longer refused, and an imported GST invoice with a line without a quantity was.
- **By hand in Chrome,** a 24-piece packet at ₹120.50: 0.5 and 2.5 packets, 0.3 refused, the printed bill, an edit from 2.5 to 1.5, a crate of half a packet and half of that crate. Stock went 50, 47 + 12pc, 48 + 12pc, 48 + 6pc.
- **Not tried by hand:** part quantities on orders, receipts and GST invoices (covered by tests), and a tablet's keyboard.
- **Limit:** a device on an earlier version cannot read a part quantity until it is updated.

## Amounts below zero (DEC-044, 2026-12-31)

Rows 53, 76, 105 and 186: returns on bills and GST invoices, money given back, and Cash Book corrections, for whoever may make the entry. Purchase orders, receipts, crate templates, Godown cases, opening stock and prices stay above zero.

- **Gates:** format and clippy clean; 1,572 Rust tests passed, 0 failed, 233 ignored (they need a database); 112 page tests; 26 Chrome tests.
- **Database:** migration `20270113000000_below_zero.sql`. All 44 pgTAP files passed on the hosted test project with it, rolled back; two of them ran in a second pass, because the connection had dropped.
- **Found by the server checks at `a4fc7ca` and fixed here:** products with less than a packet on hand came in another order from SQL than from the core. Quantities and money were the same.
- **Found by the server checks at `82ada9f`:** that fix was wrong. Ordered by exact pieces, two stock rows could change places while neither changed, which the changes sent to a device cannot tell, so the device took everything again. Both sides now order the rows by the packets they show (migration `20270115000000_stock_row_order.sql`); the Stock screen still orders by the exact pieces. Two older steps that expected an amount paid below zero to be refused were changed.
- **By hand in Chrome,** Owner and Manager: a return of 2, paid out and on credit; 0 and a lone minus refused; the return edited to 1 and cancelled (stock 50, 52, 51, 50); ₹25.50 given back.
- **Not tried by hand:** a GST return and a Cash Book correction (covered by tests); whether a tablet's keyboard offers a minus.
- **Limit:** a device on an earlier version cannot read such a row until it is updated.

## The shop's details come from the server (2026-12-31)

Closes [OPEN-020](OPEN.md#open-020-the-shops-details-are-saved-on-each-device). The Owner's Business Profile, the default loading charge and the default reorder level are one save on the server, and every device gets them with its next pull. A Manager gets what is printed, not the proprietor's name, and no form. Theme, privacy, connection and the estimate's balance setting stay on the device.

- **Gates:** format and clippy clean; 1,583 Rust tests passed, 0 failed, 236 ignored (they need a database); 112 page tests; 26 Chrome tests.
- **Database:** migration `20270114000000_shop_details.sql`. All 45 pgTAP files on the hosted test project with it, rolled back: 1,513 checks passed and one failed, an older list of what a Manager's device receives, which now has the details too. It passed after the change.
- **By hand in Chrome:** saved, opened again, printed on an Owner's and a Manager's bill; a loading charge below zero and an outdated form refused; a backup made.
- **Until the first save on the server** a device prints the profile typed on it, and Settings says that it is not on the server yet.
- **Limit:** the import of an old backup does not bring the shop's details; the Owner types them once.

## An automatic full backup on the computer (2026-12-31)

[DEC-046](DECISIONS.md#dec-046-an-automatic-full-backup-on-the-computer). In Settings, Data Safety, the Owner chooses a folder on Windows or macOS. After changes the app writes `ALM_data.json` there again, at most every five minutes, and one dated file a day, of which the newest 30 stay. A tablet shows no button.

- **What the file holds:** archive version 2 also has every row as the server sent it, so with IDs, frozen costs and lot links. Older files are still read. A test posts every kind of command and names whatever the file drops or changes: nothing.
- **Gates:** format and clippy clean; 1,604 Rust tests passed, 0 failed, 237 ignored; 113 page tests; 26 Chrome tests.
- **By hand in Chrome on the real commands:** both files written; a folder that is gone, one without permission, and one with the old app's file each said what to do and nothing was written over; stopped; a Manager sees and can do nothing.
- **Time:** with 10,000 bills a backup takes about 3.5 s (debug build), and the page waits at most 6 ms for it.
- **Limits:** changes made just before the app is closed are written when it is next opened. The folder of the old app is refused: choose another.
- **Not tried:** Windows, and the native folder dialog.

## The app updates itself (2026-12-31)

[DEC-045](DECISIONS.md#dec-045-the-app-updates-itself). The app asks this repository's newest release when it opens and once a day, downloads a higher version in the background, and installs it when it is next opened or on "Update now" in Settings. Unsaved work, a request without its answer, a backup being written, and a print or share in the last two minutes hold it back.

- **Trust:** a file is taken only with the shop's signature over the whole file, its name and its version. The private keys are on the owner's Mac, not in the repository.
- **Releases:** `.github/workflows/release.yml`, started by hand on `main` with a version. It refuses a commit whose checks did not pass, builds and signs for Windows, macOS (Apple silicon) and Android, and makes a draft that a person publishes. It has never run: its secrets are not set.
- **Gates:** format and clippy clean; 1,640 Rust tests passed, 0 failed, 237 ignored; 118 page tests; 26 Chrome tests. A local server gave no update, an older and a newer one, a wrong signature, a cut download and no answer.
- **Not tried:** any real update, on any device.
- **Limits:** a computer needs a connection at the moment of the install; Android does not open the app again by itself; an older version refuses files that a newer one has opened.

## An empty server is filled from a backup (2027-01-01)

Closes [OPEN-019](OPEN.md#open-019-after-the-server-is-restored-from-an-older-backup) and the second half of [DEC-046](DECISIONS.md#dec-046-an-automatic-full-backup-on-the-computer). The steps are in [SERVER_RESTORE.md](SERVER_RESTORE.md).

- **How:** the Owner's app sends the rows of a version 2 backup to a server without shop data. The server writes them in one transaction, pulls them again and compares every row with the file; one difference undoes all of it. Numbers go on after the highest used, and every device takes a full copy.
- **Gates:** format and clippy clean; 1,744 Rust tests passed, 0 failed, 242 ignored (they need a database); 118 page tests; 26 Chrome tests.
- **Database:** migration `20270116000000_fill_from_backup.sql`. All 46 pgTAP files, 1,586 checks, passed on the hosted test project with it, rolled back.
- **A slip:** the new pgTAP file sets the tables' counters, which a rollback does not undo. On the test project one was left too low (`purchase_cost_seq`, 2 instead of 9). It was put right the same hour, before anything was saved there, and the scripts now check the counters after each run.
- **Not tried:** a fill over the internet with a large shop. The request may take up to 150 seconds.

## The screens under the app's own policy (2027-01-01)

**Every earlier look at the screens in Chrome missed a fault:** those pages were served without the app's content security policy. In the real app the two style elements of `index.html` got a nonce from Tauri, and a policy with a nonce ignores `'unsafe-inline'`, so each style attribute of the screens was dropped (1,288 on one walk through them). It was found on Windows in the running app and is fixed; the same walk now drops none. The walks send the app's policy from now on. Versions 0.1.1 and 0.1.2 have the fault.

- **The rest of the review:** [UI_REVIEW.md](UI_REVIEW.md), with what is still missing and is not a matter of looks.
- **Gates:** format and clippy clean; 1,745 Rust tests passed, 0 failed, 242 ignored; 118 page tests; 26 Chrome tests.
- **All screens and 13 dialogs,** at 1366, 800 and 390 wide: nothing is cut off out of reach.
- **The server check of the fill from a backup** failed at `8a5c764` because the test's own clock stood in 2023, before the bills of the real database. Only the test was changed.
