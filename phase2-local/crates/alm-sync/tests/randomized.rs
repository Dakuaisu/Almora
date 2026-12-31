//! Randomized consistency check: seeded bills mixing item lines, crates (Case and Piece
//! components; several crate rows with no item line among them), goods that come back and money
//! given back (DEC-044), loading charges and payments, with line edits, whole-bill edits (lines,
//! crate rows, customer, date, mode, payment and loading; some from a stale copy), cancels with
//! and without a Reason, restores of any bill and receipts, each sent by the Owner or (DEC-034) a
//! Manager, run through the core's `LocalAuthority` always and through the dev Postgres authority
//! when `ALM_PG_URL` is set. Every step's outcome must match, the effects are compared every
//! `COMPARE_EVERY` steps and at the end, every posted or edited bill's total must be its rows
//! plus its loading charge (New Bill pricing, the receipt, the projection and the bill preview
//! alike), and every piece and its cost stays in a lot or with an active bill.
//!
//! Replay one case: `ALM_RANDOM_SEED=<seed> ALM_RANDOM_BILLS=<n> cargo test -p alm-sync --test
//! randomized`; a failure prints its seed and step.
#![forbid(unsafe_code)]

#[path = "randomized/beyond_stock.rs"]
mod beyond_stock;
mod conformance;
mod differential;
mod pg_authority;

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{fixture, seed_purchasing};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{
    BalanceMode, BillEdit, EditedCrate, EditedLine, PaymentMode, ProductTerms,
};
use alm_core::{DraftId, Money, ProductId, Quantity, Role};
use alm_sync::{AuthorityError, Intent, LocalAuthority, Outcome, RequestId, SalesAuthority};
use conformance::filled::{checked_fill, empty_shop, owner_rows};
use differential::script::{
    Bill, CUSTOMER, Component, For, LIME, MARKET, SODA, components_of, part_sale, purchase,
    receipt, receive,
};
use differential::{compare, kind, local_effects, pg_effects};
use pg_authority::PgAuthority;

const SEEDS: &[u64] = &[0x5EED_0001, 0x00C0_FFEE, 0x0BAD_CAFE];
const BILLS_PER_SEED: usize = 1_000;
const COMPARE_EVERY: usize = 40;
/// Soda's pieces come 2 to a packet (checkout terms); Lime has none, so a piece is a packet.
const SODA_PACK: u32 = 2;
const DATES: &[&str] = &["2025-03-01", "2025-03-02", "2025-03-03"];

/// xorshift64*: small, seeded and stable across platforms.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Uniform in `0..n`.
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[usize::try_from(self.below(items.len() as u64)).unwrap()]
    }
}

type Components = Vec<Component>;

/// `quantity × rate`, half up to the paisa.
fn amount(quantity: Quantity, rate: i64) -> i64 {
    (quantity.thousandths() * rate + 500).div_euclid(1_000)
}

/// `1..=most`; `halves` (DEC-044: one that comes to whole pieces) sometimes adds a half.
fn quantity(rng: &mut Rng, most: u64, halves: bool) -> Quantity {
    let whole = 1_000 * (1 + i64::try_from(rng.below(most)).unwrap());
    let half = if halves && rng.chance(25) { 500 } else { 0 };
    Quantity::from_thousandths(whole + half)
}

/// [`quantity`], one in six below zero: goods that come back (DEC-044).
fn either_way(rng: &mut Rng, most: u64, halves: bool) -> Quantity {
    let sold = quantity(rng, most, halves);
    if rng.chance(16) {
        Quantity::from_thousandths(-sold.thousandths())
    } else {
        sold
    }
}

/// An amount paid between nothing and `total`, or now and then money given back all the same.
fn some_of(rng: &mut Rng, total: i64) -> i64 {
    let part = i64::try_from(rng.below(total.unsigned_abs() + 1)).unwrap();
    if rng.chance(5) {
        -1 - part
    } else {
        part * total.signum()
    }
}

/// Whether half a crate of `components` splits no piece.
fn halved(components: &[Component]) -> bool {
    components.iter().all(|(product, quantity, piece)| {
        quantity.thousandths() * i64::from(size(*product, *piece)) % 2_000 == 0
    })
}

/// A saved crate template: its ID, name, price and components.
struct Template {
    id: u64,
    name: &'static str,
    price: i64,
    components: Components,
}

/// A posted bill as the generator knows it: its lines, crate rows and loading rate.
#[derive(Clone)]
struct Posted {
    lines: Vec<(u64, Quantity, i64)>,
    crates: Vec<(String, i64, Quantity, Components)>,
    loading: i64,
}

/// Pieces in one of a quantity: a packet's, or the piece itself.
fn size(product: u64, piece: bool) -> u32 {
    if !piece && product == SODA {
        SODA_PACK
    } else {
        1
    }
}

fn pack(product: u64, piece: bool) -> u32 {
    if piece && product == SODA {
        SODA_PACK
    } else {
        1
    }
}

impl Posted {
    /// Half-packets for loading, what came back below zero; this fixture has only pack sizes one
    /// and two.
    fn half_packets(&self) -> i64 {
        let mut packets: i64 = self.lines.iter().map(|l| l.1.thousandths() / 500).sum();
        for (_, _, crates, components) in &self.crates {
            for (product, qty, piece) in components {
                let demand = qty.thousandths() * crates.thousandths();
                packets += demand / 500_000 / i64::from(pack(*product, *piece));
            }
        }
        packets
    }

    /// The loading on them, half up to the paisa.
    fn loading_total(&self) -> i64 {
        (self.half_packets() * self.loading + 1).div_euclid(2)
    }

    /// Rows plus loading: `Σ qty × rate + Σ crates × rate + packets × loading`.
    fn total(&self) -> i64 {
        self.lines.iter().map(|l| amount(l.1, l.2)).sum::<i64>()
            + self.crates.iter().map(|c| amount(c.2, c.1)).sum::<i64>()
            + self.loading_total()
    }

    /// Whether anything on it came back.
    fn returned(&self) -> bool {
        let mut rows = (self.lines.iter().map(|l| l.1)).chain(self.crates.iter().map(|c| c.2));
        rows.any(|quantity| quantity < Quantity::ZERO)
    }
}

struct Run {
    seed: u64,
    step: usize,
    local: LocalAuthority,
    pg: Option<PgAuthority>,
    /// Every piece and its cost once the goods are received: no step changes them after.
    held: Option<BTreeMap<u64, (i64, i64)>>,
}

impl Run {
    fn fail(&self, what: &str) -> ! {
        panic!(
            "randomized check failed at seed {:#x} step {}: {what}\nreplay: ALM_RANDOM_SEED={} ALM_RANDOM_BILLS={}",
            self.seed,
            self.step,
            self.seed,
            bills()
        )
    }

    /// Submits `intent` to both as the Owner; the outcomes must match. Returns the core's.
    fn submit(&mut self, intent: &Intent) -> Result<Outcome, AuthorityError> {
        self.submit_as(Role::Owner, intent)
    }

    /// As [`Self::submit`], sent by `role`.
    fn submit_as(&mut self, role: Role, intent: &Intent) -> Result<Outcome, AuthorityError> {
        self.step += 1;
        let request =
            RequestId::new(&format!("rnd-{:x}-{}", self.seed, self.step)).expect("request id");
        let core = self.local.submit(role, &request, intent);
        if let Some(pg) = &mut self.pg {
            let sql = pg.submit(role, &request, intent);
            if kind(&core) != kind(&sql) {
                self.fail(&format!(
                    "outcome differs for {intent:?}\n  core {}\n  sql  {}",
                    kind(&core),
                    kind(&sql)
                ));
            }
        }
        if self.step.is_multiple_of(COMPARE_EVERY) {
            self.compare_effects();
        }
        core
    }

    /// The shop as it is now goes out as a file and into an authority that holds nothing. Two
    /// servers' transactions would wait for each other, so the first one ends before.
    fn fills_an_empty_shop(self) {
        checked_fill(&mut empty_shop(), "random", &owner_rows(&self.local));
        if let Some(pg) = self.pg {
            let rows = owner_rows(&pg);
            drop(pg);
            let mut pg = PgAuthority::connect_empty().expect("the disposable database");
            checked_fill(&mut pg, "random", &rows);
        }
    }

    /// Per product: every piece in a lot or held by an active bill, and the value of the pieces
    /// of known cost, each at its lot's cost (scaled by 12 so pieces of a pack of two are whole).
    fn holdings(&self) -> BTreeMap<u64, (i64, i64)> {
        let book = self
            .local
            .fixture()
            .owner_book(Role::Owner, &ManualCashBook::default())
            .expect("owner book");
        let mut out = BTreeMap::<u64, (i64, i64)>::new();
        let lots: BTreeMap<u64, _> = book.products.iter().map(|p| (p.id, &p.lots)).collect();
        let mut add = |product: u64, lot: &alm_core::projection::book::BookLot, pieces: i64| {
            let entry = out.entry(product).or_default();
            entry.0 += pieces;
            entry.1 += lot.unit_cost.map_or(0, Money::minor_units) * pieces * 12
                / i64::from(lot.pack_size);
        };
        for (product, lots) in &lots {
            for lot in lots.iter() {
                add(*product, lot, lot.piece_qty.into());
            }
        }
        for sale in book.sales.iter().filter(|s| !s.cancelled) {
            for a in &sale.allocations {
                add(
                    a.product,
                    &lots[&a.product][usize::try_from(a.lot).unwrap()],
                    a.piece_qty,
                );
            }
        }
        out
    }

    fn compare_effects(&mut self) {
        if let Some(held) = &self.held
            && &self.holdings() != held
        {
            self.fail(&format!(
                "pieces or their cost left the lots and the active bills: {held:?} → {:?}",
                self.holdings()
            ));
        }
        if let Some(pg) = &self.pg {
            let differences = compare(&local_effects(&self.local), &pg_effects(pg));
            if !differences.is_empty() {
                self.fail(&format!("effects differ:\n{}", differences.join("\n")));
            }
        }
    }

    /// The lots bill `draft` holds pieces from, with their pieces.
    fn lots_of(&self, draft: DraftId) -> Vec<(u64, u64, i64)> {
        self.local
            .fixture()
            .owner_book(Role::Owner, &ManualCashBook::default())
            .expect("owner book")
            .sales
            .into_iter()
            .find(|s| s.draft == draft)
            .map(|s| {
                s.allocations
                    .iter()
                    .map(|a| (a.line, a.lot, a.piece_qty))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn owner(&self) -> alm_core::projection::ProjectionSnapshot {
        self.local
            .pull(Role::Owner, None)
            .expect("pull")
            .snapshot
            .expect("snapshot")
    }

    /// The step 1 invariant for one bill: the receipt, the projection row and the bill
    /// preview all show its rows plus its loading charge.
    fn check_total(&self, draft: DraftId, bill: &Posted, receipt: Option<Money>) {
        let expected = bill.total();
        if let Some(total) = receipt
            && total.minor_units() != expected
        {
            self.fail(&format!(
                "receipt total {total:?} for {draft}, rows plus loading {expected}"
            ));
        }
        let preview = self
            .local
            .fixture()
            .bill_preview(Role::Owner, draft, BalanceMode::AsOnBillDate)
            .unwrap_or_else(|e| self.fail(&format!("bill preview {draft}: {e:?}")));
        let rows: i64 = preview.lines.iter().map(|l| l.amount.minor_units()).sum();
        if rows != preview.items_total.minor_units()
            || rows + preview.loading.minor_units() != preview.total.minor_units()
            || preview.total.minor_units() != expected
        {
            self.fail(&format!(
                "bill preview {draft}: rows {rows} + loading {:?} vs items {:?} and total {:?}, expected {expected}",
                preview.loading, preview.items_total, preview.total
            ));
        }
    }
}

fn components_as_sent(row: &alm_core::CrateRow) -> Components {
    row.components()
        .iter()
        .map(|x| {
            (
                x.product.value(),
                x.quantity,
                x.unit == alm_core::SaleUnit::Piece,
            )
        })
        .collect()
}

/// A whole-bill edit of `draft` made from the core's copy of it: lines and crate rows kept,
/// changed, dropped or added (Case lines at today's price, crates from a template), with
/// another customer, date, mode, payment and loading. One in six is made from a copy one
/// revision old. Returns the intent, the bill as the generator models it, and whether it is
/// stale; `None` for a cancelled bill.
fn whole_bill_edit(
    run: &Run,
    rng: &mut Rng,
    draft: DraftId,
    templates: &[Template],
    sell: &BTreeMap<u64, i64>,
) -> Option<(Intent, Posted, bool)> {
    let fixture = run.local.fixture();
    if fixture.sale_summary(Role::Owner, draft).ok()?.3 {
        return None;
    }
    let (review, _) = fixture.current_sale(Role::Owner, draft).ok()?;
    let mut revision = fixture.sale_revision(Role::Owner, draft).ok()?;
    let mut lines: Vec<EditedLine> = review
        .draft()
        .lines()
        .iter()
        .zip(review.unit_prices())
        .enumerate()
        .map(|(index, (line, price))| EditedLine {
            keep: Some(index),
            line: *line,
            price: *price,
        })
        .collect();
    if lines.len() > 1 && rng.chance(30) {
        lines.remove(usize::try_from(rng.below(lines.len() as u64)).unwrap());
    }
    for edited in &mut lines {
        if rng.chance(40) {
            let product = edited.line.product_id();
            let halves = product.value() == SODA;
            edited.line = alm_core::DraftLine::new(product, either_way(rng, 6, halves));
        }
        if rng.chance(20) {
            edited.price = Money::from_minor_units(edited.price.minor_units() + 50);
        }
    }
    if rng.chance(40) {
        let product = *rng.pick(&[LIME, SODA]);
        lines.push(EditedLine {
            keep: None,
            line: alm_core::DraftLine::new(
                ProductId::new(product),
                either_way(rng, 4, product == SODA),
            ),
            price: Money::from_minor_units(sell[&product]),
        });
    }
    let mut crates: Vec<EditedCrate> = review
        .draft()
        .crate_rows()
        .iter()
        .enumerate()
        .map(|(index, row)| EditedCrate {
            keep: Some(index),
            row: row.clone(),
        })
        .collect();
    if !crates.is_empty() && rng.chance(25) {
        crates.remove(usize::try_from(rng.below(crates.len() as u64)).unwrap());
    }
    for edited in &mut crates {
        if rng.chance(40) {
            let halves = halved(&components_as_sent(&edited.row));
            edited.row = edited.row.with_quantity(either_way(rng, 3, halves));
        }
    }
    if rng.chance(30) {
        let template = rng.pick(templates);
        let quantity = either_way(rng, 2, halved(&template.components));
        crates.push(EditedCrate {
            keep: None,
            row: alm_core::CrateRow::new(quantity, components_of(&template.components)).with_price(
                template.name.into(),
                Money::from_minor_units(template.price),
            ),
        });
    }
    if lines.is_empty() && crates.is_empty() {
        lines.push(EditedLine {
            keep: None,
            line: alm_core::DraftLine::new(ProductId::new(LIME), quantity(rng, 2, false)),
            price: Money::from_minor_units(sell[&LIME]),
        });
    }
    let loading = if rng.chance(40) {
        i64::try_from(rng.below(5)).unwrap() * 25
    } else {
        0
    };
    let edited = Posted {
        lines: lines
            .iter()
            .map(|l| {
                (
                    l.line.product_id().value(),
                    l.line.quantity(),
                    l.price.minor_units(),
                )
            })
            .collect(),
        crates: crates
            .iter()
            .map(|c| {
                (
                    c.row.name().unwrap_or_default().to_owned(),
                    c.row.rate().map_or(0, Money::minor_units),
                    c.row.quantity(),
                    components_as_sent(&c.row),
                )
            })
            .collect(),
        loading,
    };
    let total = edited.total();
    let customer = *rng.pick(&[CUSTOMER, MARKET]);
    let stale = revision > 0 && rng.chance(16);
    if stale {
        revision -= 1;
    }
    let edit = BillEdit {
        revision,
        customer: alm_core::DraftCustomer::Selected {
            id: alm_core::DraftCustomerId::new(customer.0.into()),
            name: customer.1.into(),
        },
        date: rng.pick(DATES).parse().unwrap(),
        mode: *rng.pick(&[PaymentMode::Cash, PaymentMode::Online, PaymentMode::Credit]),
        paid: Money::from_minor_units(some_of(rng, total + 500 * total.signum())),
        loading_rate: Money::from_minor_units(loading),
        lines,
        crates,
        note: None,
    };
    Some((
        Intent::EditBill {
            draft,
            edit: Box::new(edit),
        },
        edited,
        stale,
    ))
}

fn bills() -> usize {
    std::env::var("ALM_RANDOM_BILLS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(BILLS_PER_SEED)
}

fn setup(seed: u64, with_sql: bool) -> (Run, Vec<Template>) {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    shop.set_checkout_product(
        ProductId::new(SODA),
        ProductTerms {
            pack: NonZeroU32::new(SODA_PACK).unwrap(),
            piece_price: Money::from_minor_units(3_200),
            case_price: Money::from_minor_units(6_250),
        },
    )
    .unwrap();
    let mut local = LocalAuthority::new(shop, alm_core::confirmation::demo_fixture::directory())
        .with_clock(differential::rising_clock);
    local.set_caller("diff-device", "diff-owner");
    local.set_role_caller(Role::Manager, "diff-device", "diff-manager");
    let pg = with_sql.then(|| {
        PgAuthority::connect(&local).expect("set ALM_PG_URL to the disposable Postgres fixture")
    });
    let mut run = Run {
        seed,
        step: 0,
        local,
        pg,
        held: None,
    };
    let po = match run.submit(&purchase(
        "Synthetic Depot",
        "2025-02-01",
        &[
            ("Synthetic Lime", Some(LIME), 1_000_000, 6_500),
            ("Synthetic Soda", Some(SODA), 1_000_000, 3_000),
        ],
    )) {
        Ok(Outcome::Created(id)) => id,
        other => run.fail(&format!("purchase order: {other:?}")),
    };
    let core = run.owner();
    run.submit(&receive(
        &core,
        po,
        Some("2025-02-02"),
        "2025-02-03",
        &[(1_000_000, 0), (1_000_000, 0)],
    ))
    .unwrap_or_else(|e| run.fail(&format!("receive: {e:?}")));
    let half = Quantity::from_thousandths(500);
    let specs: [(&'static str, i64, Components); 5] = [
        (
            "Case Crate",
            40_000,
            vec![(LIME, 2.into(), false), (SODA, 3.into(), false)],
        ),
        ("Lime Pieces", 9_000, vec![(LIME, 3.into(), true)]),
        (
            "Soda Pieces",
            15_000,
            vec![(SODA, 4.into(), true), (LIME, 1.into(), false)],
        ),
        ("Odd Soda", 5_000, vec![(SODA, 3.into(), true)]),
        (
            "Half Soda",
            7_325,
            vec![(SODA, half, false), (LIME, 1.into(), false)],
        ),
    ];
    run.held = Some(run.holdings());
    let mut templates = Vec::new();
    for (name, price, components) in specs {
        let terms = Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: name.into(),
            price: Money::from_minor_units(price),
            components: components.clone(),
        });
        let id = match run.submit(&terms) {
            Ok(Outcome::Created(id)) => id,
            other => run.fail(&format!("template {name}: {other:?}")),
        };
        templates.push(Template {
            id,
            name,
            price,
            components,
        });
    }
    (run, templates)
}

/// Accepted operations of one seed: bills posted, edits, cancels, restores, receipts.
#[derive(Debug, Default)]
struct Counts {
    bills: usize,
    posted: usize,
    loose: usize,
    /// Posted bills of several crate rows and no item line.
    crate_only: usize,
    edits: usize,
    /// Whole-bill edits saved, and those refused as made from a stale copy.
    bill_edits: usize,
    stale_edits: usize,
    cancels: usize,
    /// Cancels with a Reason, and restores that took pieces from other lots.
    reasons: usize,
    moved_restores: usize,
    restores: usize,
    receipts: usize,
    /// Bills posted or edited with goods that came back, and money given back on a bill or as a
    /// payment (DEC-044).
    returns: usize,
    given_back: usize,
    /// Commands a Manager sent that committed (DEC-034).
    by_manager: usize,
    steps: usize,
}

/// One seed: `bills` bills and the edits, cancels, restores and receipts between them.
fn run_seed(seed: u64, with_sql: bool) -> Counts {
    let (mut run, templates) = setup(seed, with_sql);
    let mut rng = Rng::new(seed);
    let core = run.owner();
    let sell: BTreeMap<u64, i64> = core
        .products
        .iter()
        .map(|p| (p.id, p.sell.minor_units()))
        .collect();
    let mut posted: Vec<(DraftId, Posted)> = Vec::new();
    let mut next_draft = 10_000;
    let mut n = Counts::default();
    while n.bills < bills() {
        let role = if rng.chance(50) {
            Role::Manager
        } else {
            Role::Owner
        };
        let manager = usize::from(role == Role::Manager);
        match rng.below(100) {
            0..=64 => {
                n.bills += 1;
                next_draft += 1;
                let draft = DraftId::new(next_draft);
                let customer = *rng.pick(&[CUSTOMER, MARKET]);
                let date = *rng.pick(DATES);
                let lines: Vec<(u64, Quantity, i64)> = (0..rng.below(4))
                    .map(|_| {
                        let p = *rng.pick(&[LIME, SODA]);
                        (p, either_way(&mut rng, 6, p == SODA), sell[&p])
                    })
                    .collect();
                let crates: Vec<&Template> =
                    (0..rng.below(3)).map(|_| rng.pick(&templates)).collect();
                let loading = if rng.chance(40) {
                    i64::try_from(rng.below(5)).unwrap() * 25
                } else {
                    0
                };
                let bill = Posted {
                    lines: lines.clone(),
                    crates: crates
                        .iter()
                        .map(|t| {
                            (
                                t.name.to_owned(),
                                t.price,
                                either_way(&mut rng, 3, halved(&t.components)),
                                t.components.clone(),
                            )
                        })
                        .collect(),
                    loading,
                };
                let total = bill.total();
                let paid = if total != 0 && rng.chance(70) {
                    some_of(&mut rng, total)
                } else {
                    0
                };
                let single = lines.is_empty() && bill.crates.len() == 1 && rng.chance(60);
                let intent = if single {
                    let (_, rate, quantity, components) = &bill.crates[0];
                    let template = templates.iter().find(|t| t.price == *rate).unwrap();
                    Intent::SellCrate(alm_sync::CrateSale {
                        draft,
                        template: template.id,
                        quantity: *quantity,
                        customer: (customer.0.into(), customer.1.into()),
                        date: date.parse().unwrap(),
                        paid: Money::from_minor_units(paid),
                        rate: Money::from_minor_units(*rate),
                        components: components.clone(),
                        mode: alm_core::confirmation::PaymentMode::Cash,
                        note: String::new(),
                    })
                } else {
                    let line_refs: Vec<_> = lines.iter().map(|l| (l.0, l.1)).collect();
                    let crate_rows: Vec<_> = bill
                        .crates
                        .iter()
                        .map(|(name, rate, qty, comps)| {
                            (Some(name.as_str()), *rate, *qty, comps.as_slice())
                        })
                        .collect();
                    part_sale(
                        &core,
                        &Bill {
                            draft: next_draft,
                            to: For::Customer(customer),
                            lines: &[],
                            date,
                            paid,
                            loading,
                        },
                        &line_refs,
                        &crate_rows,
                    )
                };
                if let Intent::PostSale(sale) = &intent {
                    new_bill_invariant(&run, &sale.draft, &bill);
                }
                let result = run.submit_as(role, &intent);
                if !single
                    && bill.half_packets() % 2 != 0
                    && !matches!(result, Ok(Outcome::Sale(_)))
                {
                    run.fail(&format!("loose-piece bill rejected: {result:?}"));
                }
                if let Ok(Outcome::Sale(receipt)) = result {
                    n.posted += 1;
                    n.loose += usize::from(bill.half_packets() % 2 != 0);
                    n.returns += usize::from(bill.returned());
                    n.given_back += usize::from(paid < 0);
                    n.by_manager += manager;
                    if lines.is_empty() && bill.crates.len() > 1 {
                        n.crate_only += 1;
                    }
                    let bill = if single {
                        // The crate post charges the authority's loading rate (0 in this shop).
                        Posted { loading: 0, ..bill }
                    } else {
                        bill
                    };
                    run.check_total(draft, &bill, Some(receipt.total));
                    posted.push((draft, bill));
                }
            }
            65..=71 if !posted.is_empty() => {
                let index = usize::try_from(rng.below(posted.len() as u64)).unwrap();
                let (draft, bill) = posted[index].clone();
                let mut edited = bill.clone();
                for line in &mut edited.lines {
                    line.1 = quantity(&mut rng, 6, false);
                    line.2 += i64::try_from(rng.below(3)).unwrap() * 50;
                }
                for row in &mut edited.crates {
                    row.2 = quantity(&mut rng, 3, false);
                    row.1 -= i64::try_from(rng.below(3)).unwrap() * 100;
                }
                let lines = edited
                    .lines
                    .iter()
                    .map(|l| (l.1, l.2))
                    .chain(edited.crates.iter().map(|c| (c.2, c.1)))
                    .map(|(q, rate)| (q.whole().expect("a whole quantity"), rate))
                    .collect();
                if run
                    .submit_as(role, &Intent::EditSale { draft, lines })
                    .is_ok()
                {
                    if bill.returned() {
                        run.fail("a line-only edit of a bill with a return");
                    }
                    n.edits += 1;
                    n.by_manager += manager;
                    run.check_total(draft, &edited, None);
                    posted[index].1 = edited;
                }
            }
            72..=79 if !posted.is_empty() => {
                let index = usize::try_from(rng.below(posted.len() as u64)).unwrap();
                let draft = posted[index].0;
                let Some((intent, edited, stale)) =
                    whole_bill_edit(&run, &mut rng, draft, &templates, &sell)
                else {
                    continue;
                };
                let result = run.submit_as(role, &intent);
                match result {
                    Ok(Outcome::Sale(receipt)) if !stale => {
                        n.bill_edits += 1;
                        n.returns += usize::from(edited.returned());
                        n.by_manager += manager;
                        run.check_total(draft, &edited, Some(receipt.total));
                        posted[index].1 = edited;
                    }
                    Err(AuthorityError::StaleReview) if stale => n.stale_edits += 1,
                    Err(AuthorityError::Rejected(_)) if !stale => {}
                    other => run.fail(&format!("whole-bill edit (stale: {stale}): {other:?}")),
                }
            }
            80..=89 if !posted.is_empty() => {
                let index = usize::try_from(rng.below(posted.len() as u64)).unwrap();
                let (draft, bill) = posted[index].clone();
                let cancel = rng.chance(60);
                let reason = (cancel && rng.chance(50)).then(|| format!("reason {}", run.step));
                let intent = if cancel {
                    Intent::CancelSale {
                        draft,
                        reason: reason.clone(),
                    }
                } else {
                    Intent::RestoreSale { draft }
                };
                let lots_before = run.lots_of(draft);
                let result = run.submit_as(role, &intent);
                if !cancel && role == Role::Manager && result != Err(AuthorityError::Denied) {
                    run.fail("a Manager restored a bill");
                }
                if result.is_ok() {
                    n.by_manager += manager;
                    if cancel {
                        n.cancels += 1;
                        n.reasons += usize::from(reason.is_some());
                    } else {
                        n.restores += 1;
                        n.moved_restores += usize::from(run.lots_of(draft) != lots_before);
                    }
                    run.check_total(draft, &bill, None);
                }
            }
            _ => {
                let customer = rng.pick(&[CUSTOMER, MARKET]).0;
                let mut amount = 100 + i64::try_from(rng.below(5_000)).unwrap();
                if rng.chance(20) {
                    amount = -amount;
                }
                let date = rng.pick(DATES);
                let online = rng.chance(50);
                if run
                    .submit_as(role, &receipt(customer, date, amount, online))
                    .is_ok()
                {
                    n.by_manager += manager;
                    n.receipts += 1;
                    n.given_back += usize::from(amount < 0);
                }
            }
        }
    }
    run.compare_effects();
    for (draft, bill) in &posted {
        run.check_total(*draft, bill, None);
    }
    let sales = run.owner().sales;
    for (draft, bill) in &posted {
        let row = sales.iter().find(|s| s.draft_id == *draft).unwrap();
        if row.total.minor_units() != bill.total() {
            run.fail(&format!("projection total of {draft}: {:?}", row.total));
        }
    }
    n.steps = run.step;
    run.fills_an_empty_shop();
    n
}

/// New Bill's one pricing result for the draft: rows add up to the items total, the loading
/// is the draft's rate per packet and the bill amount is items plus loading.
fn new_bill_invariant(run: &Run, draft: &alm_core::ProvisionalDraft, bill: &Posted) {
    let Ok(pricing) = run
        .local
        .directory()
        .new_bill_pricing(run.local.fixture(), None, draft)
    else {
        run.fail(&format!("New Bill could not price {}", draft.id()));
    };
    let rows: i64 = pricing
        .items
        .iter()
        .map(|l| l.amount.minor_units())
        .chain(pricing.crates.iter().map(|c| c.amount.minor_units()))
        .sum();
    if rows != pricing.items_total.minor_units()
        || pricing.loading.minor_units() != bill.loading_total()
        || pricing.total.minor_units() != rows + pricing.loading.minor_units()
    {
        run.fail(&format!(
            "New Bill pricing of {} does not add up: {pricing:?}",
            draft.id()
        ));
    }
}

#[test]
fn randomized_bills_add_up_locally() {
    run_bills(false);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn randomized_bills_agree_between_core_and_sql_and_add_up() {
    run_bills(true);
}

#[test]
fn bills_beyond_the_stock_match_the_model_locally() {
    beyond_stock::run(false);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn bills_beyond_the_stock_match_the_model_in_core_and_sql() {
    beyond_stock::run(true);
}

fn seeds() -> Vec<u64> {
    match std::env::var("ALM_RANDOM_SEED") {
        Ok(seed) => vec![
            seed.trim_start_matches("0x")
                .parse::<u64>()
                .or_else(|_| u64::from_str_radix(seed.trim_start_matches("0x"), 16))
                .expect("ALM_RANDOM_SEED"),
        ],
        Err(_) => SEEDS.to_vec(),
    }
}

fn run_bills(with_sql: bool) {
    let seeds = seeds();
    let all_seeds = seeds.len() == SEEDS.len();
    let mut moved_restores = 0;
    for seed in seeds {
        let n = run_seed(seed, with_sql);
        if bills() >= 100 {
            assert!(n.loose > 0, "seed {seed:#x}: no loose-piece bill posted");
            for (what, count) in [
                ("whole-bill edit", n.bill_edits),
                ("stale edit", n.stale_edits),
                ("cancel Reason", n.reasons),
                ("return", n.returns),
                ("money given back", n.given_back),
            ] {
                assert!(count > 0, "seed {seed:#x}: no {what}");
            }
        }
        moved_restores += n.moved_restores;
        assert!(
            n.by_manager > 0,
            "seed {seed:#x}: no Manager command committed"
        );
        let sql = if with_sql {
            "core and SQL"
        } else {
            "core only"
        };
        println!("seed {seed:#x}: {n:?}; {sql}");
    }
    if all_seeds && bills() >= 100 {
        assert!(moved_restores > 0, "no restore took pieces from other lots");
    }
}
