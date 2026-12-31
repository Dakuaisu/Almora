//! DEC-041 randomized: seeded bills beyond the stock (item lines, crate rows of Case and Piece
//! components), line and whole-bill edits, cancels, restores, receipts (the Owner's at a rate, a
//! Manager's at the order's) dated in any order, small orders received and later deleted, and
//! counts up and down through zero, each by the Owner or a Manager, through the core's
//! `LocalAuthority` and, with `ALM_PG_URL`, the dev Postgres authority. Every one must be accepted. After every step a model of its own (each
//! product's lots, stock and count shortage; each bill's pieces per lot, short pieces and frozen
//! cost; the Stock value) must match the core; SQL is compared with the core as in the other run.
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{directory, fixture, seed_purchasing};
use alm_core::confirmation::manual_cashbook::ManualCashBook;
use alm_core::confirmation::{BillEdit, EditedLine, ProductTerms};
use alm_core::projection::book::OwnerBook;
use alm_core::{BillDate, DraftId, DraftLine, Money, ProductId, Role};
use alm_sync::{Intent, LocalAuthority, Outcome};

use super::differential::script::{Bill, CUSTOMER, For, LIME, MARKET, SODA, mixed_sale, purchase};
use super::pg_authority::PgAuthority;
use super::{Rng, Run, SEEDS, SODA_PACK, bills, seeds};

const ORDERED: u32 = 1_000_000;
const DATES: &[&str] = &["2025-03-01", "2025-03-03", "2025-03-05", "2025-03-07"];
type Crate = (&'static str, i64, &'static [(u64, u32, bool)]);
/// A receipt's lot: its product, its place among the product's lots and the pieces first put in.
type ReceiptLot = (u64, usize, u32);

const CRATES: &[Crate] = &[
    ("Case Crate", 40_000, &[(LIME, 2, false), (SODA, 3, false)]),
    ("Soda Pieces", 15_000, &[(SODA, 4, true), (LIME, 1, false)]),
    ("Odd Soda", 5_000, &[(SODA, 3, true)]),
];

#[derive(Clone, Debug, PartialEq, Eq)]
struct Lot {
    date: Option<BillDate>,
    pieces: u32,
    unit: Option<i64>,
}

#[derive(Debug)]
struct Item {
    pack: u32,
    stock: i64,
    lots: Vec<Lot>,
    count_short: u32,
    buy: i64,
    order_rate: i64,
    left: u32,
}

impl Item {
    fn fifo(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.lots.len()).collect();
        order.sort_by_key(|&lot| self.lots[lot].date.map(BillDate::parts));
        order
    }

    fn short_unit(&self) -> i64 {
        if self.buy > 0 {
            return self.buy;
        }
        self.fifo()
            .into_iter()
            .rev()
            .find_map(|lot| self.lots[lot].unit)
            .unwrap_or(0)
    }

    fn packets(&self) -> i64 {
        self.stock.div_euclid(i64::from(self.pack))
    }
}

#[derive(Clone, Copy, Debug)]
struct Short {
    pieces: u32,
    unit: i64,
    seq: u64,
    open: bool,
}

#[derive(Clone, Debug)]
struct Line {
    product: u64,
    pieces: u32,
    pack: u32,
    /// `Σ unit × pieces` as posted (over the pack) and the pieces posted, when all were costed.
    basis: Option<(i128, u32)>,
    records: BTreeMap<usize, u32>,
    short: Option<Short>,
}

struct Sale {
    lines: Vec<Line>,
    cost: Option<i64>,
    cancelled: bool,
    crates: bool,
}

struct Model {
    items: BTreeMap<u64, Item>,
    sales: BTreeMap<DraftId, Sale>,
    next_short: u64,
    covered: u64,
}

fn rounded(numerator: i128, denominator: i128) -> i64 {
    i64::try_from((numerator + denominator / 2) / denominator).expect("a cost in range")
}

impl Model {
    fn new(book: &OwnerBook, rates: &[(u64, i64)]) -> Self {
        let items = rates
            .iter()
            .map(|&(id, rate)| {
                let p = book.products.iter().find(|p| p.id == id).unwrap();
                let lots = p
                    .lots
                    .iter()
                    .map(|l| Lot {
                        date: l.date,
                        pieces: l.piece_qty,
                        unit: l.unit_cost.map(Money::minor_units),
                    })
                    .collect();
                let item = Item {
                    pack: p.pack_size,
                    stock: p.piece_qty,
                    lots,
                    count_short: p.count_short,
                    buy: p.buy.minor_units(),
                    order_rate: rate,
                    left: ORDERED,
                };
                (id, item)
            })
            .collect();
        Self {
            items,
            sales: BTreeMap::new(),
            next_short: book.settings.next_short,
            covered: 0,
        }
    }

    /// Takes `pieces` for a line, oldest lot first and the rest short: whether every lot taken
    /// had a cost, and `Σ unit × pieces` with the short pieces at the shortfall rate.
    fn take(&mut self, draft: DraftId, index: usize, pieces: u32) -> (bool, i128) {
        let line = &mut self.sales.get_mut(&draft).expect("the bill").lines[index];
        let item = self.items.get_mut(&line.product).expect("the product");
        item.stock -= i64::from(pieces);
        let (mut known, mut numerator, mut left) = (true, 0_i128, pieces);
        for lot in item.fifo() {
            let taken = left.min(item.lots[lot].pieces);
            if taken == 0 {
                continue;
            }
            item.lots[lot].pieces -= taken;
            left -= taken;
            match item.lots[lot].unit {
                Some(unit) => numerator += i128::from(unit) * i128::from(taken),
                None => known = false,
            }
            *line.records.entry(lot).or_default() += taken;
            if left == 0 {
                return (known, numerator);
            }
        }
        let unit = item.short_unit();
        numerator += i128::from(unit) * i128::from(left);
        if let Some(short) = line.short.as_mut() {
            assert!(short.open, "a take on a cancelled bill");
            short.pieces += left;
        } else {
            line.short = Some(Short {
                pieces: left,
                unit,
                seq: self.next_short,
                open: true,
            });
            self.next_short += 1;
        }
        (known, numerator)
    }

    /// Gives back `pieces` of a line: its short pieces, then its newest lots.
    fn release(&mut self, draft: DraftId, index: usize, pieces: u32) {
        let line = &mut self.sales.get_mut(&draft).expect("the bill").lines[index];
        let item = self.items.get_mut(&line.product).expect("the product");
        item.stock += i64::from(pieces);
        let mut left = pieces;
        if let Some(mut short) = line.short {
            let back = left.min(short.pieces);
            short.pieces -= back;
            left -= back;
            line.short = (short.pieces > 0).then_some(short);
        }
        for lot in item.fifo().into_iter().rev() {
            if left == 0 {
                break;
            }
            let Some(held) = line.records.get_mut(&lot) else {
                continue;
            };
            let back = left.min(*held);
            item.lots[lot].pieces += back;
            *held -= back;
            left -= back;
            if *held == 0 {
                line.records.remove(&lot);
            }
        }
        assert_eq!(left, 0, "a release beyond the line's pieces");
    }

    /// Covers the product's shortage from its lots, oldest lot first: the count's own, then
    /// each open line's in the order it arose.
    fn settle(&mut self, product: u64) {
        let item = self.items.get_mut(&product).expect("the product");
        let order = item.fifo();
        let take = |wanted: u32, item: &mut Item| {
            let lot = order
                .iter()
                .copied()
                .find(|&lot| item.lots[lot].pieces > 0)?;
            let taken = wanted.min(item.lots[lot].pieces);
            item.lots[lot].pieces -= taken;
            Some((lot, taken))
        };
        while item.count_short > 0 {
            let Some((_, taken)) = take(item.count_short, item) else {
                return;
            };
            item.count_short -= taken;
            self.covered += u64::from(taken);
        }
        let mut open = Vec::new();
        for (draft, sale) in &self.sales {
            for (index, line) in sale.lines.iter().enumerate() {
                if let Some(short) = line.short
                    && short.open
                    && line.product == product
                {
                    open.push((short.seq, *draft, index));
                }
            }
        }
        open.sort_unstable();
        for (_, draft, index) in open {
            let line = &mut self.sales.get_mut(&draft).expect("the bill").lines[index];
            while let Some(mut short) = line.short {
                let Some((lot, taken)) = take(short.pieces, item) else {
                    return;
                };
                short.pieces -= taken;
                line.short = (short.pieces > 0).then_some(short);
                *line.records.entry(lot).or_default() += taken;
                self.covered += u64::from(taken);
            }
        }
    }

    fn post(&mut self, draft: DraftId, demands: &[(u64, u32)], crates: bool) {
        let lines = demands
            .iter()
            .map(|&(product, pieces)| Line {
                product,
                pieces,
                pack: self.items[&product].pack,
                basis: None,
                records: BTreeMap::new(),
                short: None,
            })
            .collect();
        self.sales.insert(
            draft,
            Sale {
                lines,
                cost: None,
                cancelled: false,
                crates,
            },
        );
        let mut cost = Some(0);
        for (index, &(product, pieces)) in demands.iter().enumerate() {
            let (known, numerator) = self.take(draft, index, pieces);
            let pack = i128::from(self.items[&product].pack);
            self.sales.get_mut(&draft).unwrap().lines[index].basis =
                known.then_some((numerator, pieces));
            cost = cost
                .zip(known.then(|| rounded(numerator, pack)))
                .map(|(sum, line)| sum + line);
        }
        self.sales.get_mut(&draft).unwrap().cost = cost;
    }

    /// The in-place edit: each line to `packets`, its cost its cost as posted per piece.
    fn edit_lines(&mut self, draft: DraftId, packets: &[u32]) {
        for (index, &packets) in packets.iter().enumerate() {
            let line = &self.sales[&draft].lines[index];
            let (from, to) = (line.pieces, packets * line.pack);
            match to.cmp(&from) {
                Ordering::Greater => {
                    self.take(draft, index, to - from);
                }
                Ordering::Less => self.release(draft, index, from - to),
                Ordering::Equal => {}
            }
            self.sales.get_mut(&draft).unwrap().lines[index].pieces = to;
        }
        let sale = self.sales.get_mut(&draft).unwrap();
        sale.cost = sale
            .lines
            .iter()
            .map(|line| {
                line.basis.map(|(numerator, posted)| {
                    rounded(
                        numerator * i128::from(line.pieces),
                        i128::from(line.pack) * i128::from(posted),
                    )
                })
            })
            .sum();
        let products: BTreeSet<u64> = sale.lines.iter().map(|line| line.product).collect();
        for product in products {
            self.settle(product);
        }
    }

    /// Edit Bill: `(the posted line kept, product, packets)` per line of the edited bill.
    fn edit_bill(&mut self, draft: DraftId, edited: &[(Option<usize>, u64, u32)]) {
        let posted = std::mem::take(&mut self.sales.get_mut(&draft).unwrap().lines);
        let kept: BTreeSet<usize> = edited.iter().filter_map(|line| line.0).collect();
        let mut touched: BTreeSet<u64> = posted.iter().map(|line| line.product).collect();
        for (_, line) in posted
            .iter()
            .enumerate()
            .filter(|(index, _)| !kept.contains(index))
        {
            let item = self.items.get_mut(&line.product).unwrap();
            for (&lot, &pieces) in &line.records {
                item.lots[lot].pieces += pieces;
                item.stock += i64::from(pieces);
            }
            if let Some(short) = line.short {
                item.stock += i64::from(short.pieces);
            }
        }
        let lines: Vec<Line> = edited
            .iter()
            .map(|&(keep, product, _)| {
                touched.insert(product);
                keep.map_or_else(
                    || Line {
                        product,
                        pieces: 0,
                        pack: self.items[&product].pack,
                        basis: None,
                        records: BTreeMap::new(),
                        short: None,
                    },
                    |old| posted[old].clone(),
                )
            })
            .collect();
        self.sales.get_mut(&draft).unwrap().lines = lines;
        for (index, &(keep, _, packets)) in edited.iter().enumerate() {
            let line = &self.sales[&draft].lines[index];
            let (from, to) = (line.pieces, packets * line.pack);
            if keep.is_some() && to < from {
                self.release(draft, index, from - to);
            }
        }
        let mut cost = Some(0);
        for (index, &(keep, _, packets)) in edited.iter().enumerate() {
            let line = &self.sales[&draft].lines[index];
            let (pack, from, basis) = (line.pack, line.pieces, line.basis);
            let to = packets * pack;
            let line_cost = if keep.is_some() {
                if to > from {
                    self.take(draft, index, to - from);
                }
                basis.map(|(numerator, posted)| {
                    rounded(
                        numerator * i128::from(to),
                        i128::from(pack) * i128::from(posted),
                    )
                })
            } else {
                let (known, numerator) = self.take(draft, index, to);
                self.sales.get_mut(&draft).unwrap().lines[index].basis =
                    known.then_some((numerator, to));
                known.then(|| rounded(numerator, i128::from(pack)))
            };
            self.sales.get_mut(&draft).unwrap().lines[index].pieces = to;
            cost = cost.zip(line_cost).map(|(sum, line)| sum + line);
        }
        self.sales.get_mut(&draft).unwrap().cost = cost;
        for product in touched {
            self.settle(product);
        }
    }

    fn cancel(&mut self, draft: DraftId) {
        let sale = self.sales.get_mut(&draft).unwrap();
        let mut touched = BTreeSet::new();
        for line in &mut sale.lines {
            let item = self.items.get_mut(&line.product).unwrap();
            for (&lot, &pieces) in &line.records {
                item.lots[lot].pieces += pieces;
                item.stock += i64::from(pieces);
            }
            if let Some(short) = line.short.as_mut() {
                item.stock += i64::from(short.pieces);
                short.open = false;
            }
            touched.insert(line.product);
        }
        sale.cancelled = true;
        for product in touched {
            self.settle(product);
        }
    }

    /// Takes back the bill's pieces from their lots, the rest oldest lot first and short;
    /// whether it went short.
    fn restore(&mut self, draft: DraftId) -> bool {
        let sale = self.sales.get_mut(&draft).unwrap();
        let mut need = BTreeMap::<usize, u32>::new();
        for (index, line) in sale.lines.iter_mut().enumerate() {
            if let Some(short) = line.short.take() {
                *need.entry(index).or_default() += short.pieces;
            }
        }
        for (index, line) in sale.lines.iter_mut().enumerate() {
            let item = self.items.get_mut(&line.product).unwrap();
            let held: Vec<(usize, u32)> = line.records.iter().map(|(&l, &p)| (l, p)).collect();
            for (lot, pieces) in held {
                let back = pieces.min(item.lots[lot].pieces);
                item.lots[lot].pieces -= back;
                item.stock -= i64::from(back);
                if back < pieces {
                    *need.entry(index).or_default() += pieces - back;
                    if back == 0 {
                        line.records.remove(&lot);
                    } else {
                        line.records.insert(lot, back);
                    }
                }
            }
        }
        sale.cancelled = false;
        let before = self.next_short;
        for (index, pieces) in need {
            self.take(draft, index, pieces);
        }
        self.next_short != before
    }

    /// Sets the stock to `target` pieces: a rise is a lot at the shortage's cost that day
    /// (DEC-042) that covers the shortage first; a fall takes the oldest lots and the rest is the
    /// count's own shortage.
    fn count(&mut self, product: u64, target: i64, date: BillDate) {
        let item = self.items.get_mut(&product).unwrap();
        match target.cmp(&item.stock) {
            Ordering::Greater => {
                let unit = item.short_unit();
                item.lots.push(Lot {
                    date: Some(date),
                    pieces: u32::try_from(target - item.stock).unwrap(),
                    unit: Some(unit),
                });
                item.stock = target;
                self.settle(product);
            }
            Ordering::Less => {
                let mut left = item.stock.abs_diff(target);
                for lot in item.fifo() {
                    let taken = item.lots[lot]
                        .pieces
                        .min(u32::try_from(left).unwrap_or(u32::MAX));
                    item.lots[lot].pieces -= taken;
                    left -= u64::from(taken);
                    if left == 0 {
                        break;
                    }
                }
                item.count_short += u32::try_from(left).unwrap();
                item.stock = target;
            }
            Ordering::Equal => {}
        }
    }

    fn receive(&mut self, product: u64, packets: u32, rate: i64, date: BillDate) {
        let item = self.items.get_mut(&product).unwrap();
        if rate > 0 {
            item.order_rate = rate;
        }
        item.left -= packets;
        let unit = item.order_rate;
        self.take_in(product, packets, rate, unit, date);
    }

    /// Puts a receipt's lot in at `unit`; a rate is the new buy price.
    fn take_in(
        &mut self,
        product: u64,
        packets: u32,
        rate: i64,
        unit: i64,
        date: BillDate,
    ) -> ReceiptLot {
        let item = self.items.get_mut(&product).unwrap();
        if rate > 0 {
            item.buy = rate;
        }
        let (lot, pieces) = (item.lots.len(), packets * item.pack);
        item.stock += i64::from(pieces);
        item.lots.push(Lot {
            date: Some(date),
            pieces,
            unit: Some(unit),
        });
        self.settle(product);
        (product, lot, pieces)
    }

    /// Deletes the order that made `lots`, as if never received: the pieces live bills took go
    /// short at the lot's rate, in posting order, what a count took is the count's shortage, and
    /// the other lots cover what they can. The lot stays, empty and without a rate.
    fn delete_order(&mut self, lots: &[ReceiptLot]) {
        for &(product, lot, first) in lots {
            let item = self.items.get_mut(&product).unwrap();
            let unit = item.lots[lot].unit.expect("a receipt's rate");
            let mut live = 0;
            for sale in self.sales.values_mut().filter(|sale| !sale.cancelled) {
                for line in sale.lines.iter_mut().filter(|l| l.product == product) {
                    let Some(pieces) = line.records.remove(&lot) else {
                        continue;
                    };
                    live += pieces;
                    if let Some(short) = line.short.as_mut() {
                        short.pieces += pieces;
                    } else {
                        line.short = Some(Short {
                            pieces,
                            unit,
                            seq: self.next_short,
                            open: true,
                        });
                        self.next_short += 1;
                    }
                }
            }
            item.count_short += first - item.lots[lot].pieces - live;
            item.stock -= i64::from(first);
            (item.lots[lot].pieces, item.lots[lot].unit) = (0, None);
        }
        for product in lots.iter().map(|lot| lot.0).collect::<BTreeSet<_>>() {
            self.settle(product);
        }
    }

    fn value(&self) -> Option<i64> {
        self.items
            .values()
            .flat_map(|item| {
                item.lots.iter().filter(|lot| lot.pieces > 0).map(|lot| {
                    lot.unit.map(|unit| {
                        rounded(
                            i128::from(unit) * i128::from(lot.pieces),
                            i128::from(item.pack),
                        )
                    })
                })
            })
            .sum()
    }
}

fn book(run: &Run) -> OwnerBook {
    run.local
        .fixture()
        .owner_book(Role::Owner, &ManualCashBook::default())
        .expect("owner book")
}

/// The model against the core's book and Stock value.
fn check(run: &Run, model: &Model, what: &str) {
    let book = book(run);
    for (&id, item) in &model.items {
        let p = book.products.iter().find(|p| p.id == id).unwrap();
        let lots: Vec<Lot> = p
            .lots
            .iter()
            .map(|l| Lot {
                date: l.date,
                pieces: l.piece_qty,
                unit: l.unit_cost.map(Money::minor_units),
            })
            .collect();
        let core = (p.piece_qty, p.count_short, lots);
        let want = (item.stock, item.count_short, item.lots.clone());
        if core != want {
            run.fail(&format!(
                "{what}: product {id}\n  core  {core:?}\n  model {want:?}"
            ));
        }
    }
    if book.settings.next_short != model.next_short {
        run.fail(&format!(
            "{what}: next short {} in the core, {} in the model",
            book.settings.next_short, model.next_short
        ));
    }
    let sales: BTreeMap<DraftId, &alm_core::projection::book::BookSale> =
        book.sales.iter().map(|s| (s.draft, s)).collect();
    for (draft, sale) in &model.sales {
        let s = sales[draft];
        let core = (
            s.cancelled,
            s.cost.map(Money::minor_units),
            s.allocations
                .iter()
                .map(|a| (a.line, a.lot, a.piece_qty))
                .collect::<Vec<_>>(),
            s.shorts
                .iter()
                .map(|x| (x.line, x.piece_qty, x.unit_cost.minor_units(), x.seq))
                .collect::<Vec<_>>(),
        );
        let index = |i: usize| u64::try_from(i).unwrap();
        let want = (
            sale.cancelled,
            sale.cost,
            sale.lines
                .iter()
                .enumerate()
                .flat_map(|(i, l)| {
                    l.records
                        .iter()
                        .map(move |(&lot, &q)| (index(i), index(lot), q))
                })
                .collect::<Vec<_>>(),
            sale.lines
                .iter()
                .enumerate()
                .filter_map(|(i, l)| l.short.map(|x| (index(i), x.pieces, x.unit, x.seq)))
                .collect::<Vec<_>>(),
        );
        if core != want {
            run.fail(&format!(
                "{what}: bill {draft}\n  core  {core:?}\n  model {want:?}"
            ));
        }
    }
    let value = run
        .local
        .fixture()
        .stock_list(Role::Owner, "", false)
        .expect("the Stock screen")
        .value
        .map(Money::minor_units);
    if value != model.value() {
        run.fail(&format!(
            "{what}: Stock value {value:?} in the core, {:?} in the model",
            model.value()
        ));
    }
}

fn accept(run: &mut Run, role: Role, what: &str, intent: &Intent) -> Outcome {
    match run.submit_as(role, intent) {
        Ok(outcome) => outcome,
        Err(error) => run.fail(&format!(
            "{what} by {role:?} refused: {error:?}\n{intent:?}"
        )),
    }
}

#[derive(Debug, Default)]
struct Counts {
    ops: usize,
    posts: usize,
    crate_bills: usize,
    line_edits: usize,
    bill_edits: usize,
    cancels: usize,
    restores: usize,
    /// Restores that took pieces beyond the stock.
    short_restores: usize,
    receipts: usize,
    counts: usize,
    /// Counts that left the count's own shortage.
    count_shorts: usize,
    small_orders: usize,
    order_deletes: usize,
    /// Steps after which a product's stock was below zero.
    below_zero: usize,
    /// Short pieces covered from the lots.
    covered: u64,
    by_manager: usize,
}

fn quantity(rng: &mut Rng, most: u64) -> u32 {
    1 + u32::try_from(rng.below(most)).unwrap()
}

fn run_seed(seed: u64, with_sql: bool) -> Counts {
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
    let mut local =
        LocalAuthority::new(shop, directory()).with_clock(super::differential::rising_clock);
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
    let rates = [(LIME, 6_500), (SODA, 3_000)];
    let po = match run.submit(&purchase(
        "Synthetic Depot",
        "2025-02-01",
        &[
            ("Synthetic Lime", Some(LIME), ORDERED, rates[0].1),
            ("Synthetic Soda", Some(SODA), ORDERED, rates[1].1),
        ],
    )) {
        Ok(Outcome::Created(id)) => id,
        other => run.fail(&format!("purchase order: {other:?}")),
    };
    let core = run.owner();
    let sell: BTreeMap<u64, i64> = core
        .products
        .iter()
        .map(|p| (p.id, p.sell.minor_units()))
        .collect();
    let mut model = Model::new(&book(&run), &rates);
    check(&run, &model, "the seed");
    let mut rng = Rng::new(seed ^ 0xDEC0_0041);
    let mut next_draft = 30_000;
    let mut small_orders: Vec<(u64, Vec<ReceiptLot>)> = Vec::new();
    let mut n = Counts::default();
    while n.ops < bills() {
        n.ops += 1;
        let mut role = if rng.chance(50) {
            Role::Manager
        } else {
            Role::Owner
        };
        let bills_where = |keep: fn(&Sale) -> bool| -> Vec<DraftId> {
            model
                .sales
                .iter()
                .filter(|(_, sale)| keep(sale))
                .map(|(draft, _)| *draft)
                .collect()
        };
        let active = bills_where(|s| !s.cancelled);
        let editable = bills_where(|s| !s.cancelled && !s.crates);
        let cancelled = bills_where(|s| s.cancelled);
        let date: BillDate = rng.pick(DATES).parse().unwrap();
        let what = match rng.below(112) {
            0..=44 => {
                next_draft += 1;
                let draft = DraftId::new(next_draft);
                let lines: Vec<(u64, u32)> = (0..=rng.below(3))
                    .map(|_| (*rng.pick(&[LIME, SODA]), quantity(&mut rng, 8)))
                    .collect();
                let row = rng.chance(30).then(|| {
                    let &(name, rate, components) = rng.pick(CRATES);
                    (name, rate, quantity(&mut rng, 2), components)
                });
                let rows: Vec<_> = row
                    .iter()
                    .map(|&(name, rate, crates, components)| (Some(name), rate, crates, components))
                    .collect();
                let intent = mixed_sale(
                    &core,
                    &Bill {
                        draft: next_draft,
                        to: For::Customer(*rng.pick(&[CUSTOMER, MARKET])),
                        lines: &lines,
                        date: "2025-03-02",
                        paid: 0,
                        loading: 0,
                    },
                    &rows,
                );
                let pack = |product: u64| model.items[&product].pack;
                let mut demands: Vec<(u64, u32)> =
                    lines.iter().map(|&(p, q)| (p, q * pack(p))).collect();
                if let Some((_, _, crates, components)) = row {
                    for &(p, q, piece) in components {
                        demands.push((p, q * crates * if piece { 1 } else { pack(p) }));
                    }
                }
                accept(&mut run, role, "a bill", &intent);
                model.post(draft, &demands, row.is_some());
                n.posts += 1;
                n.crate_bills += usize::from(row.is_some());
                "a bill"
            }
            45..=54 if !editable.is_empty() => {
                let draft = *rng.pick(&editable);
                let lines = &model.sales[&draft].lines;
                let packets: Vec<u32> = lines.iter().map(|_| quantity(&mut rng, 10)).collect();
                let intent = Intent::EditSale {
                    draft,
                    lines: lines
                        .iter()
                        .zip(&packets)
                        .map(|(line, &q)| (q, sell[&line.product]))
                        .collect(),
                };
                accept(&mut run, role, "a line edit", &intent);
                model.edit_lines(draft, &packets);
                n.line_edits += 1;
                "a line edit"
            }
            55..=61 if !editable.is_empty() => {
                let draft = *rng.pick(&editable);
                let mut edited: Vec<(Option<usize>, u64, u32)> = model.sales[&draft]
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(i, line)| (Some(i), line.product, line.pieces / line.pack))
                    .collect();
                if edited.len() > 1 && rng.chance(30) {
                    edited.remove(usize::try_from(rng.below(edited.len() as u64)).unwrap());
                }
                for line in &mut edited {
                    if rng.chance(50) {
                        line.2 = quantity(&mut rng, 10);
                    }
                }
                if rng.chance(40) {
                    edited.push((None, *rng.pick(&[LIME, SODA]), quantity(&mut rng, 6)));
                }
                let fixture = run.local.fixture();
                let (review, receipt) = fixture.current_sale(Role::Owner, draft).unwrap();
                let edit = BillEdit {
                    revision: fixture.sale_revision(Role::Owner, draft).unwrap(),
                    customer: review.draft().customer().clone(),
                    date: review.draft().bill_date().unwrap(),
                    mode: review.mode(),
                    paid: receipt.received.unwrap(),
                    loading_rate: review.loading_rate(),
                    lines: edited
                        .iter()
                        .map(|&(keep, product, packets)| EditedLine {
                            keep,
                            line: DraftLine::new(
                                ProductId::new(product),
                                NonZeroU32::new(packets).unwrap(),
                            ),
                            price: Money::from_minor_units(sell[&product]),
                        })
                        .collect(),
                    crates: Vec::new(),
                    note: None,
                };
                let intent = Intent::EditBill {
                    draft,
                    edit: Box::new(edit),
                };
                accept(&mut run, role, "a whole-bill edit", &intent);
                model.edit_bill(draft, &edited);
                n.bill_edits += 1;
                "a whole-bill edit"
            }
            62..=71 if !active.is_empty() => {
                let draft = *rng.pick(&active);
                let intent = Intent::CancelSale {
                    draft,
                    reason: None,
                };
                accept(&mut run, role, "a cancel", &intent);
                model.cancel(draft);
                n.cancels += 1;
                "a cancel"
            }
            72..=78 if !cancelled.is_empty() => {
                role = Role::Owner;
                let draft = *rng.pick(&cancelled);
                accept(&mut run, role, "a restore", &Intent::RestoreSale { draft });
                n.short_restores += usize::from(model.restore(draft));
                n.restores += 1;
                "a restore"
            }
            79..=90 => {
                let mut quantities = [LIME, SODA].map(|product| {
                    let packets = model.items[&product].packets();
                    let extra = if packets < 0 {
                        rng.below(packets.unsigned_abs() + 1)
                    } else {
                        0
                    };
                    u32::try_from(rng.below(18) + extra).unwrap()
                });
                if quantities == [0, 0] {
                    quantities[0] = 1;
                }
                let remaining = vec![
                    model.items[&LIME].left.into(),
                    model.items[&SODA].left.into(),
                ];
                let prices = [
                    6_300 + 100 * i64::try_from(rng.below(5)).unwrap(),
                    2_900 + 100 * i64::try_from(rng.below(5)).unwrap(),
                ];
                let intent = if role == Role::Owner {
                    Intent::ReceivePurchaseOrder {
                        po,
                        date: Some(date),
                        today: date,
                        lines: quantities
                            .iter()
                            .zip(prices)
                            .map(|(&q, rate)| (q.into(), Money::from_minor_units(rate)))
                            .collect(),
                        remaining,
                    }
                } else {
                    Intent::ReceiveGoods {
                        po,
                        date: Some(date),
                        today: date,
                        lines: quantities.map(Into::into).to_vec(),
                        remaining,
                    }
                };
                accept(&mut run, role, "a receipt", &intent);
                for ((product, q), rate) in [LIME, SODA].into_iter().zip(quantities).zip(prices) {
                    if q > 0 {
                        let rate = if role == Role::Owner { rate } else { 0 };
                        model.receive(product, q, rate, date);
                    }
                }
                n.receipts += 1;
                "a receipt"
            }
            100..=105 => {
                role = Role::Owner;
                let quantities = [quantity(&mut rng, 6), quantity(&mut rng, 6)];
                let ordered =
                    [6_400, 2_800].map(|rate| rate + 100 * i64::try_from(rng.below(5)).unwrap());
                let rates = ordered.map(|rate| if rng.chance(30) { 0 } else { rate + 50 });
                let order = purchase(
                    "Synthetic Small Depot",
                    "2025-03-01",
                    &[
                        ("Synthetic Lime", Some(LIME), quantities[0], ordered[0]),
                        ("Synthetic Soda", Some(SODA), quantities[1], ordered[1]),
                    ],
                );
                let small = match accept(&mut run, role, "a small order", &order) {
                    Outcome::Created(id) => id,
                    other => run.fail(&format!("a small order: {other:?}")),
                };
                let receipt = Intent::ReceivePurchaseOrder {
                    po: small,
                    date: Some(date),
                    today: date,
                    lines: (quantities.into_iter().zip(rates))
                        .map(|(q, rate)| (q.into(), Money::from_minor_units(rate)))
                        .collect(),
                    remaining: quantities.map(Into::into).to_vec(),
                };
                accept(&mut run, role, "a small order's receipt", &receipt);
                let lots = [(LIME, 0), (SODA, 1)].map(|(product, i)| {
                    let unit = if rates[i] > 0 { rates[i] } else { ordered[i] };
                    model.take_in(product, quantities[i], rates[i], unit, date)
                });
                small_orders.push((small, lots.to_vec()));
                n.small_orders += 1;
                "a small order"
            }
            106..=111 if !small_orders.is_empty() => {
                role = Role::Owner;
                let at = usize::try_from(rng.below(small_orders.len() as u64)).unwrap();
                let (po, lots) = small_orders.remove(at);
                // One change since it was saved: its receipt.
                let delete = Intent::DeletePurchaseOrder { po, edits: 1 };
                accept(&mut run, role, "an order's delete", &delete);
                model.delete_order(&lots);
                n.order_deletes += 1;
                "an order's delete"
            }
            _ => {
                let product = *rng.pick(&[LIME, SODA]);
                let item = &model.items[&product];
                let packets = item.packets();
                let counted = if rng.chance(75) {
                    packets - i64::try_from(rng.below(8)).unwrap()
                } else {
                    packets + 1 + i64::try_from(rng.below(5)).unwrap()
                };
                let intent = Intent::CountStock {
                    product,
                    counted,
                    fridge: None,
                    date,
                    reason: Some("count".into()),
                    note: None,
                    on_hand: packets,
                    loose: Some(0),
                    on_hand_pieces: Some(item.stock),
                    pack: Some(item.pack),
                };
                let target = counted * i64::from(item.pack);
                accept(&mut run, role, "a count", &intent);
                model.count(product, target, date);
                n.counts += 1;
                n.count_shorts += usize::from(model.items[&product].count_short > 0);
                "a count"
            }
        };
        n.by_manager += usize::from(role == Role::Manager);
        check(&run, &model, what);
        n.below_zero += usize::from(model.items.values().any(|item| item.stock < 0));
    }
    run.compare_effects();
    n.covered = model.covered;
    n
}

pub(super) fn run(with_sql: bool) {
    let seeds = seeds();
    let all = seeds.len() == SEEDS.len();
    let (mut count_shorts, mut short_restores) = (0, 0);
    for seed in seeds {
        let n = run_seed(seed, with_sql);
        if bills() >= 100 {
            for (what, count) in [
                ("bill", n.posts),
                ("crate bill", n.crate_bills),
                ("line edit", n.line_edits),
                ("whole-bill edit", n.bill_edits),
                ("cancel", n.cancels),
                ("restore", n.restores),
                ("receipt", n.receipts),
                ("count", n.counts),
                ("small order", n.small_orders),
                ("deleted order", n.order_deletes),
                ("step below zero", n.below_zero),
                ("Manager command", n.by_manager),
            ] {
                assert!(count > 0, "seed {seed:#x}: no {what}");
            }
            assert!(n.covered > 0, "seed {seed:#x}: no shortage covered");
        }
        count_shorts += n.count_shorts;
        short_restores += n.short_restores;
        let sql = if with_sql {
            "core and SQL"
        } else {
            "core only"
        };
        println!("beyond stock, seed {seed:#x}: {n:?}; {sql}");
    }
    if all && bills() >= 100 {
        assert!(count_shorts > 0, "no count below the lots");
        assert!(short_restores > 0, "no restore beyond the stock");
    }
}
