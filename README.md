# Almora

Almora is a shop management app for macOS, Windows and Android. It brings counter billing,
stock, purchase orders, customer balances, the cash book and GST invoicing into one place.
This repository is for development and testing with synthetic data only.

## A day at the shop

1. **Receive stock.** Record the quantities received against a purchase order and check what's on hand.
2. **Draft and post a bill.** Add a customer's items and save an editable draft. Saving a draft doesn't reserve stock, record a payment or assign a final invoice number. Review the bill and choose **Post bill** to submit it to the authority. Only a successful post records the sale and updates stock and the books.
3. **Collect and reconcile.** Record a later payment against the customer's balance without editing the original bill. At closing, compare counted cash with the Cash Book. Owners can issue standalone GST invoices separately from ordinary sales.

Follow the [synthetic shop-day walkthrough](phase2-local/rehearsal/WALKTHROUGH.md) and see the
[rehearsal results](phase2-local/rehearsal/RESULTS.md) for what was run and what remains unverified.

## Run locally

Use Rust 1.98 with a populated Cargo cache. From the repository root:

```sh
cd phase2-local
cargo run --locked --offline -p alm-app
```

The app starts with a built-in simulation and stores a seeded synthetic shop in its app data folder.
To use a local server instead, follow [`scripts/server_checks.sh`](phase2-local/scripts/server_checks.sh):
start Postgres, PostgREST and GoTrue on `127.0.0.1`, bootstrap the database, apply every migration
in order, then create synthetic accounts with `app_metadata.role` set to `owner` or `manager`.
In **Settings → Development authority (REST)**, enter the REST URL, sign-in URL and local anon key.
Each person signs in with their own account; the authority supplies the role.

## Architecture

Almora rebuilds a single-file HTML shop manager as a Rust core and Tauri app. SQLite holds local
drafts and device state. Postgres is the posting authority, with PostgREST for API access and GoTrue
for sign-in. The original HTML is the reference for expected behaviour and isn't in this repository.

| Path | What it is |
|---|---|
| `phase2-local/crates/alm-core` | Business rules: drafts, pricing, posting, stock and FIFO, books, bill images as display lists. No I/O. The seeded synthetic shop is behind the `demo-fixture` feature. |
| `phase2-local/crates/alm-store` | Device storage in SQLite: drafts per account, the outbox of queued requests, the pulled projection, preferences and archives. |
| `phase2-local/crates/alm-sync` | The device's view of the authority: intents, outcomes, the REST/GoTrue client and the incremental pull. `LocalAuthority` (feature `local-authority`) is an in-process simulation for development. |
| `phase2-local/crates/alm-app` | The Tauri app. Rust renders every screen's HTML; `ui/glue.js` only routes clicks and form fields. |
| `phase2-local/crates/alm-cli` | Development checks over an authority's stores, and a terminal draft demo. |
| `supabase/migrations` | The authority schema and functions, applied in order. |
| `supabase/tests` | pgTAP suites and the plain-Postgres bootstrap used by the server checks. |
| `docs/` | Requirements, decisions, open questions and test results. |

## Build and test

From `phase2-local`:

```sh
cargo test --locked --offline --workspace
./scripts/local_ci.sh
```

On macOS, `local_ci.sh` runs the checks from the three GitHub workflows and stops at the first
failure. It covers formatting, Clippy, workspace tests, UI glue checks, disposable server checks,
the macOS app and disk image, the Android release APK, and a Windows cross-build (not an installer test).
It needs Docker, Node.js, Tauri CLI 2.12.6, JDK 17, the Android SDK and NDK, and cargo-xwin.
See the [local CI setup](phase2-local/README.md) for platform prerequisites.

- Server-dependent tests are skipped by default and enabled by `scripts/server_checks.sh`, which
  removes its disposable loopback containers afterward. Cargo's `--offline` flag doesn't make
  the full CI script offline.
- The `milestone_d_replay` tests compare against the original HTML and run only where it's present.

See the [test results register](docs/RESULTS.md) for recorded evidence and its limits.

## Data policy

Use synthetic data only: the seeded fixture, the test fixtures and accounts under `@alm.test`.
Do not commit real records, customer details, business identifiers, hosted project URLs, keys,
tokens or passwords. The server checks generate their secrets per run and never write them to
the repository.

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md). Do not open a public
issue for a security problem.
