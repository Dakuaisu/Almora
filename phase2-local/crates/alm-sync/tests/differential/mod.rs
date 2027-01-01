//! The differential runner: drives the same scripted commands through `LocalAuthority` (the
//! core, the reference) and the dev Postgres authority, and after every step compares the
//! outcome and every effect: the Owner and Manager projection rows (invoice and GST numbers,
//! sales, receipts, Cash Book rows, balances, stock, PO outstanding, catalog), each product's
//! active FIFO lots with their costs, and its fridge count. Differences are collected and
//! reported together at the end of a scenario.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::fmt::Debug;

use alm_core::confirmation::demo_fixture::{directory, fixture, seed_purchasing};
use alm_core::projection::book::OwnerBook;
use alm_core::projection::stored::{LIST_EDITS, NAMED_LISTS};
use alm_core::projection::{ProjectionBatch, ProjectionSnapshot};
use alm_core::{ProductId, Role};
use alm_sync::{
    AuthorityError, Intent, LocalAuthority, Lookup, Outcome, PullSince, RequestId, SalesAuthority,
};

use crate::conformance;
use crate::pg_authority::{Lot, PgAuthority};

pub mod returns;
pub mod script;

/// What one step leaves behind, read the same way from both authorities.
#[derive(Debug, PartialEq)]
pub struct Effects {
    owner: ProjectionSnapshot,
    manager: ProjectionSnapshot,
    lots: BTreeMap<u64, Vec<Lot>>,
    fridge: BTreeMap<u64, Option<u32>>,
}

/// An outcome with rejections compared by kind (the core and SQL word reasons differently).
pub fn kind(result: &Result<Outcome, AuthorityError>) -> String {
    match result {
        Ok(outcome) => format!("{outcome:?}"),
        Err(AuthorityError::Rejected(_)) => "Rejected".into(),
        Err(error) => format!("{error:?}"),
    }
}

fn snapshot<A: SalesAuthority>(a: &A, role: Role) -> ProjectionSnapshot {
    a.pull(role, None)
        .expect("pull")
        .snapshot
        .expect("a full snapshot")
}

fn products(s: &ProjectionSnapshot) -> Vec<u64> {
    s.products.iter().map(|p| p.id).collect()
}

pub fn local_effects(a: &LocalAuthority) -> Effects {
    let owner = snapshot(a, Role::Owner);
    let ids = products(&owner);
    Effects {
        manager: snapshot(a, Role::Manager),
        lots: ids
            .iter()
            .map(|id| {
                let rows = a
                    .open_stock_lots(Role::Owner, ProductId::new(*id))
                    .map(|l| l.rows)
                    .unwrap_or_default();
                let lots = rows
                    .iter()
                    .map(|r| {
                        (
                            r.date.map(|d| d.to_string()),
                            r.remaining.get(),
                            r.unit_cost.map(alm_core::Money::minor_units),
                        )
                    })
                    .collect();
                (*id, lots)
            })
            .collect(),
        fridge: ids
            .iter()
            .map(|id| {
                let count = a
                    .open_physical_count(Role::Owner, ProductId::new(*id))
                    .ok()
                    .map(|c| c.fridge);
                (*id, count)
            })
            .collect(),
        owner,
    }
}

pub fn pg_effects(a: &PgAuthority) -> Effects {
    let owner = snapshot(a, Role::Owner);
    let ids = products(&owner);
    Effects {
        manager: snapshot(a, Role::Manager),
        lots: ids.iter().map(|id| (*id, a.lots(*id))).collect(),
        fridge: ids.iter().map(|id| (*id, a.fridge(*id))).collect(),
        owner,
    }
}

fn differ<T: PartialEq + Debug>(out: &mut Vec<String>, what: &str, core: &T, sql: &T) {
    if core != sql {
        out.push(format!("  {what}:\n    core {core:?}\n    sql  {sql:?}"));
    }
}

pub fn compare(core: &Effects, sql: &Effects) -> Vec<String> {
    let mut out = Vec::new();
    let (c, s) = (&core.owner, &sql.owner);
    differ(
        &mut out,
        "sales_unsupported",
        &c.sales_unsupported,
        &s.sales_unsupported,
    );
    differ(&mut out, "sales", &c.sales, &s.sales);
    differ(&mut out, "receipts", &c.receipts, &s.receipts);
    differ(&mut out, "customers", &c.customers, &s.customers);
    differ(&mut out, "stock", &c.stock, &s.stock);
    differ(&mut out, "catalog", &c.catalog, &s.catalog);
    differ(&mut out, "cash_days", &c.cash_days, &s.cash_days);
    differ(&mut out, "products", &c.products, &s.products);
    differ(&mut out, "suppliers", &c.suppliers, &s.suppliers);
    differ(&mut out, "crates", &c.crates, &s.crates);
    differ(&mut out, "godown", &c.godown, &s.godown);
    differ(&mut out, "gst_bills", &c.gst_bills, &s.gst_bills);
    differ(&mut out, "shop", &c.shop, &s.shop);
    let (co, so) = (
        c.owner.clone().unwrap_or_default(),
        s.owner.clone().unwrap_or_default(),
    );
    differ(&mut out, "owner.sale_costs", &co.sale_costs, &so.sale_costs);
    differ(
        &mut out,
        "owner.stock_value",
        &co.stock_value,
        &so.stock_value,
    );
    differ(&mut out, "owner.buy_rates", &co.buy_rates, &so.buy_rates);
    differ(
        &mut out,
        "owner.supplier_prices",
        &co.supplier_prices,
        &so.supplier_prices,
    );
    differ(
        &mut out,
        "owner.purchase_orders",
        &co.purchase_orders,
        &so.purchase_orders,
    );
    compare_book(&mut out, &co.book, &so.book);
    let unstamp = |s: &ProjectionSnapshot| {
        let mut s = s.clone();
        if let Some(manager) = s.manager.as_mut() {
            manager.book = unstamped(&manager.book);
        }
        s
    };
    differ(
        &mut out,
        "manager projection",
        &unstamp(&core.manager),
        &unstamp(&sql.manager),
    );
    differ(&mut out, "FIFO lots", &core.lots, &sql.lots);
    differ(&mut out, "fridge", &core.fridge, &sql.fridge);
    out
}

/// The authority's own clock stamps (bill and receipt creation keys) differ between the two;
/// their order is compared: each key becomes its place among the book's keys, a bill before a
/// payment of the same millisecond. So does a count's save number, an identity that can skip.
fn unstamped(book: &OwnerBook) -> OwnerBook {
    let mut b = book.clone();
    let mut seqs: Vec<(u64, usize, usize)> = b
        .products
        .iter()
        .enumerate()
        .flat_map(|(p, product)| {
            (product.counts.iter().enumerate())
                .filter_map(move |(c, count)| count.seq.map(|seq| (seq, p, c)))
        })
        .collect();
    seqs.sort_unstable();
    for (place, (_, p, c)) in (0_u64..).zip(seqs) {
        b.products[p].counts[c].seq = Some(place);
    }
    let mut keys: Vec<(u64, bool, usize)> = b
        .sales
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.creation_key.map(|key| (key, false, i)))
        .chain(
            b.receipts
                .iter()
                .enumerate()
                .filter_map(|(i, r)| r.selected.as_ref().map(|(_, key)| (*key, true, i))),
        )
        .collect();
    keys.sort_unstable();
    for (place, (_, receipt, i)) in (0_u64..).zip(keys) {
        if receipt {
            if let Some((_, key)) = b.receipts[i].selected.as_mut() {
                *key = place;
            }
        } else {
            b.sales[i].creation_key = Some(place);
        }
    }
    for a in &mut b.activity {
        a.at_ms = 0;
    }
    b
}

/// The core's command stamps rise at least a millisecond per call, as the authority's clock does
/// between commands, so the books' creation keys have an order to compare. They are not before
/// now: a shop filled from SQL rows holds stamps of the database's own clock.
pub fn rising_clock() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |past| u64::try_from(past.as_millis()).unwrap_or(0));
    let last = LAST
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |last| {
            Some(now.max(last + 1))
        })
        .unwrap_or_default();
    now.max(last + 1)
}

fn compare_book(out: &mut Vec<String>, core: &OwnerBook, sql: &OwnerBook) {
    let (c, s) = (unstamped(core), unstamped(sql));
    differ(out, "book.settings", &c.settings, &s.settings);
    differ(out, "book.products", &c.products, &s.products);
    differ(
        out,
        "book.checkout_terms",
        &c.checkout_terms,
        &s.checkout_terms,
    );
    differ(out, "book.sales", &c.sales, &s.sales);
    differ(out, "book.receipts", &c.receipts, &s.receipts);
    differ(out, "book.customers", &c.customers, &s.customers);
    differ(out, "book.purchasing", &c.purchasing, &s.purchasing);
    differ(out, "book.crates", &c.crates, &s.crates);
    differ(out, "book.godown", &c.godown, &s.godown);
    differ(out, "book.gst_bills", &c.gst_bills, &s.gst_bills);
    differ(out, "book.gst_deleted", &c.gst_deleted, &s.gst_deleted);
    differ(out, "book.cash_days", &c.cash_days, &s.cash_days);
    differ(out, "book.activity", &c.activity, &s.activity);
    differ(out, "book.legacy", &c.legacy, &s.legacy);
}

/// A device following one authority as one role by incremental pulls.
#[derive(Default)]
struct Device {
    since: Option<alm_sync::PullSince>,
    rows: Option<alm_core::projection::StoredRows>,
    snapshot: Option<ProjectionSnapshot>,
    changes: usize,
}

/// Applies what `device` pulled from its checkpoint to what it holds, and compares the result
/// with a full pull.
fn follow(
    batch: Result<ProjectionBatch, AuthorityError>,
    role: Role,
    device: &mut Device,
    full: &ProjectionSnapshot,
) -> Result<(), String> {
    use alm_core::projection::PulledRows;
    let batch = batch.map_err(|e| format!("{e:?}"))?;
    if let (Role::Manager, Some(PulledRows::Changes(delta))) = (role, &batch.rows) {
        let text = delta.to_string();
        for word in ["\"owner\"", "cost", "buy", "margin", "fifo", "lots"] {
            if text.contains(word) {
                return Err(format!("Manager changes carry {word}"));
            }
        }
    }
    let rows = alm_sync::delta::device_rows(device.rows.as_ref(), &batch)
        .map_err(|_| "changes do not fit what the device holds".to_owned())?;
    if let Some(rows) = rows {
        if matches!(batch.rows, Some(PulledRows::Changes(_))) {
            device.changes += 1;
        }
        let snapshot = rows.snapshot(role).map_err(|e| format!("{e:?}"))?;
        device.snapshot = Some(snapshot);
        device.rows = Some(rows);
    }
    device.since = Some(alm_sync::PullSince::new(batch.checkpoint, batch.as_of_ms));
    if device.snapshot.as_ref() != Some(full) {
        return Err("the incremental view differs from a full pull".into());
    }
    Ok(())
}

/// Both authorities, seeded with the same shop, and the differences seen so far.
pub struct Pair {
    pub local: LocalAuthority,
    pg: PgAuthority,
    scenario: &'static str,
    steps: usize,
    report: Vec<String>,
    /// For the core, then for SQL: the Owner's and the Manager's device, each as this app and
    /// as one from before formats.
    devices: [Device; 8],
}

impl Pair {
    /// None without `ALM_PG_URL`.
    pub fn new(scenario: &'static str) -> Option<Self> {
        Self::new_with(scenario, |_| {})
    }

    /// As [`Pair::new`], with extra seed terms applied to the shop first.
    pub fn new_with(
        scenario: &'static str,
        terms: impl FnOnce(&mut alm_core::confirmation::ConfirmationFixture),
    ) -> Option<Self> {
        let mut shop = fixture().unwrap();
        seed_purchasing(&mut shop).unwrap();
        terms(&mut shop);
        let local = LocalAuthority::new(shop, directory());
        let pg = PgAuthority::connect(&local)?;
        let mut pair = Self::of(scenario, local, pg);
        pair.check("seed", "ok", "ok");
        Some(pair)
    }

    /// Both authorities holding nothing, then filled with the same `rows` of a full backup.
    pub fn filled(scenario: &'static str, rows: &serde_json::Value) -> Option<Self> {
        let pg = PgAuthority::connect_empty()?;
        let mut pair = Self::of(scenario, conformance::filled::empty_shop(), pg);
        pair.owner("fill", &conformance::filled::fill_with(rows, 40));
        Some(pair)
    }

    /// The rows a device of the SQL authority holds, which a full backup keeps.
    pub fn sql_rows(&self) -> serde_json::Value {
        conformance::filled::owner_rows(&self.pg)
    }

    fn of(scenario: &'static str, local: LocalAuthority, pg: PgAuthority) -> Self {
        let mut local = local.with_clock(rising_clock);
        local.set_caller("diff-device", "diff-owner");
        local.set_role_caller(Role::Manager, "diff-device", "diff-manager");
        Self {
            local,
            pg,
            scenario,
            steps: 0,
            report: Vec::new(),
            devices: Default::default(),
        }
    }

    fn check(&mut self, step: &str, core: &str, sql: &str) {
        let mut out = Vec::new();
        if core != sql {
            out.push(format!("  outcome:\n    core {core}\n    sql  {sql}"));
        }
        out.extend(compare(&local_effects(&self.local), &pg_effects(&self.pg)));
        for (i, devices) in self.devices.chunks_mut(2).enumerate() {
            let role = [Role::Owner, Role::Manager][i % 2];
            let side = ["core", "sql"][i / 2];
            let mut pull = |format: u64, since: Option<PullSince>| {
                if side == "core" {
                    self.local.answer_in(format);
                    self.local.pull(role, since)
                } else {
                    self.pg.pull_in(format, role, since)
                }
            };
            // Asked for no format, the authority sends the Sales list itself, not only the
            // bills a device computes it from.
            let full = pull(NAMED_LISTS, None)
                .expect("pull")
                .snapshot
                .expect("a full snapshot");
            for (device, format) in devices.iter_mut().zip([LIST_EDITS, NAMED_LISTS]) {
                let batch = pull(format, device.since);
                if let Err(error) = follow(batch, role, device, &full) {
                    out.push(format!(
                        "  incremental pull ({side}, {role:?}, format {format}): {error}"
                    ));
                }
            }
        }
        self.local.answer_in(LIST_EDITS);
        if !out.is_empty() {
            self.report.push(format!(
                "[{}] step {} {step}\n{}",
                self.scenario,
                self.steps,
                out.join("\n")
            ));
        }
    }

    /// Submits `intent` as `role` under the same request to both and compares.
    pub fn run(&mut self, role: Role, step: &str, intent: &Intent) -> Option<Outcome> {
        let request = format!("diff-{}-{}", self.scenario, self.steps + 1);
        let request = RequestId::new(&request).unwrap();
        self.answer(role, &request, step, intent).ok()
    }

    fn answer(
        &mut self,
        role: Role,
        request: &RequestId,
        step: &str,
        intent: &Intent,
    ) -> Result<Outcome, AuthorityError> {
        self.steps += 1;
        let core = self.local.submit(role, request, intent);
        let sql = self.pg.submit(role, request, intent);
        let (ck, sk) = (kind(&core), kind(&sql));
        self.check(step, &ck, &sk);
        // An identical retry returns the original outcome on both.
        if core.is_ok() {
            let again = (
                kind(&self.local.submit(role, request, intent)),
                kind(&self.pg.submit(role, request, intent)),
            );
            if again != (ck.clone(), sk.clone()) {
                self.report.push(format!(
                    "[{}] step {} {step} retry: core {} sql {}",
                    self.scenario, self.steps, again.0, again.1
                ));
            }
            let status = (
                self.local.status(Role::Owner, request),
                self.pg.status(Role::Owner, request),
            );
            if status.0 != status.1 {
                self.report.push(format!(
                    "[{}] step {} {step} status: core {:?} sql {:?}",
                    self.scenario, self.steps, status.0, status.1
                ));
            }
        }
        core
    }

    pub fn owner(&mut self, step: &str, intent: &Intent) -> Option<Outcome> {
        self.run(Role::Owner, step, intent)
    }

    /// Allocates a GST number for `bill` on both.
    pub fn gst_number(&mut self, step: &str, bill: u64) -> Option<u64> {
        self.steps += 1;
        let key = alm_sync::gst_bill_key(bill);
        let core = self.local.allocate_gst_number(Role::Owner, &key);
        let sql = self.pg.allocate_gst_number(Role::Owner, &key);
        self.check(step, &format!("{core:?}"), &format!("{sql:?}"));
        core.ok()
    }

    /// The Owner projection as the core has it.
    pub fn core(&self) -> ProjectionSnapshot {
        snapshot(&self.local, Role::Owner)
    }

    /// The Owner book rows as SQL has them.
    pub fn sql_book(&self) -> OwnerBook {
        snapshot(&self.pg, Role::Owner).owner.unwrap().book
    }

    /// Fails with every difference seen.
    pub fn finish(self) {
        if self.steps > 1 {
            for (i, device) in self.devices.iter().enumerate().filter(|(i, _)| i % 4 < 2) {
                assert!(device.changes > 0, "device {i} never took changes only");
            }
        }
        assert!(
            self.report.is_empty(),
            "SQL differs from the core:\n{}",
            self.report.join("\n")
        );
    }
}

/// Runs a conformance case on both; the core's answers are the case's.
impl SalesAuthority for Pair {
    fn submit(
        &mut self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Outcome, AuthorityError> {
        self.answer(role, request, request.as_str(), intent)
    }

    fn status(&self, role: Role, request: &RequestId) -> Result<Option<Outcome>, AuthorityError> {
        self.local.status(role, request)
    }

    fn lookup(
        &self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Lookup, AuthorityError> {
        self.local.lookup(role, request, intent)
    }

    fn allocate_gst_number(&mut self, role: Role, bill_id: &str) -> Result<u64, AuthorityError> {
        self.steps += 1;
        let core = self.local.allocate_gst_number(role, bill_id);
        let sql = self.pg.allocate_gst_number(role, bill_id);
        self.check(bill_id, &format!("{core:?}"), &format!("{sql:?}"));
        core
    }

    fn pull(
        &self,
        role: Role,
        since: Option<PullSince>,
    ) -> Result<ProjectionBatch, AuthorityError> {
        self.local.pull(role, since)
    }
}
