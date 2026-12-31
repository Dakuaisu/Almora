#![forbid(unsafe_code)]

use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::{CashBookAmounts, ManualCashBookDraft};
use alm_core::confirmation::{
    CrateTemplateId, GstBillDraft, GstBillId, GstBillLineInput, GstBillNumber, GstUnit,
    PurchaseBusiness,
};
use alm_core::synthetic_read_model::{
    ArchivedPurchaseOrder, BusinessProfile, PurchaseCapture, ReadModel,
};
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProvisionalDraft, Role,
};
use alm_sync::shop_day::{self, CUSTOMER, ITEM, LOADING, NAME, PRODUCT, SELL, SUPPLIER};
use alm_sync::{Intent, LocalAuthority, Outcome, RequestId, SaleIntent, SalesAuthority};

fn money(n: i64) -> Money {
    Money::from_minor_units(n)
}
fn day() -> BillDate {
    shop_day::day().unwrap()
}
fn n(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn submit(a: &mut LocalAuthority, role: Role, id: &str, intent: Intent) -> Outcome {
    let result = a.submit(role, &RequestId::new(id).unwrap(), &intent);
    println!("{id}: {result:?}");
    result.unwrap()
}

fn sale(a: &LocalAuthority, id: u64, paid: i64, loose: Option<CrateTemplateId>) -> Intent {
    let mut draft = ProvisionalDraft::new(DraftId::new(id), vec![DraftLine::new(PRODUCT, n(1))])
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new(CUSTOMER.into()),
            name: NAME.into(),
        })
        .with_bill_date(Some(day()))
        .with_loading_rate(LOADING);
    if let Some(template) = loose {
        a.load_crate_template(Role::Manager, template, n(1), &mut draft)
            .unwrap();
    }
    Intent::PostSale(SaleIntent {
        draft,
        date: day(),
        paid: money(paid),
        prices: vec![SELL],
        mode: alm_core::confirmation::PaymentMode::Cash,
    })
}

fn snapshot(a: &LocalAuthority, label: &str) -> alm_core::projection::ProjectionSnapshot {
    let owner = a.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    let product = &owner.owner.as_ref().unwrap().book.products[0];
    let lots: Vec<_> = product.lots.iter().map(|lot| lot.piece_qty).collect();
    println!(
        "{label}: pieces={} lot_pieces={lots:?} stock_value={:?} balance={:?} sales={} receipts={} cash_days={}",
        product.piece_qty,
        owner.owner.as_ref().unwrap().stock_value,
        owner.customers[0].balance,
        owner.sales.len(),
        owner.receipts.len(),
        owner.cash_days.len()
    );
    owner
}

fn check<T: std::fmt::Debug + PartialEq>(
    errors: &mut Vec<String>,
    label: &str,
    actual: T,
    expected: T,
) {
    if actual != expected {
        errors.push(format!("{label}: actual={actual:?}, expected={expected:?}"));
    }
}

fn main() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("alm-shop-day-{}-{nonce}", std::process::id()));
    std::fs::create_dir(&dir).expect("create a new rehearsal directory; never reuse existing data");
    let path = dir.join("journal.txt");
    let seed = shop_day::opening().unwrap();
    let mut a = LocalAuthority::open(&path, seed.shop, seed.directory)
        .unwrap()
        .with_clock(shop_day::clock);
    a.set_role_caller(Role::Owner, "day-device", "day-owner");
    a.set_role_caller(Role::Manager, "day-device", "day-manager");
    let mut errors = Vec::new();
    let opening = snapshot(&a, "opening");
    check(
        &mut errors,
        "opening balance",
        opening.customers[0].balance,
        money(0),
    );
    let po = u64::try_from(seed.order.index()).unwrap();
    submit(
        &mut a,
        Role::Manager,
        "manager-receive",
        Intent::ReceiveGoods {
            po,
            date: Some(day()),
            today: day(),
            lines: vec![3.into()],
            remaining: vec![3.into()],
        },
    );
    let received = snapshot(&a, "after receiving");
    check(
        &mut errors,
        "received pieces",
        received.owner.as_ref().unwrap().book.products[0].piece_qty,
        8,
    );
    check(
        &mut errors,
        "received FIFO value",
        received.owner.as_ref().unwrap().stock_value,
        Some(money(3000)),
    );
    check(
        &mut errors,
        "received PO receipt rate",
        received.owner.as_ref().unwrap().book.purchasing.orders[0].lines[0].receipts[0].rate,
        money(800),
    );
    let first_terms = sale(&a, 1, 0, Some(seed.loose));
    let first = submit(&mut a, Role::Manager, "sale-1", first_terms);
    let after_first = snapshot(&a, "after sale 1");
    let Outcome::Sale(first) = first else {
        panic!("sale 1 did not return a receipt")
    };
    check(&mut errors, "invoice 1 number", first.invoice, 1);
    check(&mut errors, "invoice 1 total", first.total, money(1924));
    check(
        &mut errors,
        "invoice 1 loading",
        money(first.total.minor_units() - 1200 - 500),
        money(224),
    );
    check(
        &mut errors,
        "invoice 1 cost",
        after_first.owner.as_ref().unwrap().book.sales[0].cost,
        Some(money(1000)),
    );
    check(
        &mut errors,
        "after invoice 1 pieces",
        after_first.owner.as_ref().unwrap().book.products[0].piece_qty,
        5,
    );
    submit(
        &mut a,
        Role::Manager,
        "receipt",
        Intent::RecordReceipt {
            customer: CUSTOMER.into(),
            date: day(),
            amount: money(700),
            online: false,
            note: String::new(),
        },
    );
    let after_receipt = snapshot(&a, "after receipt");
    check(
        &mut errors,
        "balance after receipt",
        after_receipt.customers[0].balance,
        money(1224),
    );
    let second_terms = sale(&a, 2, 1349, None);
    let second = submit(&mut a, Role::Manager, "sale-2", second_terms);
    let after_second = snapshot(&a, "before reversal");
    let before_cash = ManualCashBookDraft::new(Some(day()), amounts_for_cash(2049))
        .compare(a.fixture(), Role::Owner)
        .unwrap();
    println!("before reversal cash: {:?}", before_cash.system.cash);
    check(
        &mut errors,
        "before reversal cash",
        before_cash.system.cash,
        money(2049),
    );
    let Outcome::Sale(second) = second else {
        panic!("sale 2 did not return a receipt")
    };
    check(
        &mut errors,
        "invoice 2",
        (second.invoice, second.total),
        (2, money(1349)),
    );
    check(
        &mut errors,
        "before reversal pieces",
        after_second.owner.as_ref().unwrap().book.products[0].piece_qty,
        3,
    );
    check(
        &mut errors,
        "before reversal FIFO value",
        after_second.owner.as_ref().unwrap().stock_value,
        Some(money(1200)),
    );
    submit(
        &mut a,
        Role::Manager,
        "cancel-2",
        Intent::CancelSale {
            draft: DraftId::new(2),
            reason: None,
        },
    );
    let cancelled = snapshot(&a, "after reversal");
    check(
        &mut errors,
        "restored pieces",
        cancelled.owner.as_ref().unwrap().book.products[0].piece_qty,
        5,
    );
    let reversed_cash = ManualCashBookDraft::new(Some(day()), amounts_for_cash(700))
        .compare(a.fixture(), Role::Owner)
        .unwrap();
    println!("after reversal cash: {:?}", reversed_cash.system.cash);
    check(
        &mut errors,
        "cash after reversal",
        reversed_cash.system.cash,
        money(700),
    );
    let number = a
        .allocate_gst_number(Role::Owner, &alm_sync::gst_bill_key(1))
        .unwrap();
    let lines = [GstBillLineInput {
        item: ITEM,
        product: Some(PRODUCT),
        hsn: "",
        unit: GstUnit::Case,
        quantity: 2.into(),
        inclusive_rate: money(11800),
        gst_basis_points: 1800,
        packet_qty: 2,
    }];
    let draft = GstBillDraft {
        id: GstBillId(1),
        number: GstBillNumber(number),
        customer: NAME,
        date: Some(day()),
        cust_state_code: "09",
        pos_code: "09",
        now: 1_746_014_400_000,
        lines: &lines,
        ..GstBillDraft::default()
    };
    let mut gst_builder = shop_day::opening().unwrap().shop;
    let mut invoice = None;
    gst_builder
        .save_gst_bill(Role::Owner, &draft, &mut |bill| {
            invoice = Some(bill.clone())
        })
        .unwrap();
    let invoice = invoice.unwrap();
    submit(
        &mut a,
        Role::Owner,
        "gst-save",
        Intent::SaveGstBill {
            bill: invoice.record.to_record_text().unwrap(),
        },
    );
    let after_gst = snapshot(&a, "after standalone GST");
    check(
        &mut errors,
        "GST leaves stock unchanged",
        &after_gst.owner.as_ref().unwrap().book.products,
        &cancelled.owner.as_ref().unwrap().book.products,
    );
    check(
        &mut errors,
        "GST leaves ordinary sales unchanged",
        after_gst.sales.clone(),
        cancelled.sales.clone(),
    );
    check(
        &mut errors,
        "GST leaves receipts unchanged",
        after_gst.receipts.clone(),
        cancelled.receipts.clone(),
    );
    check(
        &mut errors,
        "GST leaves balance unchanged",
        after_gst.customers.clone(),
        cancelled.customers.clone(),
    );
    println!("standalone GST form: {:?}", invoice.totals);
    check(
        &mut errors,
        "GST totals",
        (
            invoice.totals.total,
            invoice.totals.taxable,
            invoice.totals.cgst,
            invoice.totals.sgst,
        ),
        (money(23600), money(20000), money(1800), money(1800)),
    );
    let amounts = CashBookAmounts {
        cash: money(700),
        ..CashBookAmounts::ZERO
    };
    submit(
        &mut a,
        Role::Manager,
        "day-close",
        Intent::SaveCashDay {
            id: None,
            date: day(),
            amounts,
            notes: None,
        },
    );
    let comparison = ManualCashBookDraft::new(Some(day()), amounts)
        .compare(a.fixture(), Role::Owner)
        .unwrap();
    println!(
        "day close: cash={:?} online={:?} differences_rupees=({}, {})",
        comparison.system.cash,
        comparison.system.online,
        comparison.cash_difference_rupees,
        comparison.online_difference_rupees
    );
    check(
        &mut errors,
        "cash difference rupees",
        comparison.cash_difference_rupees,
        0,
    );
    check(
        &mut errors,
        "close system cash",
        comparison.system.cash,
        money(700),
    );
    check(
        &mut errors,
        "close system online",
        comparison.system.online,
        money(0),
    );
    check(
        &mut errors,
        "online difference rupees",
        comparison.online_difference_rupees,
        0,
    );
    let manager_batch = a.pull(Role::Manager, None).unwrap();
    let owner_batch = a.pull(Role::Owner, None).unwrap();
    let manager = manager_batch.snapshot.as_ref().unwrap();
    let owner = owner_batch.snapshot.as_ref().unwrap();
    let manager_book = &manager.manager.as_ref().unwrap().book;
    let owner_book = &owner.owner.as_ref().unwrap().book;
    check(
        &mut errors,
        "manager operational pieces",
        manager_book.products[0].piece_qty,
        owner_book.products[0].piece_qty,
    );
    check(
        &mut errors,
        "manager operational sales",
        manager_book
            .sales
            .iter()
            .map(|s| (s.invoice, s.total, s.cancelled))
            .collect::<Vec<_>>(),
        owner_book
            .sales
            .iter()
            .map(|s| (s.invoice, s.total, s.cancelled))
            .collect::<Vec<_>>(),
    );
    check(
        &mut errors,
        "manager operational receipts",
        manager_book
            .receipts
            .iter()
            .map(|r| (r.amount, r.online))
            .collect::<Vec<_>>(),
        owner_book
            .receipts
            .iter()
            .map(|r| (r.amount, r.online))
            .collect::<Vec<_>>(),
    );
    check(
        &mut errors,
        "manager operational balances",
        manager.customers.clone(),
        owner.customers.clone(),
    );
    let manager_json = alm_sync::wire::encode_batch(&manager_batch);
    let owner_json = alm_sync::wire::encode_batch(&owner_batch);
    let manager_wire = manager_json.to_string();
    let owner_wire = owner_json.to_string();
    let manager_line = manager_json.pointer("/rows/manager/book/purchasing/orders/0/lines/0");
    let owner_line = owner_json.pointer("/rows/owner/book/purchasing/orders/0/lines/0");
    check(
        &mut errors,
        "manager PO line exists",
        manager_line.is_some(),
        true,
    );
    check(
        &mut errors,
        "manager PO rate absent",
        manager_line.and_then(|line| line.get("rate")),
        None,
    );
    check(
        &mut errors,
        "manager receipt rate null",
        manager_line.and_then(|line| line.pointer("/receipts/0/2")),
        Some(&serde_json::Value::Null),
    );
    check(
        &mut errors,
        "owner PO rate visible",
        owner_line
            .and_then(|line| line.get("rate"))
            .and_then(serde_json::Value::as_i64),
        Some(800),
    );
    check(
        &mut errors,
        "owner receipt rate visible",
        owner_line
            .and_then(|line| line.pointer("/receipts/0/2"))
            .and_then(serde_json::Value::as_i64),
        Some(800),
    );
    println!(
        "role projection: manager operational rows compared; PO and receipt rate visibility checked against owner"
    );
    for word in [
        "\"buy\"",
        "\"cost\"",
        "\"lots\"",
        "\"allocations\"",
        "\"margin\"",
        "\"profit\"",
    ] {
        check(
            &mut errors,
            &format!("manager excludes {word}"),
            manager_wire.contains(word),
            false,
        );
    }
    for word in [
        "\"buy\"",
        "\"cost\"",
        "\"lots\"",
        "\"allocations\"",
        "\"margin\"",
    ] {
        check(
            &mut errors,
            &format!("owner contains {word}"),
            owner_wire.contains(word),
            true,
        );
    }
    drop(a);
    let seed = shop_day::opening().unwrap();
    let a = LocalAuthority::open(&path, seed.shop, seed.directory)
        .unwrap()
        .with_clock(shop_day::clock);
    let closed = snapshot(&a, "owner reopened day close");
    let book = &closed.owner.as_ref().unwrap().book;
    check(
        &mut errors,
        "reopened lot A pieces",
        book.products[0].lots.first().map(|lot| lot.piece_qty),
        Some(0),
    );
    check(
        &mut errors,
        "reopened lot B pieces",
        book.products[0].lots.get(1).map(|lot| lot.piece_qty),
        Some(5),
    );
    check(&mut errors, "closing pieces", book.products[0].piece_qty, 5);
    check(
        &mut errors,
        "closing stock value",
        closed.owner.as_ref().unwrap().stock_value,
        Some(money(2000)),
    );
    check(
        &mut errors,
        "closing balance",
        closed.customers[0].balance,
        money(1224),
    );
    check(
        &mut errors,
        "ordinary invoices",
        book.sales
            .iter()
            .map(|s| (s.invoice, s.cancelled))
            .collect::<Vec<_>>(),
        vec![(1, false), (2, true)],
    );
    check(&mut errors, "saved GST bills", closed.gst_bills.len(), 1);
    let mut saved_gst = None;
    a.fixture()
        .emit_gst_bill(Role::Owner, GstBillId(1), &mut |bill| {
            saved_gst = Some(bill.totals)
        })
        .unwrap();
    println!("reopened standalone GST: {saved_gst:?}");
    check(
        &mut errors,
        "reopened GST totals",
        saved_gst.map(|t| (t.total, t.taxable, t.cgst, t.sgst)),
        Some((money(23600), money(20000), money(1800), money(1800))),
    );
    check(&mut errors, "saved close", closed.cash_days.len(), 1);
    check(
        &mut errors,
        "reopened counted cash and online",
        closed
            .cash_days
            .first()
            .map(|day| (day.amounts.cash, day.amounts.paytm, day.amounts.phonepe)),
        Some((money(700), money(0), money(0))),
    );
    check_supplier_and_archive(&a, &dir, &mut errors).unwrap();
    drop(a);
    std::fs::remove_dir_all(dir).unwrap();
    if !errors.is_empty() {
        eprintln!("reconciliation discrepancies:\n{}", errors.join("\n"));
        std::process::exit(1);
    }
    println!("reconciliation passed");
}

fn amounts_for_cash(cash: i64) -> CashBookAmounts {
    CashBookAmounts {
        cash: money(cash),
        ..CashBookAmounts::ZERO
    }
}

fn check_supplier_and_archive(
    a: &LocalAuthority,
    dir: &std::path::Path,
    errors: &mut Vec<String>,
) -> Result<(), String> {
    const OWNER: Role = Role::Owner;
    let describe = |e: alm_core::synthetic_read_model::Error| format!("archive: {e:?}");
    let suppliers = a
        .supplier_book(OWNER)
        .map_err(|e| format!("supplier book: {e:?}"))?;
    let supplier = suppliers
        .iter()
        .find(|row| row.name == SUPPLIER)
        .ok_or("supplier missing")?;
    check(
        errors,
        "supplier counted purchase orders",
        supplier.purchases,
        1,
    );
    check(
        errors,
        "supplier total bought",
        supplier.bought,
        money(2400),
    );

    let list = a
        .purchase_order_list(OWNER)
        .map_err(|e| format!("order list: {e:?}"))?;
    let row = list.rows.first().ok_or("opening order missing")?;
    let orders = a
        .purchase_orders(OWNER)
        .map_err(|e| format!("orders: {e:?}"))?;
    let order = orders
        .iter()
        .find(|order| order.id == row.id)
        .ok_or("order missing")?;
    let view = a
        .view_purchase_order(row.selection, &[])
        .map_err(|e| format!("order view: {e:?}"))?;
    let capture = ArchivedPurchaseOrder::capture(
        OWNER,
        PurchaseCapture {
            order,
            number: row.selection.number,
            view: &view,
            business: PurchaseBusiness {
                name: "Synthetic shop",
                address: "",
                mobile: "",
            },
            products: &[],
        },
    )
    .map_err(describe)?;
    let receipt_rate = |order: &ArchivedPurchaseOrder| {
        order
            .lines
            .first()
            .and_then(|line| line.receipts.first())
            .map(|r| r.rate)
    };
    check(
        errors,
        "captured archive receipt rate",
        receipt_rate(&capture),
        Some(money(800)),
    );
    let records = a
        .archive_records(OWNER, a.directory())
        .map_err(|e| format!("archive records: {e:?}"))?;
    let model = ReadModel::create(OWNER, records.clone(), |_| Ok(())).map_err(describe)?;
    let bytes = model
        .backup_with(
            OWNER,
            BusinessProfile::default(),
            records,
            None,
            Some(vec![capture]),
            None,
        )
        .map_err(describe)?;
    let file = dir.join("owner-archive.json");
    std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    let reopened = ReadModel::open(OWNER, || std::fs::read(&file)).map_err(describe)?;
    let orders = reopened.purchase_orders(OWNER).map_err(describe)?;
    check(
        errors,
        "reopened archive receipt rate",
        orders.first().and_then(receipt_rate),
        Some(money(800)),
    );
    Ok(())
}
