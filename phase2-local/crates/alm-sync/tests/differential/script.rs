//! Intent builders for the scripted scenarios.
use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::projection::ProjectionSnapshot;
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Quantity,
};
use alm_sync::{
    CrateTerms, Intent, ProductTerms, PurchaseLineTerms, PurchaseOrderTerms, SaleIntent,
};

pub const LIME: u64 = 1;
pub const SODA: u64 = 2;
pub const CUSTOMER: (&str, &str) = ("batch1-customer", "Synthetic Customer");
pub const MARKET: (&str, &str) = ("batch1-market", "Synthetic Market");

pub fn day(text: &str) -> BillDate {
    text.parse().unwrap()
}

pub fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

/// Who a bill is for.
pub enum For<'a> {
    Customer((&'a str, &'a str)),
    Typed(&'a str),
    Walkin,
}

pub struct Bill<'a> {
    pub draft: u64,
    pub to: For<'a>,
    pub lines: &'a [(u64, u32)],
    pub date: &'a str,
    pub paid: i64,
    pub loading: i64,
}

/// A reviewed sale priced at the core's current sell rates.
pub fn sale(core: &ProjectionSnapshot, bill: &Bill<'_>) -> Intent {
    let lines: Vec<_> = bill.lines.iter().map(|(p, q)| (*p, (*q).into())).collect();
    part_sale(core, bill, &lines, &[])
}

/// `lines` and `crates` on `bill` in place of its own lines, in part quantities (DEC-044).
pub fn part_sale(
    core: &ProjectionSnapshot,
    bill: &Bill<'_>,
    lines: &[(u64, Quantity)],
    crates: &[PartCrate<'_>],
) -> Intent {
    let prices = lines
        .iter()
        .map(|(p, _)| core.products.iter().find(|x| x.id == *p).unwrap().sell)
        .collect();
    let customer = match bill.to {
        For::Customer((id, name)) => DraftCustomer::Selected {
            id: DraftCustomerId::new(id.into()),
            name: name.into(),
        },
        For::Typed(name) => DraftCustomer::Typed(name.into()),
        For::Walkin => DraftCustomer::Unassigned,
    };
    let lines = lines
        .iter()
        .map(|(p, q)| DraftLine::new(ProductId::new(*p), *q))
        .collect();
    let mut draft = ProvisionalDraft::new(DraftId::new(bill.draft), lines)
        .with_customer(customer)
        .with_bill_date(Some(day(bill.date)))
        .with_loading_rate(rs(bill.loading));
    for (name, rate, quantity, components) in crates {
        let row = alm_core::CrateRow::new(*quantity, components_of(components));
        draft.add_crate_row(match name {
            Some(name) => row.with_price((*name).into(), rs(*rate)),
            None => row,
        });
    }
    Intent::PostSale(SaleIntent {
        draft,
        date: day(bill.date),
        paid: rs(bill.paid),
        prices,
        mode: alm_core::confirmation::PaymentMode::Cash,
    })
}

/// `intent` (a [`sale`] or [`crate_sale`]) paid in `mode` (DEC-040).
pub fn paid_in(intent: Intent, mode: alm_core::confirmation::PaymentMode) -> Intent {
    match intent {
        Intent::PostSale(mut sale) => {
            sale.mode = mode;
            Intent::PostSale(sale)
        }
        Intent::SellCrate(mut sale) => {
            sale.mode = mode;
            Intent::SellCrate(sale)
        }
        other => panic!("a sale, got {other:?}"),
    }
}

/// `intent` (a [`sale`]) as made on a device: its draft keeps its number and carries `origin`
/// (`<account>:<device>`).
pub fn on_device(intent: Intent, origin: &str) -> Intent {
    let Intent::PostSale(mut sale) = intent else {
        panic!("a sale")
    };
    let id = DraftId::scoped(origin, sale.draft.id().value()).unwrap();
    let draft = &sale.draft;
    let mut moved = ProvisionalDraft::new(id, draft.lines().to_vec())
        .with_customer(draft.customer().clone())
        .with_bill_date(draft.bill_date())
        .with_loading_rate(draft.loading_rate());
    for row in draft.crate_rows() {
        moved.add_crate_row(row.clone());
    }
    sale.draft = moved;
    Intent::PostSale(sale)
}

/// A crate row copied onto a bill: `(name, rate, crates, components)`; no name leaves it
/// unpriced.
pub type CrateLine<'a> = (Option<&'a str>, i64, u32, &'a [(u64, u32, bool)]);

/// `(product, quantity, piece)`, as the terms carry a crate's component.
pub type Component = (u64, Quantity, bool);

/// A [`CrateLine`] in part quantities.
pub type PartCrate<'a> = (Option<&'a str>, i64, Quantity, &'a [Component]);

/// [`sale`] with crate rows beside its lines (the HTML's New Bill mixing `crateRow`s).
pub fn mixed_sale(core: &ProjectionSnapshot, bill: &Bill<'_>, crates: &[CrateLine<'_>]) -> Intent {
    let lines: Vec<_> = bill.lines.iter().map(|(p, q)| (*p, (*q).into())).collect();
    let components: Vec<_> = crates.iter().map(|row| counted(row.3)).collect();
    let rows: Vec<PartCrate<'_>> = crates
        .iter()
        .zip(&components)
        .map(|((name, rate, quantity, _), components)| {
            (*name, *rate, (*quantity).into(), components.as_slice())
        })
        .collect();
    part_sale(core, bill, &lines, &rows)
}

/// A crate row's components for a draft.
pub fn components_of(components: &[Component]) -> Vec<alm_core::CrateComponent> {
    components
        .iter()
        .map(|(product, quantity, piece)| {
            alm_core::CrateComponent::new(
                ProductId::new(*product),
                *quantity,
                if *piece {
                    alm_core::SaleUnit::Piece
                } else {
                    alm_core::SaleUnit::Case
                },
            )
        })
        .collect()
}

pub fn receipt(customer: &str, date: &str, paise: i64, online: bool) -> Intent {
    Intent::RecordReceipt {
        customer: customer.into(),
        date: day(date),
        amount: rs(paise),
        online,
        note: String::new(),
    }
}

pub fn cash_day(id: Option<u64>, date: &str, cash: i64, paytm: i64, misc: i64) -> Intent {
    Intent::SaveCashDay {
        id,
        date: day(date),
        amounts: CashBookAmounts {
            cash: rs(cash),
            paytm: rs(paytm),
            misc: rs(misc),
            ..CashBookAmounts::ZERO
        },
        notes: None,
    }
}

pub fn product(
    id: u64,
    new: bool,
    item: &str,
    buy: i64,
    sell: i64,
    was: Option<(i64, i64)>,
) -> Intent {
    Intent::SaveProduct(ProductTerms {
        id,
        new,
        item: item.into(),
        brand: String::new(),
        buy: rs(buy),
        sell: rs(sell),
        reorder: None,
        reviewed: was.map(|(b, s)| (rs(b), rs(s))),
        pack: None,
        label: None,
        tax: None,
        costs: None,
    })
}

pub fn product_pack(id: u64, new: bool, item: &str, sell: i64, pack: u32) -> Intent {
    let Intent::SaveProduct(terms) = product(id, new, item, 3_000, sell, None) else {
        unreachable!("product() saves a product")
    };
    Intent::SaveProduct(ProductTerms {
        pack: std::num::NonZeroU32::new(pack),
        ..terms
    })
}

/// `(item, product, ordered, rate)` lines.
pub fn purchase(supplier: &str, date: &str, lines: &[(&str, Option<u64>, u32, i64)]) -> Intent {
    let lines: Vec<_> = (lines.iter())
        .map(|(item, product, ordered, rate)| (*item, *product, (*ordered).into(), *rate))
        .collect();
    part_purchase(supplier, date, &lines)
}

/// [`purchase`] in part quantities.
pub fn part_purchase(
    supplier: &str,
    date: &str,
    lines: &[(&str, Option<u64>, Quantity, i64)],
) -> Intent {
    Intent::SavePurchaseOrder(PurchaseOrderTerms {
        supplier: Some((None, supplier.into())),
        date: Some(day(date)),
        note: String::new(),
        lines: lines
            .iter()
            .map(|(item, product, ordered, rate)| PurchaseLineTerms {
                item: (*item).into(),
                product: *product,
                ordered: *ordered,
                rate: rs(*rate),
            })
            .collect(),
    })
}

/// The PO's remaining quantities as the core shows them.
pub fn remaining(core: &ProjectionSnapshot, po: u64) -> Vec<Quantity> {
    core.owner
        .as_ref()
        .unwrap()
        .purchase_orders
        .iter()
        .find(|o| o.id == po)
        .map(|o| o.lines.iter().map(|l| l.remaining).collect())
        .unwrap_or_default()
}

pub fn receive(
    core: &ProjectionSnapshot,
    po: u64,
    date: Option<&str>,
    today: &str,
    lines: &[(u32, i64)],
) -> Intent {
    let lines: Vec<_> = lines.iter().map(|(q, r)| ((*q).into(), *r)).collect();
    part_receive(core, po, date, today, &lines)
}

/// [`receive`] in part quantities.
pub fn part_receive(
    core: &ProjectionSnapshot,
    po: u64,
    date: Option<&str>,
    today: &str,
    lines: &[(Quantity, i64)],
) -> Intent {
    Intent::ReceivePurchaseOrder {
        po,
        date: date.map(day),
        today: day(today),
        lines: lines.iter().map(|(q, r)| (*q, rs(*r))).collect(),
        remaining: remaining(core, po),
    }
}

pub fn crate_terms(
    id: Option<u64>,
    name: &str,
    price: i64,
    components: &[(u64, u32, bool)],
) -> Intent {
    Intent::SaveCrate(CrateTerms {
        id,
        name: name.into(),
        price: rs(price),
        components: counted(components),
    })
}

/// Components as the terms carry them.
pub fn counted(components: &[(u64, u32, bool)]) -> Vec<Component> {
    components
        .iter()
        .map(|(product, quantity, piece)| (*product, (*quantity).into(), *piece))
        .collect()
}

/// `crates` of template `template` (with its rate and components as reviewed) for `to`.
pub fn crate_sale(
    draft: u64,
    template: u64,
    crates: u32,
    to: (&str, &str),
    paid: i64,
    rate: i64,
    components: &[(u64, u32, bool)],
) -> Intent {
    Intent::SellCrate(alm_sync::CrateSale {
        draft: alm_core::DraftId::new(draft),
        template,
        quantity: crates.into(),
        customer: (to.0.into(), to.1.into()),
        date: "2025-02-07".parse().unwrap(),
        paid: rs(paid),
        rate: rs(rate),
        components: counted(components),
        mode: alm_core::confirmation::PaymentMode::Cash,
        note: String::new(),
    })
}

pub fn on_hand(core: &ProjectionSnapshot, product: u64) -> i64 {
    core.stock
        .iter()
        .find(|s| s.product == product)
        .map_or(0, |s| s.on_hand)
}

pub fn count(
    core: &ProjectionSnapshot,
    product: u64,
    counted: i64,
    fridge: Option<u32>,
    date: &str,
) -> Intent {
    Intent::CountStock {
        product,
        counted,
        fridge,
        date: day(date),
        reason: Some("count".into()),
        note: None,
        on_hand: on_hand(core, product),
        loose: (counted != on_hand(core, product)).then_some(0),
        on_hand_pieces: core
            .owner
            .as_ref()
            .and_then(|o| o.book.products.iter().find(|p| p.id == product))
            .map(|p| p.piece_qty),
        pack: core
            .owner
            .as_ref()
            .and_then(|o| o.book.products.iter().find(|p| p.id == product))
            .map(|p| p.pack_size),
    }
}
