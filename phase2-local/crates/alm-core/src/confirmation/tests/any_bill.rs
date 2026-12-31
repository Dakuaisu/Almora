//! Cancel, restore and edit any posted bill: lot-exact stock, frozen costs and the ledgers.
use std::collections::BTreeMap;

use super::*;
use crate::{CrateComponent, CrateRow, DraftCustomerId, ProvisionalDraft, Quantity, SaleUnit};

const K: i128 = 27_720;

fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn qty(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn named(id: &str) -> DraftCustomer {
    DraftCustomer::Selected {
        id: DraftCustomerId::new(id.into()),
        name: format!("Synthetic {id}"),
    }
}

fn shop() -> ConfirmationFixture {
    let mut f = ConfirmationFixture::with_ordered_lots(
        ProductId::new(1),
        &[(2, rs(40)), (3, rs(60))],
        rs(125),
    )
    .unwrap();
    f.add_product(ProductId::new(2), 0, rs(90)).unwrap();
    f.catalog
        .seed_lots(ProductId::new(2), &[(4, rs(30)), (4, rs(50))])
        .unwrap();
    for id in ["a", "b"] {
        f.register_customer(Role::Owner, &DraftCustomerId::new(id.into()))
            .unwrap();
    }
    f
}

fn post(f: &mut ConfirmationFixture, id: u64, lines: &[(u64, u32)], paid: i64) -> Receipt {
    post_for(f, id, "a", lines, paid).unwrap()
}

fn post_for(
    f: &mut ConfirmationFixture,
    id: u64,
    customer: &str,
    lines: &[(u64, u32)],
    paid: i64,
) -> Result<Receipt, ConfirmationError> {
    let lines = lines
        .iter()
        .map(|&(product, n)| DraftLine::new(ProductId::new(product), qty(n)))
        .collect();
    let directory = owner_billing::BillingDirectory {
        customers: ["a", "b"]
            .into_iter()
            .map(|id| owner_billing::DirectoryCustomer {
                id: id.into(),
                name: format!("Synthetic {id}"),
                mobile: String::new(),
                addr1: String::new(),
                addr2: String::new(),
                gstin: String::new(),
            })
            .collect(),
        products: Vec::new(),
    };
    owner_billing::post_saved_sale(
        f,
        &directory,
        Role::Owner,
        &ProvisionalDraft::new(DraftId::new(id), lines)
            .with_customer(named(customer))
            .with_bill_date(test_bill_date()),
        owner_billing::SaleTerms {
            date: "2024-02-29",
            paid: &rs(paid).to_rupee_text(),
            mode: PaymentMode::Cash,
        },
    )
    .map_err(|error| match error {
        owner_billing::OwnerBillingError::Confirmation(error) => error,
        _ => ConfirmationError::InvalidDraft,
    })
}

fn book(f: &ConfirmationFixture) -> crate::projection::book::OwnerBook {
    f.owner_book(Role::Owner, &manual_cashbook::ManualCashBook::default())
        .unwrap()
}

/// Per product: every piece in its lots or held by an active bill, the K-scaled value of the
/// pieces of known cost (each valued at its lot's cost) and the pieces of unknown cost.
fn holdings(f: &ConfirmationFixture) -> BTreeMap<u64, (u64, i128, u64)> {
    let book = book(f);
    let mut out = BTreeMap::<u64, (u64, i128, u64)>::new();
    let lots: BTreeMap<u64, &[crate::projection::book::BookLot]> = book
        .products
        .iter()
        .map(|p| (p.id, p.lots.as_slice()))
        .collect();
    let mut add = |product: u64, lot: &crate::projection::book::BookLot, pieces: u32| {
        let entry = out.entry(product).or_default();
        entry.0 += u64::from(pieces);
        match lot.unit_cost {
            Some(unit) => {
                entry.1 += i128::from(unit.minor_units()) * i128::from(pieces) * K
                    / i128::from(lot.pack_size);
            }
            None => entry.2 += u64::from(pieces),
        }
    };
    for (&product, lots) in &lots {
        for lot in *lots {
            add(product, lot, lot.piece_qty);
        }
    }
    for sale in book.sales.iter().filter(|s| !s.cancelled) {
        for a in &sale.allocations {
            let lot = &lots[&a.product][usize::try_from(a.lot).unwrap()];
            add(a.product, lot, a.piece_qty);
        }
    }
    out
}

/// Stock is its lots less what active bills and counts are short (DEC-041), and nothing is
/// short while a lot holds pieces; each bill holds exactly its lines' pieces; the ledgers and
/// every balance are the active bills'.
fn consistent(f: &ConfirmationFixture) {
    let book = book(f);
    for p in &book.products {
        let lots = p.lots.iter().map(|l| i64::from(l.piece_qty)).sum::<i64>();
        let short = book
            .sales
            .iter()
            .filter(|s| !s.cancelled)
            .flat_map(|s| &s.shorts)
            .filter(|s| s.product == p.id)
            .map(|s| i64::from(s.piece_qty))
            .sum::<i64>()
            + i64::from(p.count_short);
        assert_eq!(p.piece_qty, lots - short, "stock: product {}", p.id);
        assert!(
            lots == 0 || short == 0,
            "short beside lots: product {}",
            p.id
        );
    }
    let (mut ledger, mut received) = (0, 0);
    let mut dues = BTreeMap::<String, i64>::new();
    for sale in &book.sales {
        let mut held = BTreeMap::<u64, u32>::new();
        for a in &sale.allocations {
            *held.entry(a.line).or_default() += a.piece_qty;
        }
        for s in &sale.shorts {
            *held.entry(s.line).or_default() += s.piece_qty;
        }
        let packs: BTreeMap<u64, u32> = sale
            .allocations
            .iter()
            .map(|a| (a.line, a.pack_size))
            .chain(sale.shorts.iter().map(|s| (s.line, s.pack_size)))
            .collect();
        let mut demands = Vec::new();
        for line in &sale.lines {
            demands.push((Quantity::ONE, line.quantity, line.piece));
        }
        for row in &sale.crate_rows {
            for &(_, each, piece) in &row.components {
                demands.push((row.quantity, each, piece));
            }
        }
        for (index, (crates, each, piece)) in demands.into_iter().enumerate() {
            let line = u64::try_from(index).unwrap();
            let size = if piece { 1 } else { packs[&line] };
            let pieces = crates.crate_pieces(each, qty(size)).unwrap();
            assert_eq!(
                held.get(&line).copied(),
                Some(u32::try_from(pieces).unwrap()),
                "bill lines are held"
            );
        }
        if sale.cancelled {
            continue;
        }
        ledger += sale.total.minor_units();
        received += sale.received.map_or(0, Money::minor_units);
        if let (crate::projection::book::BookCustomerRef::Selected { id, .. }, Some(due)) =
            (&sale.customer, sale.due)
        {
            *dues.entry(id.clone()).or_default() += due.minor_units();
        }
    }
    assert_eq!(f.ledger().minor_units(), ledger, "ledger");
    assert_eq!(f.received_ledger().minor_units(), received, "received");
    for (customer, due) in dues {
        assert_eq!(f.customer_due(&customer).minor_units(), due, "{customer}");
    }
}

fn lots(f: &ConfirmationFixture, product: u64) -> Vec<u32> {
    f.catalog.lot_snapshot(ProductId::new(product))
}

#[test]
fn an_unpaid_bill_is_cancelled_with_its_reason_and_restored() {
    let mut f = shop();
    post(&mut f, 1, &[(1, 3)], 0);
    let before = holdings(&f);
    assert_eq!((f.ledger(), f.customer_due("a")), (rs(375), rs(375)));
    f.cancel_sale_with_reason(Role::Manager, DraftId::new(1), Some("  order returned "))
        .unwrap();
    assert_eq!(f.cancel_reason(DraftId::new(1)), Some("order returned"));
    assert_eq!((f.ledger(), f.customer_due("a")), (rs(0), rs(0)));
    assert_eq!(lots(&f, 1), vec![2, 3]);
    assert_eq!(holdings(&f), before);
    let book = book(&f);
    assert_eq!(
        book.sales[0].cancel_reason.as_deref(),
        Some("order returned")
    );
    let json = crate::projection::book::to_json(&book);
    assert_eq!(json["sales"][0]["cancel_reason"], "order returned");
    assert_eq!(crate::projection::book::from_json(&json).unwrap(), book);
    let (rebuilt, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
    assert_eq!(
        rebuilt.cancel_reason(DraftId::new(1)),
        Some("order returned")
    );
    let shown = f
        .projection(
            Role::Owner,
            &owner_billing::BillingDirectory::default(),
            &manual_cashbook::ManualCashBook::default(),
        )
        .unwrap();
    assert_eq!(
        shown.sales[0].cancel_reason.as_deref(),
        Some("order returned")
    );
    // A second cancel is a no-op and keeps the Reason; only the Owner restores.
    f.cancel_sale_with_reason(Role::Owner, DraftId::new(1), Some("other"))
        .unwrap();
    assert_eq!(f.cancel_reason(DraftId::new(1)), Some("order returned"));
    assert_eq!(
        f.undo_cancel_sale(Role::Manager, DraftId::new(1)),
        Err(ConfirmationError::AccessDenied)
    );
    f.undo_cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    assert_eq!(f.cancel_reason(DraftId::new(1)), None);
    assert_eq!((f.ledger(), f.customer_due("a")), (rs(375), rs(375)));
    assert_eq!(lots(&f, 1), vec![0, 2]);
    assert!(
        crate::projection::book::to_json(&self::book(&f))["sales"][0]
            .get("cancel_reason")
            .is_none()
    );
    // A blank Reason is no Reason.
    f.cancel_sale_with_reason(Role::Owner, DraftId::new(1), Some("   "))
        .unwrap();
    assert_eq!(f.cancel_reason(DraftId::new(1)), None);
    consistent(&f);
}

#[test]
fn an_old_bill_is_cancelled_after_later_sales_a_receipt_and_a_count() {
    let mut f = shop();
    post(&mut f, 1, &[(1, 3), (2, 5)], 100);
    assert_eq!((lots(&f, 1), lots(&f, 2)), (vec![0, 2], vec![0, 3]));
    post(&mut f, 2, &[(1, 1), (2, 2)], 0);
    f.catalog
        .receive_lot(
            ProductId::new(1),
            test_bill_date().unwrap(),
            4.into(),
            rs(80),
            crate::confirmation::LotSource::Count,
        )
        .unwrap();
    f.submit_physical_count(
        Role::Owner,
        PhysicalCountInput {
            product: ProductId::new(2),
            counted: "0",
            loose: None,
            on_hand_pieces: None,
            pack: None,
            fridge: None,
            date: test_bill_date().unwrap(),
            reason: None,
            note: None,
        },
    )
    .unwrap();
    assert_eq!((lots(&f, 1), lots(&f, 2)), (vec![0, 1, 4], vec![0, 0]));
    let before = holdings(&f);
    f.cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    // Each piece back in the lot it came from: two from the first lot of Lime, one from the
    // second; Soda's four from its first lot and one from its second, counted out since.
    assert_eq!((lots(&f, 1), lots(&f, 2)), (vec![2, 2, 4], vec![4, 1]));
    assert_eq!(holdings(&f), before);
    assert_eq!(f.customer_due("a"), rs(125 + 180));
    consistent(&f);
}

#[test]
fn a_restore_after_its_lots_sold_takes_the_rest_oldest_first_and_keeps_its_cost() {
    let mut f = shop();
    post(&mut f, 1, &[(1, 3)], 100);
    let cost = f.catalog.allocated_cost(DraftId::new(1));
    assert_eq!(cost, Some(Some(140)));
    f.cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    post(&mut f, 2, &[(1, 4)], 0);
    f.catalog
        .receive_lot(
            ProductId::new(1),
            test_bill_date().unwrap(),
            5.into(),
            rs(80),
            crate::confirmation::LotSource::Count,
        )
        .unwrap();
    assert_eq!(lots(&f, 1), vec![0, 1, 5]);
    let before = holdings(&f);
    f.undo_cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    assert_eq!(lots(&f, 1), vec![0, 0, 3]);
    assert_eq!(holdings(&f), before);
    assert_eq!(f.catalog.allocated_cost(DraftId::new(1)), cost);
    assert_eq!(
        f.gross_profit(Role::Owner, DraftId::new(1)),
        Ok(Some(rs(235)))
    );
    let sale = book(&f)
        .sales
        .into_iter()
        .find(|s| s.draft == DraftId::new(1))
        .unwrap();
    let held: Vec<_> = sale
        .allocations
        .iter()
        .map(|a| (a.lot, a.piece_qty, a.cost.map(Money::minor_units)))
        .collect();
    assert_eq!(held, vec![(1, 1, Some(60)), (2, 2, Some(160))]);
    assert_eq!(sale.cost, Some(rs(140)));
    assert_eq!(sale.line_units, vec![(0, Some(rs(47)))]);
    consistent(&f);
}

#[test]
fn a_restore_after_its_stock_sold_takes_what_is_left_and_the_rest_short() {
    let mut f = shop();
    post(&mut f, 1, &[(1, 3), (2, 1)], 0);
    let cost = f.catalog.allocated_cost(DraftId::new(1));
    f.cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    post(&mut f, 2, &[(1, 4)], 0);
    let held = holdings(&f);
    f.undo_cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    assert_eq!(f.product_stock_pieces(ProductId::new(1)), Some(-2));
    assert_eq!(f.product_stock_pieces(ProductId::new(2)), Some(7));
    assert_eq!(lots(&f, 1), vec![0, 0]);
    assert_eq!(f.catalog.allocated_cost(DraftId::new(1)), cost);
    assert_eq!(holdings(&f), held);
    consistent(&f);
}

#[test]
fn walk_in_crate_mixed_and_piece_bills_cancel_and_restore() {
    let mut f = shop();
    f.register_draft(
        ProvisionalDraft::new(
            DraftId::new(1),
            vec![DraftLine::new(ProductId::new(1), qty(1))],
        )
        .with_customer(DraftCustomer::Typed(WALK_IN.into()))
        .with_bill_date(test_bill_date()),
    )
    .unwrap();
    let review = f.review_walk_in_cash(Role::Owner, DraftId::new(1)).unwrap();
    f.confirm(Role::Owner, RequestId::new(1), &review).unwrap();
    let mut mixed = ProvisionalDraft::new(
        DraftId::new(2),
        vec![DraftLine::new(ProductId::new(1), qty(1))],
    )
    .with_customer(named("a"))
    .with_bill_date(test_bill_date());
    mixed.add_crate_row(
        CrateRow::new(
            qty(2),
            vec![CrateComponent::new(
                ProductId::new(2),
                qty(2),
                SaleUnit::Case,
            )],
        )
        .with_price("Party crate".into(), rs(300)),
    );
    f.register_draft(mixed).unwrap();
    let review = f.review_named(Role::Owner, DraftId::new(2), rs(0)).unwrap();
    f.confirm(Role::Owner, RequestId::new(2), &review).unwrap();
    let before = holdings(&f);
    for id in [1, 2] {
        f.cancel_sale(Role::Manager, DraftId::new(id)).unwrap();
        assert_eq!(holdings(&f), before);
        consistent(&f);
    }
    assert_eq!((f.ledger(), f.received_ledger()), (rs(0), rs(0)));
    for id in [2, 1] {
        f.undo_cancel_sale(Role::Owner, DraftId::new(id)).unwrap();
        assert_eq!(holdings(&f), before);
        consistent(&f);
    }
}

fn edit_of(f: &ConfirmationFixture, id: u64) -> BillEdit {
    let (review, receipt) = f.current_sale(Role::Owner, DraftId::new(id)).unwrap();
    let draft = review.draft();
    BillEdit {
        revision: f.sale_revision(Role::Owner, DraftId::new(id)).unwrap(),
        customer: draft.customer().clone(),
        date: draft.bill_date().unwrap(),
        mode: review.mode(),
        paid: receipt.received.unwrap(),
        loading_rate: review.loading_rate(),
        lines: draft
            .lines()
            .iter()
            .zip(review.unit_prices())
            .enumerate()
            .map(|(index, (line, price))| EditedLine {
                keep: Some(index),
                line: *line,
                price: *price,
            })
            .collect(),
        crates: draft
            .crate_rows()
            .iter()
            .enumerate()
            .map(|(index, row)| EditedCrate {
                keep: Some(index),
                row: row.clone(),
            })
            .collect(),
        note: None,
    }
}

#[test]
fn an_edit_changes_lines_customer_date_mode_and_payment_and_keeps_the_bill() {
    let mut f = shop();
    post(&mut f, 1, &[(1, 2), (2, 3)], 100);
    post(&mut f, 2, &[(1, 1)], 0);
    let cost = f.catalog.allocated_cost(DraftId::new(1));
    assert_eq!(cost, Some(Some(80 + 90)));
    let before = holdings(&f);
    let mut edit = edit_of(&f, 1);
    // Keep Lime at a typed rate and one more; drop Soda; add a Soda line at today's price.
    edit.lines[0].line = DraftLine::new(ProductId::new(1), qty(3));
    edit.lines[0].price = rs(110);
    edit.lines.remove(1);
    edit.lines.push(EditedLine {
        keep: None,
        line: DraftLine::new(ProductId::new(2), qty(2)),
        price: rs(90),
    });
    edit.customer = named("b");
    edit.date = BillDate::new(2024, 3, 1).unwrap();
    edit.mode = PaymentMode::Online;
    edit.paid = rs(500);
    edit.loading_rate = rs(5);
    let amounts = f
        .bill_edit_amounts(Role::Manager, DraftId::new(1), &edit)
        .unwrap();
    assert_eq!(amounts.lines, vec![rs(330), rs(180)]);
    assert_eq!((amounts.loading, amounts.total), (rs(25), rs(535)));
    let receipt = f.edit_bill(Role::Manager, DraftId::new(1), &edit).unwrap();
    assert_eq!(
        (
            receipt.invoice,
            receipt.total,
            receipt.received,
            receipt.due
        ),
        (1, rs(535), Some(rs(500)), Some(rs(35)))
    );
    assert_eq!(holdings(&f), before);
    // Lime's third packet comes from the oldest lot left; the dropped Soda went back first, so
    // the new Soda line takes from Soda's first lot at its cost.
    assert_eq!((lots(&f, 1), lots(&f, 2)), (vec![0, 1], vec![2, 4]));
    let (review, _) = f.current_sale(Role::Owner, DraftId::new(1)).unwrap();
    assert_eq!(review.draft().customer(), &named("b"));
    assert_eq!(review.mode(), PaymentMode::Online);
    assert_eq!(
        review.draft().bill_date(),
        Some(BillDate::new(2024, 3, 1).unwrap())
    );
    // The kept line keeps its frozen unit cost (40 each); the new line costs 2 × 30.
    assert_eq!(
        f.catalog.allocated_cost(DraftId::new(1)),
        Some(Some(120 + 60))
    );
    assert_eq!(
        (f.customer_due("a"), f.customer_due("b")),
        (rs(125), rs(35))
    );
    assert_eq!(f.sale_revision(Role::Owner, DraftId::new(1)), Ok(1));
    assert_eq!(f.first_posts[0].0, DraftId::new(1));
    consistent(&f);
    // An edit from the copy before is stale and changes nothing.
    let stale = edit_of(&f, 1);
    let mut old = stale.clone();
    old.revision = 0;
    let unchanged = f.clone();
    assert_eq!(
        f.edit_bill(Role::Owner, DraftId::new(1), &old),
        Err(ConfirmationError::StaleReview)
    );
    assert_eq!(f, unchanged);
    f.edit_bill(Role::Owner, DraftId::new(1), &stale).unwrap();
    consistent(&f);
}

#[test]
fn an_edit_refuses_walk_ins_unlisted_customers_and_cancelled_bills_but_not_short_stock() {
    let mut f = shop();
    post(&mut f, 1, &[(1, 2)], 0);
    let edit = edit_of(&f, 1);
    let unchanged = f.clone();
    let mut walk_in = edit.clone();
    walk_in.customer = DraftCustomer::Typed(WALK_IN.into());
    let mut more = edit.clone();
    more.lines[0].line = DraftLine::new(ProductId::new(1), qty(9));
    let mut beyond = f.clone();
    beyond
        .edit_bill(Role::Owner, DraftId::new(1), &more)
        .unwrap();
    assert_eq!(beyond.product_stock_pieces(ProductId::new(1)), Some(-4));
    consistent(&beyond);
    let mut stale_price = edit.clone();
    stale_price.lines.push(EditedLine {
        keep: None,
        line: DraftLine::new(ProductId::new(2), qty(1)),
        price: rs(89),
    });
    let mut changed_unit = edit.clone();
    changed_unit.lines[0].line = changed_unit.lines[0].line.with_unit(SaleUnit::Piece);
    for (bad, error) in [
        (walk_in, ConfirmationError::InvalidDraft),
        (stale_price, ConfirmationError::StaleReview),
        (changed_unit, ConfirmationError::InvalidDraft),
    ] {
        assert_eq!(f.edit_bill(Role::Owner, DraftId::new(1), &bad), Err(error));
        assert_eq!(f, unchanged);
    }
    f.cancel_sale(Role::Owner, DraftId::new(1)).unwrap();
    let edit = edit_of(&f, 1);
    let cancelled = f.clone();
    assert_eq!(
        f.edit_bill(Role::Owner, DraftId::new(1), &edit),
        Err(ConfirmationError::InvalidDraft)
    );
    assert_eq!(f, cancelled);
}

/// A seeded sequence of sales, cancels, restores, edits, receipts and counts, below zero and
/// above: every refused step changes nothing, and every other leaves pieces, lot values and the
/// ledgers consistent.
#[test]
fn a_randomised_sequence_conserves_lots_value_and_ledgers() {
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut f = shop();
    let mut posted = Vec::new();
    let mut done = BTreeMap::<&str, usize>::new();
    for step in 0..400_u64 {
        let before = f.clone();
        let held = holdings(&f);
        let mut moved = None;
        let kind = next(6);
        let result = match kind {
            0 | 1 => {
                let id = 100 + step;
                let lines: Vec<_> = (0..=next(2))
                    .map(|_| (1 + next(2), 1 + u32::try_from(next(3)).unwrap()))
                    .collect();
                let customer = if next(2) == 0 { "a" } else { "b" };
                let paid = i64::try_from(next(700)).unwrap();
                post_for(&mut f, id, customer, &lines, paid).map(|_| {
                    posted.push(id);
                })
            }
            2 if !posted.is_empty() => {
                let id = DraftId::new(posted[usize::try_from(next(posted.len() as u64)).unwrap()]);
                moved = Some(id);
                f.cancel_sale_with_reason(Role::Manager, id, Some("test"))
            }
            3 if !posted.is_empty() => {
                let id = DraftId::new(posted[usize::try_from(next(posted.len() as u64)).unwrap()]);
                moved = Some(id);
                f.undo_cancel_sale(Role::Owner, id)
            }
            4 if !posted.is_empty() => {
                let id = posted[usize::try_from(next(posted.len() as u64)).unwrap()];
                let mut edit = edit_of(&f, id);
                if next(2) == 0 && edit.lines.len() > 1 {
                    edit.lines
                        .remove(usize::try_from(next(edit.lines.len() as u64)).unwrap());
                }
                for line in &mut edit.lines {
                    if next(3) == 0 {
                        line.line = DraftLine::new(
                            line.line.product_id(),
                            qty(1 + u32::try_from(next(3)).unwrap()),
                        );
                    }
                }
                if next(2) == 0 {
                    let product = ProductId::new(1 + next(2));
                    let price = f.catalog.sell_rate(product).unwrap();
                    edit.lines.push(EditedLine {
                        keep: None,
                        line: DraftLine::new(product, qty(1 + u32::try_from(next(2)).unwrap())),
                        price,
                    });
                }
                edit.customer = named(if next(2) == 0 { "a" } else { "b" });
                edit.paid = rs(i64::try_from(next(900)).unwrap());
                f.edit_bill(Role::Manager, DraftId::new(id), &edit)
                    .map(drop)
            }
            5 => {
                let product = ProductId::new(1 + next(2));
                if next(2) == 0 {
                    f.catalog
                        .receive_lot(
                            product,
                            BillDate::new(2024, 3, 1 + u8::try_from(next(20)).unwrap()).unwrap(),
                            // DEC-041: sales never fail now, so receipts keep up with them.
                            (1 + u32::try_from(next(40)).unwrap()).into(),
                            rs(10 + i64::try_from(next(90)).unwrap()),
                            crate::confirmation::LotSource::Count,
                        )
                        .unwrap();
                } else {
                    let counted = next(6).to_string();
                    f.submit_physical_count(
                        Role::Owner,
                        PhysicalCountInput {
                            product,
                            counted: &counted,
                            loose: None,
                            on_hand_pieces: None,
                            pack: None,
                            fridge: None,
                            date: test_bill_date().unwrap(),
                            reason: None,
                            note: None,
                        },
                    )
                    .unwrap();
                }
                let open = |f: &ConfirmationFixture| {
                    f.catalog
                        .short_snapshot()
                        .iter()
                        .filter(|short| short.5)
                        .map(|short| u64::from(short.3))
                        .sum::<u64>()
                };
                if open(&f) < open(&before) {
                    *done.entry("cover a shortage").or_default() += 1;
                }
                consistent(&f);
                continue;
            }
            _ => continue,
        };
        match result {
            Ok(()) => assert_eq!(holdings(&f), held, "step {step}"),
            Err(_) => assert_eq!(f, before, "step {step}: a refusal changes nothing"),
        }
        if let Some(id) = moved {
            assert_eq!(
                f.catalog.allocated_cost(id),
                before.catalog.allocated_cost(id),
                "step {step}: cancel and restore keep the frozen cost"
            );
        }
        if f != before {
            let label = match kind {
                3 if f.catalog.allocation_snapshot() != before.catalog.allocation_snapshot() => {
                    "restore from other lots"
                }
                0 | 1 if f.catalog.short_snapshot() != before.catalog.short_snapshot() => {
                    "post beyond stock"
                }
                0 | 1 => "post",
                2 => "cancel",
                3 => "restore",
                _ => "edit",
            };
            *done.entry(label).or_default() += 1;
        }
        consistent(&f);
    }
    for label in [
        "post",
        "post beyond stock",
        "cancel",
        "restore",
        "restore from other lots",
        "edit",
        "cover a shortage",
    ] {
        assert!(
            done.get(label).copied().unwrap_or(0) >= 3,
            "{label}: {done:?}"
        );
    }
}
