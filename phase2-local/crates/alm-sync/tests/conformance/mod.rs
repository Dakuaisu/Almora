//! The authority conformance suite: one generic check per `SalesAuthority` command, run against
//! every implementation. Each command must succeed once, return the original outcome to an
//! identical retry, refuse reuse of its request ID with another intent, refuse stale reviewed
//! terms where it has any, deny a Manager exactly where the DEC-034 matrix does (an allowed
//! Manager runs the success path itself), and leave no effect (and no request record) on any
//! rejection. Everything the suite needs it reads through `pull`, so it is seed-agnostic.
#![allow(dead_code)]

use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::confirmation::{
    GODOWN_ROW_GONE, GstBill, GstBillDraft, GstBillId, GstBillLineInput, GstBillNumber, GstUnit,
};
use alm_core::projection::ProjectionSnapshot;
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Quantity, Role,
};
use alm_sync::{
    AuthorityError, CrateTerms, Intent, Outcome, ProductTerms, PurchaseLineTerms,
    PurchaseOrderTerms, RequestId, SaleIntent, SalesAuthority, ShopDetailsTerms, gst_bill_key,
};

pub mod filled;
pub mod returns;

pub fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn money(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn req(case: &str, tag: &str) -> RequestId {
    RequestId::new(&format!("conf-{case}-{tag}")).unwrap()
}

/// What the suite works with, read from the Owner projection.
pub struct World {
    pub product: u64,
    pub item: String,
    pub brand: String,
    pub sell: Money,
    pub buy: Money,
    pub on_hand: i64,
    pub customer: (String, String),
    pub supplier: u64,
}

pub fn state<A: SalesAuthority>(a: &A) -> (u64, ProjectionSnapshot) {
    let batch = a.pull(Role::Owner, None).expect("owner pull");
    (batch.checkpoint, batch.snapshot.expect("a full snapshot"))
}

pub fn world<A: SalesAuthority>(a: &A) -> World {
    let (_, s) = state(a);
    let stock = s
        .stock
        .iter()
        .max_by_key(|row| (row.on_hand, std::cmp::Reverse(row.product)))
        .expect("a product with stock");
    assert!(stock.on_hand >= 10, "the seed needs stock");
    let terms = s.products.iter().find(|p| p.id == stock.product).unwrap();
    let buy = s
        .owner
        .as_ref()
        .and_then(|o| o.buy_rates.iter().find(|(id, _)| *id == stock.product))
        .map_or(money(0), |(_, buy)| *buy);
    let customer = s.customers.first().expect("a customer");
    World {
        product: stock.product,
        item: terms.item.clone(),
        brand: terms.brand.clone(),
        sell: terms.sell,
        buy,
        on_hand: stock.on_hand,
        customer: (customer.id.clone(), customer.name.clone()),
        supplier: s.suppliers.first().expect("a supplier").id,
    }
}

pub fn sale(w: &World, draft: u64, quantity: u32, price: Money) -> Intent {
    draft_sale(w, DraftId::new(draft), quantity, price)
}

pub fn draft_sale(w: &World, draft: DraftId, quantity: u32, price: Money) -> Intent {
    Intent::PostSale(SaleIntent {
        draft: ProvisionalDraft::new(
            draft,
            vec![DraftLine::new(
                ProductId::new(w.product),
                std::num::NonZeroU32::new(quantity).unwrap(),
            )],
        )
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new(w.customer.0.clone()),
            name: w.customer.1.clone(),
        })
        .with_bill_date(Some(day())),
        date: day(),
        paid: money(2_000),
        prices: vec![price],
        mode: alm_core::confirmation::PaymentMode::Cash,
    })
}

/// `intent` with a loading rate below zero, or a crate for a customer nobody saved: refused by
/// every authority. A sale beyond the stock (DEC-041) and money given back (DEC-044) are not.
fn refused_terms(intent: Intent) -> Intent {
    match intent {
        Intent::PostSale(mut sale) => {
            sale.draft = sale.draft.with_loading_rate(money(-1));
            Intent::PostSale(sale)
        }
        Intent::SellCrate(mut sale) => {
            sale.customer = ("nobody".into(), "Nobody".into());
            Intent::SellCrate(sale)
        }
        other => other,
    }
}

fn setup<A: SalesAuthority>(a: &mut A, case: &str, tag: &str, intent: &Intent) -> Outcome {
    a.submit(Role::Owner, &req(case, tag), intent)
        .unwrap_or_else(|e| panic!("{case} setup {tag}: {e:?}"))
}

fn created(outcome: Outcome) -> u64 {
    match outcome {
        Outcome::Created(id) => id,
        other => panic!("expected a created ID, got {other:?}"),
    }
}

/// Whether the matrix lets a Manager run `intent` as the suite sends it: the suite's Cash Book
/// day is not the shop's today, so a Manager's close of it stays an earlier-day denial.
pub fn manager_may(intent: &Intent) -> bool {
    alm_core::permissions::allows(Role::Manager, intent.capability())
        && !matches!(intent, Intent::SaveCashDay { .. })
}

/// The common contract of one command. `effect` must be false before and true after.
#[allow(clippy::too_many_arguments)]
fn exercise<A: SalesAuthority>(
    a: &mut A,
    case: &str,
    good: &Intent,
    other: &Intent,
    stale: Option<&Intent>,
    invalid: Option<&Intent>,
    effect: impl Fn(&ProjectionSnapshot) -> bool,
) -> Outcome {
    let before = state(a);
    assert!(!effect(&before.1), "{case}: effect already present");

    // DEC-034: the role that runs the success path; a Manager-allowed command is run by the
    // Manager, an Owner-only one is denied to it.
    let actor = if manager_may(good) {
        Role::Manager
    } else {
        assert_eq!(
            a.submit(Role::Manager, &req(case, "manager"), good),
            Err(AuthorityError::Denied),
            "{case}: Manager denied"
        );
        assert_eq!(state(a), before, "{case}: Manager denial left an effect");
        Role::Owner
    };

    if let Some(stale) = stale {
        assert_eq!(
            a.submit(actor, &req(case, "stale"), stale),
            Err(AuthorityError::StaleReview),
            "{case}: stale terms"
        );
        assert_eq!(state(a), before, "{case}: stale rejection left an effect");
        assert_eq!(a.status(actor, &req(case, "stale")), Ok(None));
    }
    if let Some(invalid) = invalid {
        let error = a
            .submit(actor, &req(case, "invalid"), invalid)
            .expect_err("invalid intent rejected");
        assert!(
            error.is_definite() && error != AuthorityError::Denied,
            "{case}: definite rejection, got {error:?}"
        );
        assert_eq!(state(a), before, "{case}: rejection left a partial effect");
        assert_eq!(a.status(actor, &req(case, "invalid")), Ok(None));
    }

    let first = a
        .submit(actor, &req(case, "1"), good)
        .unwrap_or_else(|e| panic!("{case}: success as {actor:?}, got {e:?}"));
    let after = state(a);
    assert!(after.0 > before.0, "{case}: checkpoint advances");
    assert!(effect(&after.1), "{case}: effect visible");

    assert_eq!(
        a.submit(actor, &req(case, "1"), good),
        Ok(first),
        "{case}: identical retry returns the original outcome"
    );
    assert_eq!(state(a), after, "{case}: retry had a second effect");
    assert_eq!(a.status(actor, &req(case, "1")), Ok(Some(first)));
    assert_eq!(a.status(Role::Owner, &req(case, "1")), Ok(Some(first)));
    if actor == Role::Owner {
        assert_eq!(
            a.status(Role::Manager, &req(case, "1")),
            Err(AuthorityError::Denied),
            "{case}: a Manager cannot read the Owner's outcome"
        );
    }

    assert_eq!(
        a.submit(actor, &req(case, "1"), other),
        Err(AuthorityError::Conflict),
        "{case}: conflicting reuse"
    );
    assert_eq!(state(a), after, "{case}: conflict left an effect");
    first
}

fn sale_of(s: &ProjectionSnapshot, draft: u64) -> Option<&alm_core::projection::ProjectedSale> {
    s.sales
        .iter()
        .find(|x| x.draft_id == alm_core::DraftId::new(draft))
}

fn stock_of(s: &ProjectionSnapshot, product: u64) -> Option<i64> {
    s.stock
        .iter()
        .find(|x| x.product == product)
        .map(|x| x.on_hand)
}

pub fn post_sale<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let (product, on_hand) = (w.product, w.on_hand);
    let outcome = exercise(
        a,
        "post",
        &sale(&w, 101, 2, w.sell),
        &sale(&w, 101, 3, w.sell),
        Some(&sale(&w, 102, 1, money(w.sell.minor_units() + 1))),
        Some(&refused_terms(sale(&w, 103, 1, w.sell))),
        |s| sale_of(s, 101).is_some() && stock_of(s, product) == Some(on_hand - 2),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!(
        (receipt.draft, receipt.quantity, receipt.total),
        (
            alm_core::DraftId::new(101),
            2,
            money(w.sell.minor_units() * 2)
        )
    );
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("post", "again"),
            &sale(&w, 101, 2, w.sell)
        ),
        Err(AuthorityError::AlreadyPosted)
    );
}

fn typed_sale(w: &World, draft: u64, quantity: u32, name: &str, paid: Money) -> Intent {
    Intent::PostSale(SaleIntent {
        draft: ProvisionalDraft::new(
            DraftId::new(draft),
            vec![DraftLine::new(
                ProductId::new(w.product),
                std::num::NonZeroU32::new(quantity).unwrap(),
            )],
        )
        .with_customer(DraftCustomer::Typed(name.into()))
        .with_bill_date(Some(day())),
        date: day(),
        paid,
        prices: vec![w.sell],
        mode: alm_core::confirmation::PaymentMode::Cash,
    })
}

fn walk_in_sale(w: &World, draft: u64, quantity: u32) -> Intent {
    let total = money(w.sell.minor_units() * i64::from(quantity));
    typed_sale(w, draft, quantity, alm_core::confirmation::WALK_IN, total)
}

fn balances(s: &ProjectionSnapshot) -> Vec<(String, Money)> {
    s.customers
        .iter()
        .map(|c| (c.id.clone(), c.balance))
        .collect()
}

/// DEC-040: every bill carries its Payment Mode; a listed customer may pay above the bill (the
/// extra clears the old balance, or is an advance); a walk-in pays in full, in cash or online.
/// The Cash Book split is read from each role's pulled book, as the app's screens read it.
pub fn payment_on_a_bill<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::{ConfirmationFixture, PaymentMode};
    let w = world(a);
    let bill = |draft: u64, quantity: u32, paid: i64, mode: PaymentMode| {
        let Intent::PostSale(mut sale) = sale(&w, draft, quantity, w.sell) else {
            unreachable!()
        };
        sale.paid = money(paid);
        sale.mode = mode;
        Intent::PostSale(sale)
    };
    let walk_in = |draft: u64, paid: i64, mode: PaymentMode| {
        let Intent::PostSale(mut sale) = walk_in_sale(&w, draft, 1) else {
            unreachable!()
        };
        sale.paid = money(paid);
        sale.mode = mode;
        Intent::PostSale(sale)
    };
    let drawers = |a: &A, role: Role| {
        let snapshot = a.pull(role, None).unwrap().snapshot.unwrap();
        let book = match role {
            Role::Owner => snapshot.owner.unwrap().book,
            Role::Manager => snapshot.manager.unwrap().book,
        };
        let (shop, _) = ConfirmationFixture::from_owner_book(&book).unwrap();
        let day = shop.cashbook_day_close(role, day()).unwrap();
        (day.cash.minor_units(), day.online.minor_units())
    };
    let owed = |a: &A| {
        state(a)
            .1
            .customers
            .iter()
            .find(|c| c.id == w.customer.0)
            .unwrap()
            .balance
            .minor_units()
    };
    let sell = w.sell.minor_units();
    let start = (drawers(a, Role::Owner), owed(a));

    // A part payment online, posted by the Manager: the pulled rows and both books carry it.
    let outcome = exercise(
        a,
        "paymode",
        &bill(151, 2, 2_000, PaymentMode::Online),
        &bill(151, 2, 2_000, PaymentMode::Cash),
        None,
        Some(&refused_terms(bill(151, 2, 2_000, PaymentMode::Online))),
        |s| sale_of(s, 151).is_some_and(|x| x.mode == PaymentMode::Online),
    );
    assert!(matches!(outcome, Outcome::Sale(r) if r.total == money(2 * sell)));
    let ((cash, online), balance) = start;
    assert_eq!(drawers(a, Role::Owner), (cash, online + 2_000));
    assert_eq!(drawers(a, Role::Manager), (cash, online + 2_000));
    assert_eq!(owed(a), balance + 2 * sell - 2_000);
    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    assert!(manager.owner.is_none(), "a Manager pulls no Owner values");
    let posted = manager.manager.unwrap().book;
    let row = posted
        .sales
        .iter()
        .find(|s| s.draft == DraftId::new(151))
        .unwrap();
    assert_eq!((row.mode, row.cost), (PaymentMode::Online, None));

    // Credit is a label: what is paid on it counts as cash.
    setup(
        a,
        "paymode",
        "credit",
        &bill(152, 1, 500, PaymentMode::Credit),
    );
    let s = state(a).1;
    assert!(sale_of(&s, 152).unwrap().is_credit());
    assert_eq!(drawers(a, Role::Owner), (cash + 500, online + 2_000));

    // "Full + Old": this bill and the whole old balance; cancel and restore move it back.
    let old = owed(a);
    setup(
        a,
        "paymode",
        "full-old",
        &bill(153, 1, sell + old, PaymentMode::Cash),
    );
    assert_eq!(owed(a), 0, "the old balance is cleared");
    let paid_drawers = drawers(a, Role::Owner);
    assert_eq!(paid_drawers, (cash + 500 + sell + old, online + 2_000));
    let cancel = |draft: u64| Intent::CancelSale {
        draft: DraftId::new(draft),
        reason: None,
    };
    let restore = |draft: u64| Intent::RestoreSale {
        draft: DraftId::new(draft),
    };
    setup(a, "paymode", "full-old-cancel", &cancel(153));
    assert_eq!(
        (drawers(a, Role::Owner), owed(a)),
        ((cash + 500, online + 2_000), old)
    );
    setup(a, "paymode", "full-old-restore", &restore(153));
    assert_eq!((drawers(a, Role::Owner), owed(a)), (paid_drawers, 0));

    // Above the bill with no old balance left: an advance, paid online.
    setup(
        a,
        "paymode",
        "advance",
        &bill(154, 1, sell + 1_000, PaymentMode::Online),
    );
    assert_eq!(owed(a), -1_000, "an advance");
    let advance_drawers = drawers(a, Role::Owner);
    assert_eq!(advance_drawers.1, online + 2_000 + sell + 1_000);
    setup(a, "paymode", "advance-cancel", &cancel(154));
    assert_eq!((drawers(a, Role::Owner), owed(a)), (paid_drawers, 0));
    setup(a, "paymode", "advance-restore", &restore(154));
    assert_eq!(
        (drawers(a, Role::Owner), owed(a)),
        (advance_drawers, -1_000)
    );

    // A walk-in pays in full in cash or online; never part paid, above the bill or on Credit.
    let rejected = |result: Result<Outcome, AuthorityError>| {
        assert!(
            matches!(&result, Err(AuthorityError::Rejected(_))),
            "a definite rejection, got {result:?}"
        );
    };
    let before = state(a);
    for (tag, paid, mode) in [
        ("walkin-credit", sell, PaymentMode::Credit),
        ("walkin-part", sell - 1, PaymentMode::Online),
        ("walkin-over", sell + 1, PaymentMode::Online),
    ] {
        rejected(a.submit(Role::Owner, &req("paymode", tag), &walk_in(155, paid, mode)));
        assert_eq!(state(a), before, "{tag} left no effect");
    }
    setup(
        a,
        "paymode",
        "walkin",
        &walk_in(155, sell, PaymentMode::Online),
    );
    assert_eq!(
        drawers(a, Role::Owner),
        (advance_drawers.0, advance_drawers.1 + sell)
    );
    assert_eq!(owed(a), -1_000, "a walk-in moves no balance");
    let s = state(a).1;
    assert_eq!(sale_of(&s, 155).unwrap().mode, PaymentMode::Online);
}

/// The "Local - Neighbor" walk-in: paid in full only, no balance moves; a listed namesake owes.
/// DEC-039: Pack Size, Unit and MRP saved with the product; a line sold by Piece at the MRP or
/// at a typed rate, by the Manager and the Owner; an untouched rate stays stale-checked; a
/// Manager's pull holds the piece line and the MRP but no cost.
pub fn loose_pieces_and_typed_rates<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let label = |mrp: Option<i64>| alm_core::confirmation::ProductLabel {
        pack_size: "600 ml".into(),
        uom: "Bottle".into(),
        mrp: mrp.map(money),
    };
    let save = |mrp: Option<i64>| {
        Intent::SaveProduct(ProductTerms {
            id: w.product,
            new: false,
            item: w.item.clone(),
            brand: w.brand.clone(),
            buy: w.buy,
            sell: w.sell,
            reorder: None,
            reviewed: Some((w.buy, w.sell)),
            pack: None,
            label: Some(label(mrp)),
            tax: None,
            costs: None,
        })
    };
    exercise(
        a,
        "label",
        &save(Some(700)),
        &save(Some(800)),
        None,
        Some(&Intent::SaveProduct(ProductTerms {
            label: Some(alm_core::confirmation::ProductLabel {
                mrp: Some(money(-1)),
                ..label(None)
            }),
            ..match save(None) {
                Intent::SaveProduct(terms) => terms,
                _ => unreachable!(),
            }
        })),
        |s| {
            s.products
                .iter()
                .any(|p| p.id == w.product && p.label == label(Some(700)))
                && s.catalog
                    .iter()
                    .any(|p| p.id == w.product && p.label == label(Some(700)))
        },
    );
    let piece_sale = |draft: u64, quantity: u32, price: i64, typed: bool| {
        let Intent::PostSale(mut sale) = sale(&w, draft, quantity, money(price)) else {
            unreachable!()
        };
        let line = sale.draft.lines()[0].with_unit(alm_core::SaleUnit::Piece);
        let line = if typed {
            line.with_rate(Some(money(price)))
        } else {
            line
        };
        sale.draft
            .replace_line(std::num::NonZeroUsize::MIN, line)
            .unwrap();
        Intent::PostSale(sale)
    };
    let stock = |a: &A| stock_of(&state(a).1, w.product).unwrap();
    let on_hand = stock(a);
    let outcome = exercise(
        a,
        "piece",
        &piece_sale(151, 3, 700, false),
        &piece_sale(151, 4, 700, false),
        Some(&piece_sale(152, 3, 701, false)),
        Some(&piece_sale(153, 3, -1, true)),
        |s| sale_of(s, 151).is_some(),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!(receipt.total, money(2_100), "3 pieces at the ₹7 MRP");
    let after = stock(a);
    assert!(after < on_hand, "stock moved by the pieces");

    // A typed rate posts as typed for each role; a typed zero is a free line.
    for (role, draft, price) in [(Role::Manager, 154, 650), (Role::Owner, 155, 0)] {
        let Intent::PostSale(mut typed) = piece_sale(draft, 2, price, true) else {
            unreachable!()
        };
        typed.paid = money(0);
        let Outcome::Sale(receipt) = a
            .submit(
                role,
                &req("piece-typed", &draft.to_string()),
                &Intent::PostSale(typed),
            )
            .unwrap()
        else {
            panic!("a sale receipt")
        };
        assert_eq!(receipt.total, money(price * 2), "{role:?} typed {price}");
    }

    // With no MRP an untouched Piece line is refused and nothing changes.
    setup(a, "label", "blank", &save(None));
    let before = state(a);
    let refused = a.submit(
        Role::Manager,
        &req("piece-nomrp", "1"),
        &piece_sale(156, 1, 700, false),
    );
    assert!(
        matches!(&refused, Err(AuthorityError::Rejected(_))),
        "a definite rejection, got {refused:?}"
    );
    assert_eq!(state(a), before, "the refusal left no effect");

    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    assert!(manager.owner.is_none(), "a Manager pulls no Owner costs");
    let book = &manager.manager.as_ref().expect("a Manager book").book;
    let posted = book
        .sales
        .iter()
        .find(|s| s.draft == DraftId::new(151))
        .expect("the piece sale");
    assert!(posted.lines[0].piece && posted.cost.is_none() && posted.allocations.is_empty());
    assert_eq!(
        posted.item_labels.first().cloned().flatten(),
        Some(label(Some(700))),
        "the line keeps the MRP it was sold with"
    );
}

pub fn walk_in_sale_lifecycle<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let customers = balances(&state(a).1);
    let rejected = |result: Result<Outcome, AuthorityError>| {
        assert!(
            matches!(&result, Err(AuthorityError::Rejected(_))),
            "a definite rejection, got {result:?}"
        );
    };
    let before = state(a);
    let part_paid = typed_sale(
        &w,
        141,
        2,
        alm_core::confirmation::WALK_IN,
        money(w.sell.minor_units()),
    );
    for role in [Role::Owner, Role::Manager] {
        rejected(a.submit(role, &req("walkin", "partial"), &part_paid));
        rejected(a.submit(
            role,
            &req("walkin", "zero"),
            &typed_sale(&w, 141, 2, alm_core::confirmation::WALK_IN, money(0)),
        ));
        for name in ["local - neighbor", "Synthetic Passer-by"] {
            rejected(a.submit(
                role,
                &req("walkin", "name"),
                &typed_sale(&w, 141, 2, name, money(w.sell.minor_units() * 2)),
            ));
        }
    }
    assert_eq!(state(a), before, "refused walk-ins left no effect");
    assert_eq!(a.status(Role::Owner, &req("walkin", "partial")), Ok(None));

    let outcome = exercise(
        a,
        "walkin",
        &walk_in_sale(&w, 141, 2),
        &walk_in_sale(&w, 141, 3),
        Some(&Intent::PostSale(SaleIntent {
            prices: vec![money(w.sell.minor_units() + 1)],
            ..match walk_in_sale(&w, 142, 1) {
                Intent::PostSale(sale) => sale,
                _ => unreachable!(),
            }
        })),
        None,
        |s| sale_of(s, 141).is_some(),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!(receipt.total, money(w.sell.minor_units() * 2));
    let after = state(a).1;
    let row = sale_of(&after, 141).unwrap();
    assert_eq!(row.customer, alm_core::confirmation::WALK_IN);
    assert_eq!((row.paid, row.balance), (receipt.total, money(0)));
    assert!(!row.is_credit());
    assert_eq!(balances(&after), customers, "no customer balance moved");
    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    assert!(manager.owner.is_none(), "a Manager pulls no Owner costs");

    exercise(
        a,
        "walkin-cancel",
        &Intent::CancelSale {
            draft: DraftId::new(141),
            reason: None,
        },
        &Intent::RestoreSale {
            draft: DraftId::new(141),
        },
        None,
        None,
        |s| sale_of(s, 141).is_some_and(|x| x.cancelled),
    );
    assert_eq!(balances(&state(a).1), customers);
    exercise(
        a,
        "walkin-restore",
        &Intent::RestoreSale {
            draft: DraftId::new(141),
        },
        &Intent::CancelSale {
            draft: DraftId::new(141),
            reason: None,
        },
        None,
        None,
        |s| sale_of(s, 141).is_some_and(|x| !x.cancelled),
    );
    assert_eq!(balances(&state(a).1), customers);
    let edited = state(a);
    rejected(a.submit(
        Role::Owner,
        &req("walkin", "edit"),
        &Intent::EditSale {
            draft: DraftId::new(141),
            lines: vec![(3, w.sell.minor_units())],
        },
    ));
    assert_eq!(state(a), edited, "a refused walk-in edit left no effect");
    setup(a, "walkin", "owner", &walk_in_sale(&w, 143, 1));
    assert_eq!(balances(&state(a).1), customers);

    let created = a
        .submit(
            Role::Owner,
            &req("walkin", "namesake"),
            &Intent::SaveCustomer(alm_core::confirmation::owner_billing::CustomerContact {
                id: None,
                name: alm_core::confirmation::WALK_IN.into(),
                mobile: String::new(),
                addr1: String::new(),
                addr2: String::new(),
                ..Default::default()
            }),
        )
        .unwrap();
    assert!(matches!(created, Outcome::Created(_)));
    let namesake = state(a)
        .1
        .customers
        .iter()
        .find(|c| c.name == alm_core::confirmation::WALK_IN)
        .expect("the listed namesake")
        .id
        .clone();
    let credit = Intent::PostSale(SaleIntent {
        draft: ProvisionalDraft::new(
            DraftId::new(144),
            vec![DraftLine::new(
                ProductId::new(w.product),
                std::num::NonZeroU32::MIN,
            )],
        )
        .with_customer(DraftCustomer::Selected {
            id: DraftCustomerId::new(namesake.clone()),
            name: alm_core::confirmation::WALK_IN.into(),
        })
        .with_bill_date(Some(day())),
        date: day(),
        paid: money(0),
        prices: vec![w.sell],
        mode: alm_core::confirmation::PaymentMode::Cash,
    });
    setup(a, "walkin", "namesake-bill", &credit);
    let owed = state(a)
        .1
        .customers
        .iter()
        .find(|c| c.id == namesake)
        .unwrap()
        .balance;
    assert_eq!(owed, w.sell, "the listed namesake owes its credit bill");
}

pub fn cancel_sale<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    setup(a, "cancel", "setup", &sale(&w, 111, 2, w.sell));
    exercise(
        a,
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(111),
            reason: None,
        },
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(111),
        },
        None,
        Some(&Intent::CancelSale {
            draft: alm_core::DraftId::new(999),
            reason: None,
        }),
        |s| sale_of(s, 111).is_some_and(|x| x.cancelled),
    );
}

pub fn restore_sale<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    setup(a, "restore", "setup", &sale(&w, 111, 2, w.sell));
    setup(
        a,
        "restore",
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(111),
            reason: None,
        },
    );
    exercise(
        a,
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(111),
        },
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(111),
            reason: None,
        },
        None,
        Some(&Intent::RestoreSale {
            draft: alm_core::DraftId::new(998),
        }),
        |s| sale_of(s, 111).is_some_and(|x| !x.cancelled),
    );
}

pub fn edit_sale<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    setup(a, "edit", "setup", &sale(&w, 121, 2, w.sell));
    let rate = w.sell.minor_units();
    let outcome = exercise(
        a,
        "edit",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(121),
            lines: vec![(3, rate)],
        },
        &Intent::EditSale {
            draft: alm_core::DraftId::new(121),
            lines: vec![(4, rate)],
        },
        None,
        Some(&Intent::EditSale {
            draft: alm_core::DraftId::new(121),
            lines: vec![(3, rate), (1, rate)],
        }),
        |s| sale_of(s, 121).is_some_and(|x| x.total == money(rate * 3)),
    );
    assert!(matches!(outcome, Outcome::Sale(r) if r.quantity == 3));
}

fn unpaid_sale(w: &World, draft: u64, quantity: u32) -> Intent {
    let Intent::PostSale(mut terms) = sale(w, draft, quantity, w.sell) else {
        unreachable!("a sale")
    };
    terms.paid = money(0);
    Intent::PostSale(terms)
}

fn book_sale(s: &ProjectionSnapshot, draft: u64) -> alm_core::projection::book::BookSale {
    s.owner
        .as_ref()
        .expect("the Owner's book")
        .book
        .sales
        .iter()
        .find(|x| x.draft == DraftId::new(draft))
        .cloned()
        .expect("the bill in the book")
}

/// Any bill is cancelled whatever was paid or moved since (HTML `cancelSale`), here an unpaid
/// one after a later sale and a receipt of goods, with a Reason shown on its Sales row, in the
/// book and the activity log; a restore takes back the same pieces, the rest oldest lot first
/// and short beyond the lots (DEC-041), and keeps the bill's cost.
pub fn cancel_any_bill<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let cancel = |draft: u64, reason: Option<&str>| Intent::CancelSale {
        draft: DraftId::new(draft),
        reason: reason.map(str::to_owned),
    };
    let restore = |draft: u64| Intent::RestoreSale {
        draft: DraftId::new(draft),
    };
    setup(a, "anybill", "unpaid", &unpaid_sale(&w, 181, 2));
    setup(a, "anybill", "later", &sale(&w, 182, 1, w.sell));
    let po = created(setup(
        a,
        "anybill",
        "po",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    setup(a, "anybill", "receive", &receive(po, 10, 10));
    let (_, before) = state(a);
    let cost = book_sale(&before, 181).cost;
    let on_hand = stock_of(&before, w.product).expect("stock");
    exercise(
        a,
        "anybill",
        &cancel(181, Some("order returned")),
        &cancel(181, Some("another reason")),
        None,
        Some(&cancel(996, Some("unknown bill"))),
        |s| {
            sale_of(s, 181).is_some_and(|x| {
                x.cancelled && x.cancel_reason.as_deref() == Some("order returned")
            }) && stock_of(s, w.product) == Some(on_hand + 2)
        },
    );
    let (_, s) = state(a);
    assert_eq!(
        book_sale(&s, 181).cancel_reason.as_deref(),
        Some("order returned")
    );
    let book = &s.owner.as_ref().unwrap().book;
    assert!(
        book.activity.iter().any(|r| r.kind == "bill-cancel"
            && r.detail == "order returned"
            && r.message().ends_with(" — order returned")),
        "the activity log names the Reason: {:?}",
        book.activity
    );
    // Its first lot sold since: the restore takes the rest from the lot received after it.
    let product = book.products.iter().find(|p| p.id == w.product).unwrap();
    let first = product.lots[0].piece_qty / product.lots[0].pack_size;
    if first > 0 {
        setup(a, "anybill", "first-lot", &sale(&w, 183, first, w.sell));
    }
    let (_, sold) = state(a);
    let left = stock_of(&sold, w.product).expect("stock");
    setup(a, "anybill", "restore", &restore(181));
    let (_, s) = state(a);
    let restored = book_sale(&s, 181);
    assert!(!restored.cancelled && restored.cancel_reason.is_none());
    assert_eq!(sale_of(&s, 181).unwrap().cancel_reason, None);
    assert_eq!(stock_of(&s, w.product), Some(left - 2));
    assert_eq!(restored.cost, cost, "the restore keeps the bill's cost");
    assert!(
        restored.allocations.iter().any(|x| x.lot > 0),
        "pieces taken from a later lot: {:?}",
        restored.allocations
    );
    // Short in total: the restore takes the last packet and the rest short (DEC-041).
    setup(a, "anybill", "cancel-again", &cancel(181, None));
    let (_, s) = state(a);
    let all = stock_of(&s, w.product).expect("stock");
    setup(
        a,
        "anybill",
        "sell-all",
        &sale(&w, 184, u32::try_from(all - 1).unwrap(), w.sell),
    );
    setup(a, "anybill", "short", &restore(181));
    let (_, s) = state(a);
    let restored = book_sale(&s, 181);
    assert!(!restored.cancelled);
    assert_eq!(stock_of(&s, w.product), Some(-1));
    assert_eq!(
        restored.cost, cost,
        "a restore beyond the stock keeps the bill's cost"
    );
    let after = s
        .owner
        .as_ref()
        .unwrap()
        .book
        .products
        .iter()
        .find(|p| p.id == w.product)
        .unwrap()
        .piece_qty;
    assert_eq!(
        restored
            .shorts
            .iter()
            .map(|x| i64::from(x.piece_qty))
            .sum::<i64>(),
        -after,
        "the restore's short pieces are the stock below zero: {:?}",
        restored.shorts
    );
}

/// A bill's note (HTML `s.note`, L3834-3840): posted with a bill and a crate bill and held in
/// both roles' books; a whole-bill edit without it leaves it, one with it changes it and a blank
/// one clears it.
pub fn bill_note<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::{BillEdit, EditedLine, PaymentMode};
    let w = world(a);
    let noted = |draft: u64, note: &str| {
        let Intent::PostSale(mut terms) = sale(&w, draft, 1, w.sell) else {
            unreachable!("a sale")
        };
        terms.draft = terms.draft.with_note(note);
        Intent::PostSale(terms)
    };
    let manager_note = |a: &A, draft: u64| {
        let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
        let book = manager.manager.expect("a Manager book").book;
        book.sales
            .into_iter()
            .find(|x| x.draft == DraftId::new(draft))
            .map(|x| x.note)
    };
    exercise(
        a,
        "billnote",
        &noted(231, "delivered by Ravi"),
        &noted(231, "delivered by Ram"),
        None,
        None,
        |s| {
            s.owner.as_ref().is_some_and(|o| {
                o.book
                    .sales
                    .iter()
                    .any(|x| x.draft == DraftId::new(231) && x.note == "delivered by Ravi")
            })
        },
    );
    assert_eq!(manager_note(a, 231).as_deref(), Some("delivered by Ravi"));
    setup(a, "billnote", "plain", &sale(&w, 232, 1, w.sell));
    assert_eq!(book_sale(&state(a).1, 232).note, "");
    let template = created(setup(
        a,
        "billnote",
        "template",
        &crate_terms(&w, None, 40_000, true),
    ));
    let Intent::SellCrate(mut crate_bill) = crate_sale(&w, template, 233, 1, 40_000) else {
        unreachable!("a crate sale")
    };
    crate_bill.note = "gate 2".into();
    setup(a, "billnote", "crate", &Intent::SellCrate(crate_bill));
    assert_eq!(book_sale(&state(a).1, 233).note, "gate 2");
    let edit = |revision: u64, note: Option<&str>| Intent::EditBill {
        draft: DraftId::new(231),
        edit: Box::new(BillEdit {
            revision,
            customer: DraftCustomer::Selected {
                id: DraftCustomerId::new(w.customer.0.clone()),
                name: w.customer.1.clone(),
            },
            date: day(),
            mode: PaymentMode::Cash,
            paid: money(2_000),
            loading_rate: money(0),
            lines: vec![EditedLine {
                keep: Some(0),
                line: DraftLine::new(ProductId::new(w.product), std::num::NonZeroU32::MIN),
                price: w.sell,
            }],
            crates: Vec::new(),
            note: note.map(str::to_owned),
        }),
    };
    for (tag, revision, note, kept) in [
        ("edit-without", 0, None, "delivered by Ravi"),
        ("edit-with", 1, Some("by Ram, gate 2"), "by Ram, gate 2"),
        ("edit-blank", 2, Some(""), ""),
    ] {
        setup(a, "billnote", tag, &edit(revision, note));
        assert_eq!(book_sale(&state(a).1, 231).note, kept, "{tag}");
    }
    assert_eq!(manager_note(a, 231).as_deref(), Some(""));
}

fn bill_edit(
    revision: u64,
    customer: &(String, String),
    lines: Vec<alm_core::confirmation::EditedLine>,
    paid: i64,
) -> Intent {
    Intent::EditBill {
        draft: DraftId::new(191),
        edit: Box::new(alm_core::confirmation::BillEdit {
            revision,
            customer: DraftCustomer::Selected {
                id: DraftCustomerId::new(customer.0.clone()),
                name: customer.1.clone(),
            },
            date: BillDate::new(2025, 4, 29).unwrap(),
            mode: alm_core::confirmation::PaymentMode::Online,
            paid: money(paid),
            loading_rate: money(100),
            lines,
            crates: Vec::new(),
            note: None,
        }),
    }
}

/// Edit Bill on the whole bill (HTML `editBill` → `saveBill`): a bill older than another gets
/// another customer, date, Payment Mode, payment and loading, a changed line and a new one,
/// then loses a line; it keeps its number; the balance moves to the new customer's ledger; an
/// edit from an older copy is stale; a walk-in customer and a cancelled bill are refused.
pub fn edit_whole_bill<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::EditedLine;
    let w = world(a);
    let (_, s) = state(a);
    let other = s
        .customers
        .iter()
        .find(|c| c.id != w.customer.0)
        .map_or_else(|| w.customer.clone(), |c| (c.id.clone(), c.name.clone()));
    setup(a, "billedit", "first", &sale(&w, 191, 2, w.sell));
    setup(a, "billedit", "later", &sale(&w, 192, 1, w.sell));
    let n = |v: u32| std::num::NonZeroU32::new(v).unwrap();
    let kept = |quantity: u32, rate: i64| EditedLine {
        keep: Some(0),
        line: DraftLine::new(ProductId::new(w.product), n(quantity)),
        price: money(rate),
    };
    let added = EditedLine {
        keep: None,
        line: DraftLine::new(ProductId::new(w.product), n(1)),
        price: w.sell,
    };
    let rate = w.sell.minor_units() + 100;
    let good = bill_edit(0, &other, vec![kept(3, rate), added], 500);
    let total = money(3 * rate + w.sell.minor_units() + 4 * 100);
    let (_, before) = state(a);
    let balance = |s: &ProjectionSnapshot, id: &str| {
        s.customers
            .iter()
            .find(|c| c.id == id)
            .map_or(money(0), |c| c.balance)
    };
    let invoice = sale_of(&before, 191).unwrap().invoice;
    let walk_in = Intent::EditBill {
        draft: DraftId::new(191),
        edit: Box::new(alm_core::confirmation::BillEdit {
            revision: 0,
            customer: DraftCustomer::Typed(alm_core::confirmation::WALK_IN.into()),
            date: day(),
            mode: alm_core::confirmation::PaymentMode::Cash,
            paid: money(0),
            loading_rate: money(0),
            lines: vec![kept(2, w.sell.minor_units())],
            crates: Vec::new(),
            note: None,
        }),
    };
    let outcome = exercise(
        a,
        "billedit",
        &good,
        &bill_edit(0, &other, vec![kept(4, rate)], 500),
        Some(&bill_edit(1, &other, vec![kept(3, rate)], 500)),
        Some(&walk_in),
        |s| {
            sale_of(s, 191).is_some_and(|x| {
                x.total == total
                    && x.customer == other.1
                    && x.mode == alm_core::confirmation::PaymentMode::Online
                    && x.date == BillDate::new(2025, 4, 29).unwrap()
            })
        },
    );
    assert!(
        matches!(outcome, Outcome::Sale(r) if r.total == total && r.invoice == invoice),
        "{outcome:?}"
    );
    let (_, s) = state(a);
    assert_eq!(sale_of(&s, 191).unwrap().paid, money(500));
    if other != w.customer {
        assert_eq!(
            balance(&s, &w.customer.0),
            money(
                balance(&before, &w.customer.0).minor_units() - (2 * w.sell.minor_units() - 2_000)
            )
        );
        assert_eq!(
            balance(&s, &other.0),
            money(balance(&before, &other.0).minor_units() + total.minor_units() - 500)
        );
    }
    // A second edit drops the added line; the copy before the first is now stale.
    let second = bill_edit(1, &other, vec![kept(3, rate)], 0);
    let stale = bill_edit(0, &other, vec![kept(1, rate)], 0);
    assert_eq!(
        a.submit(Role::Manager, &req("billedit", "stale-again"), &stale),
        Err(AuthorityError::StaleReview)
    );
    setup(a, "billedit", "second", &second);
    let (_, s) = state(a);
    assert_eq!(sale_of(&s, 191).unwrap().total, money(3 * rate + 3 * 100));
    assert_eq!(sale_of(&s, 191).unwrap().invoice, invoice);
    // A cancelled bill is not edited.
    setup(
        a,
        "billedit",
        "cancel",
        &Intent::CancelSale {
            draft: DraftId::new(191),
            reason: None,
        },
    );
    let cancelled = state(a);
    let refused = a
        .submit(
            Role::Owner,
            &req("billedit", "cancelled"),
            &bill_edit(3, &other, vec![kept(2, rate)], 0),
        )
        .expect_err("a cancelled bill is not edited");
    assert!(refused.is_definite(), "{refused:?}");
    assert_eq!(state(a), cancelled);
}

pub fn record_receipt<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let n = state(a).1.receipts.len();
    let receipt = |customer: &str, amount: i64| Intent::RecordReceipt {
        customer: customer.into(),
        date: day(),
        amount: money(amount),
        online: true,
        note: String::new(),
    };
    exercise(
        a,
        "receipt",
        &receipt(&w.customer.0, 1_000),
        &receipt(&w.customer.0, 2_000),
        None,
        Some(&receipt("conformance-nobody", 1_000)),
        |s| s.receipts.len() == n + 1,
    );
}

/// A payment's note reaches the Owner book.
pub fn receipt_note<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let receipt = |note: &str| Intent::RecordReceipt {
        customer: w.customer.0.clone(),
        date: day(),
        amount: money(1_000),
        online: false,
        note: note.into(),
    };
    exercise(
        a,
        "receiptnote",
        &receipt("UPI ref 42"),
        &receipt("Other"),
        None,
        None,
        |s| {
            s.owner
                .as_ref()
                .is_some_and(|o| o.book.receipts.iter().any(|r| r.note == "UPI ref 42"))
        },
    );
}

fn contact(id: Option<&str>, name: &str) -> alm_core::confirmation::owner_billing::CustomerContact {
    alm_core::confirmation::owner_billing::CustomerContact {
        id: id.map(str::to_owned),
        name: name.into(),
        ..Default::default()
    }
}

/// DEC-042: the Owner renames a customer with a GSTIN and an opening in one request, and the
/// customer's bill takes the name; a form opened under a name the customer no longer has is
/// stale, another customer's name refused, and a bill under the old name stale after it.
pub fn edit_customer<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let (id, name) = w.customer.clone();
    let twin = state(a)
        .1
        .customers
        .iter()
        .find(|c| c.id != id)
        .expect("another customer")
        .name
        .clone();
    setup(a, "editcustomer", "bill", &sale(&w, 171, 1, w.sell));
    let edit = |was: &str, to: &str| {
        Intent::SaveCustomer(alm_core::confirmation::owner_billing::CustomerContact {
            was: Some(was.into()),
            gstin: Some("27AAAPL1234C1ZV".into()),
            opening: Some(money(5_000)),
            ..contact(Some(&id), to)
        })
    };
    exercise(
        a,
        "editcustomer",
        &edit(&name, "Conformance Renamed"),
        &edit(&name, "Conformance Other"),
        Some(&edit("Conformance Elsewhere", "Conformance Renamed")),
        Some(&edit(&name, &twin)),
        |s| {
            s.customers.iter().any(|c| {
                c.id == id && c.name == "Conformance Renamed" && c.gstin == "27AAAPL1234C1ZV"
            }) && sale_of(s, 171).is_some_and(|x| x.customer == "Conformance Renamed")
        },
    );
    let before = state(a);
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("editcustomer", "oldname"),
            &sale(&w, 172, 1, w.sell)
        ),
        Err(AuthorityError::StaleReview),
        "a bill under the old name is stale"
    );
    assert_eq!(state(a), before, "the stale bill left no effect");
}

/// DEC-042: the Owner deletes a customer with nothing owed, who leaves the customer rows; one
/// with an advance is refused.
pub fn delete_customer<A: SalesAuthority>(a: &mut A) {
    let mut new = |tag: &str, name: &str| {
        let outcome = setup(
            a,
            "deletecustomer",
            tag,
            &Intent::SaveCustomer(contact(None, name)),
        );
        format!("cust-{}", created(outcome))
    };
    let leaving = new("leaving", "Conformance Leaving");
    let owed = new("owed", "Conformance Advance");
    setup(
        a,
        "deletecustomer",
        "advance",
        &Intent::RecordReceipt {
            customer: owed.clone(),
            date: day(),
            amount: money(1_000),
            online: false,
            note: String::new(),
        },
    );
    let delete = |id: &str| Intent::DeleteCustomer { id: id.to_owned() };
    exercise(
        a,
        "deletecustomer",
        &delete(&leaving),
        &delete(&owed),
        None,
        Some(&delete(&owed)),
        |s| !s.customers.iter().any(|c| c.id == leaving),
    );
}

fn cash(amount: i64) -> CashBookAmounts {
    CashBookAmounts {
        cash: money(amount),
        ..CashBookAmounts::ZERO
    }
}

pub fn save_cash_day<A: SalesAuthority>(a: &mut A) {
    let n = state(a).1.cash_days.len();
    exercise(
        a,
        "cashday",
        &Intent::SaveCashDay {
            id: None,
            date: day(),
            amounts: cash(2_500),
            notes: None,
        },
        &Intent::SaveCashDay {
            id: None,
            date: day(),
            amounts: cash(2_600),
            notes: None,
        },
        None,
        Some(&Intent::SaveCashDay {
            id: Some(999_999),
            date: day(),
            amounts: cash(2_500),
            notes: None,
        }),
        |s| s.cash_days.len() == n + 1,
    );
}

/// Cash Book notes (HTML `goodsDesc`, `miscDesc`): saved trimmed with a new day, kept by an
/// edit from before them, changed and cleared by an edit with them, in the Owner's rows and
/// book; a Manager's close of an earlier day stays refused.
pub fn cash_day_notes<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::manual_cashbook::CashDayNotes;
    let notes = |goods: &str, misc: &str| {
        Some(CashDayNotes {
            goods: goods.into(),
            misc: misc.into(),
        })
    };
    let n = state(a).1.cash_days.len();
    exercise(
        a,
        "cashnotes",
        &Intent::SaveCashDay {
            id: None,
            date: day(),
            amounts: cash(2_500),
            notes: notes(" Water Sure ", "Polythene"),
        },
        &Intent::SaveCashDay {
            id: None,
            date: day(),
            amounts: cash(2_500),
            notes: notes("Other", ""),
        },
        None,
        None,
        |s| s.cash_days.len() == n + 1,
    );
    let (_, s) = state(a);
    let row = s.cash_days.last().unwrap().clone();
    assert_eq!(
        (row.notes.goods.as_str(), row.notes.misc.as_str()),
        ("Water Sure", "Polythene")
    );
    let book = s
        .owner
        .as_ref()
        .unwrap()
        .book
        .cash_days
        .last()
        .unwrap()
        .clone();
    assert_eq!(book.notes, row.notes);
    // An edit from before the notes leaves them; one with them changes them.
    let edit = |notes| Intent::SaveCashDay {
        id: Some(row.id),
        date: day(),
        amounts: cash(2_700),
        notes,
    };
    assert_eq!(
        a.submit(Role::Owner, &req("cashnotes", "old"), &edit(None)),
        Ok(Outcome::Done)
    );
    let (_, s) = state(a);
    assert_eq!(s.cash_days.last().unwrap().notes, row.notes);
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("cashnotes", "clear"),
            &edit(notes("", "Tea"))
        ),
        Ok(Outcome::Done)
    );
    let (_, s) = state(a);
    let after = &s.cash_days.last().unwrap().notes;
    assert_eq!((after.goods.as_str(), after.misc.as_str()), ("", "Tea"));
}

pub fn delete_cash_day<A: SalesAuthority>(a: &mut A) {
    setup(
        a,
        "cashdel",
        "setup",
        &Intent::SaveCashDay {
            id: None,
            date: day(),
            amounts: cash(2_500),
            notes: None,
        },
    );
    let (_, s) = state(a);
    let id = s.cash_days.last().unwrap().id;
    let n = s.cash_days.len();
    exercise(
        a,
        "cashdel",
        &Intent::DeleteCashDay { id },
        &Intent::DeleteCashDay { id: id + 1 },
        None,
        Some(&Intent::DeleteCashDay { id: 999_999 }),
        |s| s.cash_days.len() == n - 1,
    );
}

fn product(id: u64, new: bool, item: &str, sell: i64) -> ProductTerms {
    ProductTerms {
        id,
        new,
        item: item.into(),
        brand: "Conformance Co".into(),
        buy: money(3_000),
        sell: money(sell),
        reorder: Some(6),
        reviewed: None,
        pack: None,
        label: None,
        tax: None,
        costs: None,
    }
}

pub fn add_product<A: SalesAuthority>(a: &mut A) {
    exercise(
        a,
        "product-new",
        &Intent::SaveProduct(product(777, true, "Conformance Orange", 4_500)),
        &Intent::SaveProduct(product(777, true, "Conformance Orange", 4_600)),
        None,
        Some(&Intent::SaveProduct(product(777, true, "  ", 4_500))),
        |s| {
            s.products
                .iter()
                .any(|p| p.id == 777 && p.sell == money(4_500) && p.reorder_level == 6)
        },
    );
}

pub fn edit_product<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let edit = |sell: i64, reviewed: (Money, Money)| {
        Intent::SaveProduct(ProductTerms {
            id: w.product,
            new: false,
            item: w.item.clone(),
            brand: w.brand.clone(),
            buy: w.buy,
            sell: money(sell),
            reorder: None,
            reviewed: Some(reviewed),
            pack: None,
            label: None,
            tax: None,
            costs: None,
        })
    };
    let current = (w.buy, w.sell);
    let target = w.sell.minor_units() + 100;
    let mut blank = product(w.product, false, "", target);
    blank.reviewed = Some(current);
    exercise(
        a,
        "product-edit",
        &edit(target, current),
        &edit(target + 100, current),
        Some(&edit(target, (w.buy, money(w.sell.minor_units() + 1)))),
        Some(&Intent::SaveProduct(blank)),
        |s| {
            s.products
                .iter()
                .any(|p| p.id == w.product && p.sell == money(target))
        },
    );
}

/// Products' GST %, Cess %, HSN, Avg Cost and Opening Stock Cost (HTML `editProduct`), Owner
/// only: the overrides and costs land in the Owner book, blank tax is automatic, an opening cost
/// not sent leaves the opening stock's, 0 makes it the average or the buy price, and a negative
/// cost is refused with nothing changed.
pub fn product_tax_and_costs<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::{ProductCosts, ProductTaxOverrides};
    let w = world(a);
    let save = |tax: ProductTaxOverrides, costs: ProductCosts| {
        Intent::SaveProduct(ProductTerms {
            id: w.product,
            new: false,
            item: w.item.clone(),
            brand: w.brand.clone(),
            buy: w.buy,
            sell: w.sell,
            reorder: Some(6),
            reviewed: Some((w.buy, w.sell)),
            pack: None,
            label: None,
            tax: Some(tax),
            costs: Some(costs),
        })
    };
    let tax = ProductTaxOverrides {
        gst_rate: Some(1_250),
        cess: Some(100),
        hsn: Some("2202 99".into()),
    };
    let costs = ProductCosts {
        average: Some(money(4_321)),
        opening: Some(money(2_222)),
    };
    let product = |s: &ProjectionSnapshot| {
        s.owner
            .as_ref()
            .unwrap()
            .book
            .products
            .iter()
            .find(|p| p.id == w.product)
            .cloned()
            .unwrap()
    };
    let average = |s: &ProjectionSnapshot| {
        s.owner
            .as_ref()
            .unwrap()
            .book
            .purchasing
            .costs
            .iter()
            .find(|(id, _)| *id == w.product)
            .map(|(_, avg)| *avg)
    };
    exercise(
        a,
        "product-tax",
        &save(tax.clone(), costs),
        &save(tax.clone(), ProductCosts::default()),
        None,
        Some(&save(
            tax.clone(),
            ProductCosts {
                average: Some(money(-1)),
                opening: None,
            },
        )),
        |s| average(s) == Some(money(4_321)),
    );
    let (_, s) = state(a);
    let details = product(&s).details.unwrap();
    assert_eq!(
        (details.gst_rate, details.cess, details.hsn.as_deref()),
        (Some(1_250), Some(100), Some("2202 99"))
    );
    let opening = |s: &ProjectionSnapshot| {
        let mut costs: Vec<_> = product(s)
            .lots
            .iter()
            .filter(|lot| lot.date.is_none() && lot.piece_qty > 0)
            .map(|lot| lot.unit_cost)
            .collect();
        costs.dedup();
        costs
    };
    assert_eq!(opening(&s), [Some(money(2_222))]);

    // Not sent: automatic tax, no average (the buy price stands in), the opening cost left.
    let blank = save(ProductTaxOverrides::default(), ProductCosts::default());
    assert_eq!(
        a.submit(Role::Owner, &req("product-tax", "blank"), &blank),
        Ok(Outcome::Done)
    );
    let (_, s) = state(a);
    let details = product(&s).details.unwrap();
    assert_eq!(
        (details.gst_rate, details.cess, details.hsn),
        (None, None, None)
    );
    assert_eq!(average(&s), None);
    assert_eq!(opening(&s), [Some(money(2_222))]);

    for (tag, average, cost) in [("auto", 4_321, money(4_321)), ("auto-buy", 0, w.buy)] {
        let costs = ProductCosts {
            average: Some(money(average)),
            opening: Some(money(0)),
        };
        let automatic = save(ProductTaxOverrides::default(), costs);
        assert_eq!(
            a.submit(Role::Owner, &req("product-tax", tag), &automatic),
            Ok(Outcome::Done)
        );
        assert_eq!(opening(&state(a).1), [Some(cost)], "{tag}");
    }
}

/// `renameProductRefs` (L734-750): the Owner's rename takes the product's Godown row along; a
/// row of the new name is one row with it.
pub fn rename_product_godown<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let named = |item: &str| {
        Intent::SaveProduct(ProductTerms {
            item: item.into(),
            brand: w.brand.clone(),
            buy: w.buy,
            sell: w.sell,
            reviewed: Some((w.buy, w.sell)),
            ..product(w.product, false, item, 0)
        })
    };
    let row = |item: &str, cases: &str, note: &str| Intent::SaveGodown {
        item: item.into(),
        cases: cases.into(),
        note: note.into(),
    };
    let rows = |s: &ProjectionSnapshot| -> Vec<(String, u32, String)> {
        s.godown
            .iter()
            .filter(|row| row.item.contains("Conformance") || row.item == w.item)
            .map(|row| {
                let cases = row.cases.whole().unwrap();
                (row.item.clone(), cases, row.note.clone())
            })
            .collect()
    };
    setup(a, "rename", "row", &row(&w.item, "7", "back rack"));
    exercise(
        a,
        "rename",
        &named("Conformance Mango"),
        &named("Conformance Guava"),
        None,
        Some(&named(" ")),
        |s| rows(s) == [("Conformance Mango".to_owned(), 7, "back rack".to_owned())],
    );
    setup(
        a,
        "rename",
        "other",
        &row("conformance guava", "5", "front"),
    );
    setup(a, "rename", "joined", &named("Conformance Guava"));
    assert_eq!(
        rows(&state(a).1),
        [(
            "Conformance Guava".to_owned(),
            12,
            "front, back rack".to_owned()
        )]
    );
}

pub fn delete_product<A: SalesAuthority>(a: &mut A) {
    setup(
        a,
        "product-del",
        "setup",
        &Intent::SaveProduct(product(778, true, "Conformance Grape", 3_000)),
    );
    exercise(
        a,
        "product-del",
        &Intent::DeleteProduct { id: 778 },
        &Intent::DeleteProduct { id: 779 },
        None,
        Some(&Intent::DeleteProduct { id: 99_999 }),
        |s| !s.products.iter().any(|p| p.id == 778),
    );
    // A product on a posted bill is refused, with no effect.
    let w = world(a);
    setup(a, "product-del", "sale", &sale(&w, 131, 1, w.sell));
    let before = state(a);
    assert!(
        a.submit(
            Role::Owner,
            &req("product-del", "sold"),
            &Intent::DeleteProduct { id: w.product }
        )
        .is_err()
    );
    assert_eq!(state(a), before);
}

pub fn add_supplier<A: SalesAuthority>(a: &mut A) {
    let outcome = exercise(
        a,
        "supplier",
        &Intent::AddSupplier {
            name: "Conformance Traders".into(),
            mobile: String::new(),
            note: String::new(),
        },
        &Intent::AddSupplier {
            name: "Other Traders".into(),
            mobile: String::new(),
            note: String::new(),
        },
        None,
        Some(&Intent::AddSupplier {
            name: " ".into(),
            mobile: String::new(),
            note: String::new(),
        }),
        |s| s.suppliers.iter().any(|x| x.name == "Conformance Traders"),
    );
    let id = created(outcome);
    assert!(state(a).1.suppliers.iter().any(|x| x.id == id));
}

/// Suppliers' Mobile and Note / Area, Edit with its rename, and Delete (HTML `editSupplier`
/// L10433-10512, `renameSupplierRefs` L757-774), Owner only; nothing changes on a refusal.
pub fn supplier_contacts<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let add = |name: &str, mobile: &str, note: &str| Intent::AddSupplier {
        name: name.into(),
        mobile: mobile.into(),
        note: note.into(),
    };
    let edit = |id: u64, name: &str, mobile: &str, note: &str| Intent::EditSupplier {
        id,
        name: name.into(),
        mobile: mobile.into(),
        note: note.into(),
    };
    let supplier =
        |s: &ProjectionSnapshot, id: u64| s.suppliers.iter().find(|x| x.id == id).cloned().unwrap();
    let book_entry = |s: &ProjectionSnapshot, id: u64| {
        s.owner
            .as_ref()
            .unwrap()
            .book
            .purchasing
            .suppliers
            .iter()
            .find(|x| x.id == id)
            .cloned()
            .unwrap()
    };
    let columns = |s: &ProjectionSnapshot| {
        s.owner
            .as_ref()
            .unwrap()
            .book
            .purchasing
            .price_suppliers
            .clone()
    };

    let id = created(exercise(
        a,
        "supplier-contact",
        &add("Contact Traders", " 98765 43210 ", "Sadar Bazar"),
        &add("Contact Traders", "1", ""),
        None,
        Some(&add(" ", "98765 43210", "")),
        |s| s.suppliers.iter().any(|x| x.name == "Contact Traders"),
    ));
    let before = state(a);
    assert!(
        matches!(
            a.submit(
                Role::Owner,
                &req("supplier-contact", "taken"),
                &add("contact TRADERS", "", "")
            ),
            Err(AuthorityError::Rejected(_))
        ),
        "a listed name, ignoring case"
    );
    assert_eq!(state(a), before);
    let (_, s) = state(a);
    let row = supplier(&s, id);
    assert_eq!(
        (row.mobile.as_str(), row.note.as_str(), row.deleted),
        ("98765 43210", "Sadar Bazar", false)
    );
    assert_eq!(book_entry(&s, id).mobile, "98765 43210");
    assert!(columns(&s).contains(&id));

    // A purchase order and a quote under the name, then Edit renames both.
    let po = created(
        a.submit(
            Role::Owner,
            &req("supplier-contact", "po"),
            &purchase(&w, Some("Contact Traders"), 4),
        )
        .unwrap(),
    );
    a.submit(
        Role::Owner,
        &req("supplier-contact", "quote"),
        &Intent::SetSupplierPrices {
            product: w.product,
            rates: vec![(id, Some(money(2_222)))],
        },
    )
    .unwrap();
    let rename = edit(id, "Contact & Sons", "", "Old Market");
    assert_eq!(
        a.submit(
            Role::Manager,
            &req("supplier-contact", "edit-manager"),
            &rename
        ),
        Err(AuthorityError::Denied)
    );
    let before = state(a);
    for (n, refused) in [
        edit(id, " ", "", ""),
        edit(
            id,
            &supplier(&before.1, w.supplier).name.to_uppercase(),
            "",
            "",
        ),
        edit(99_999, "Nobody", "", ""),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(
            matches!(
                a.submit(
                    Role::Owner,
                    &req("supplier-contact", &format!("edit-refused-{n}")),
                    &refused
                ),
                Err(AuthorityError::Rejected(_))
            ),
            "{refused:?}"
        );
        assert_eq!(state(a), before, "{refused:?} changed nothing");
    }
    assert_eq!(
        a.submit(Role::Owner, &req("supplier-contact", "edit"), &rename),
        Ok(Outcome::Done)
    );
    assert_eq!(
        a.submit(Role::Owner, &req("supplier-contact", "edit"), &rename),
        Ok(Outcome::Done),
        "a retry replays"
    );
    let (_, s) = state(a);
    let row = supplier(&s, id);
    assert_eq!(
        (row.name.as_str(), row.mobile.as_str(), row.note.as_str()),
        ("Contact & Sons", "", "Old Market")
    );
    let owner = s.owner.as_ref().unwrap();
    assert_eq!(
        owner
            .purchase_orders
            .iter()
            .find(|o| o.id == po)
            .unwrap()
            .supplier,
        "Contact & Sons"
    );
    assert!(
        owner
            .supplier_prices
            .contains(&(w.product, id, money(2_222)))
    );
    assert!(
        owner
            .book
            .purchasing
            .quotes
            .iter()
            .any(|(p, q)| *p == w.product
                && q.contains(&("Contact & Sons".to_owned(), money(2_222))))
    );

    // Delete keeps the order and, while quoted, the price column.
    let delete = Intent::DeleteSupplier { id };
    assert_eq!(
        a.submit(
            Role::Manager,
            &req("supplier-contact", "del-manager"),
            &delete
        ),
        Err(AuthorityError::Denied)
    );
    assert_eq!(
        a.submit(Role::Owner, &req("supplier-contact", "del"), &delete),
        Ok(Outcome::Done)
    );
    let (_, s) = state(a);
    let row = supplier(&s, id);
    assert!(row.deleted && row.mobile.is_empty() && row.note.is_empty());
    assert!(book_entry(&s, id).deleted);
    assert!(columns(&s).contains(&id), "quoted: its column stays");
    assert!(
        s.owner
            .as_ref()
            .unwrap()
            .purchase_orders
            .iter()
            .any(|o| o.id == po)
    );
    let before = state(a);
    for (n, refused) in [delete.clone(), edit(id, "Again", "", "")]
        .into_iter()
        .enumerate()
    {
        assert!(matches!(
            a.submit(
                Role::Owner,
                &req("supplier-contact", &format!("gone-{n}")),
                &refused
            ),
            Err(AuthorityError::Rejected(_))
        ));
        assert_eq!(state(a), before);
    }

    // Adding the name again lists the same supplier with the new contact.
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("supplier-contact", "again"),
            &add("contact & sons", "9", "")
        ),
        Ok(Outcome::Created(id))
    );
    let (_, s) = state(a);
    let row = supplier(&s, id);
    assert_eq!(
        (row.name.as_str(), row.mobile.as_str(), row.deleted),
        ("Contact & Sons", "9", false)
    );

    // Without quotes, a deleted supplier loses its column; a purchase order lists it again.
    a.submit(
        Role::Owner,
        &req("supplier-contact", "unquote"),
        &Intent::SetSupplierPrices {
            product: w.product,
            rates: vec![(id, None)],
        },
    )
    .unwrap();
    a.submit(Role::Owner, &req("supplier-contact", "del2"), &delete)
        .unwrap();
    let (_, s) = state(a);
    assert!(!columns(&s).contains(&id));
    a.submit(
        Role::Owner,
        &req("supplier-contact", "po2"),
        &purchase(&w, Some("Contact & Sons"), 2),
    )
    .unwrap();
    let (_, s) = state(a);
    let row = supplier(&s, id);
    assert_eq!((row.deleted, row.mobile.as_str()), (false, ""));
}

pub fn set_supplier_prices<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let (product, supplier) = (w.product, w.supplier);
    let quotes = |rates: Vec<(u64, Option<Money>)>| Intent::SetSupplierPrices { product, rates };
    exercise(
        a,
        "quotes",
        &quotes(vec![(supplier, Some(money(2_951)))]),
        &quotes(vec![(supplier, Some(money(2_961)))]),
        None,
        // Atomic: the valid first quote must not survive the unknown second supplier.
        Some(&quotes(vec![
            (supplier, Some(money(2_951))),
            (99_999, Some(money(1))),
        ])),
        |s| {
            s.owner.as_ref().is_some_and(|o| {
                o.supplier_prices
                    .contains(&(product, supplier, money(2_951)))
            })
        },
    );
}

fn purchase(w: &World, supplier: Option<&str>, ordered: u32) -> Intent {
    Intent::SavePurchaseOrder(PurchaseOrderTerms {
        supplier: supplier.map(|name| (None, name.into())),
        date: Some(day()),
        note: String::new(),
        lines: vec![PurchaseLineTerms {
            item: w.item.clone(),
            product: Some(w.product),
            ordered: ordered.into(),
            rate: money(3_600),
        }],
    })
}

pub fn save_purchase_order<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let n = state(a).1.owner.unwrap().purchase_orders.len();
    let outcome = exercise(
        a,
        "po",
        &purchase(&w, Some("Conformance Depot"), 10),
        &purchase(&w, Some("Conformance Depot"), 11),
        None,
        Some(&purchase(&w, None, 10)),
        |s| {
            s.owner
                .as_ref()
                .is_some_and(|o| o.purchase_orders.len() == n + 1)
        },
    );
    let id = created(outcome);
    let (_, s) = state(a);
    let order = s
        .owner
        .unwrap()
        .purchase_orders
        .into_iter()
        .find(|o| o.id == id)
        .unwrap();
    assert_eq!(
        (order.lines[0].ordered, order.lines[0].remaining),
        (10.into(), 10.into())
    );
}

/// E3: the PO form saved over a Pending order opened at its edits count; a stale count is a stale
/// review, a form without a supplier is refused, and the count rises to 1 and is in the book.
pub fn edit_purchase_order<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let po = created(setup(
        a,
        "po-edit",
        "setup",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    let edit = |edits: u64, supplier: Option<&str>, ordered: u32| {
        let Intent::SavePurchaseOrder(terms) = purchase(&w, supplier, ordered) else {
            unreachable!("a purchase order");
        };
        Intent::EditPurchaseOrder { po, edits, terms }
    };
    let order = |s: &ProjectionSnapshot| {
        s.owner
            .as_ref()
            .unwrap()
            .book
            .purchasing
            .orders
            .iter()
            .find(|o| o.id == po)
            .cloned()
            .unwrap()
    };
    exercise(
        a,
        "po-edit",
        &edit(0, Some("Conformance Wholesale"), 12),
        &edit(0, Some("Conformance Wholesale"), 13),
        Some(&edit(1, Some("Conformance Wholesale"), 12)),
        Some(&edit(0, None, 12)),
        |s| order(s).lines[0].ordered == 12,
    );
    let edited = order(&state(a).1);
    assert_eq!(
        (edited.supplier_name.as_str(), edited.edits),
        ("Conformance Wholesale", 1)
    );
}

/// E5: an order received on is deleted, the Owner's alone; another count is a stale review, an
/// unknown order is refused, and the goods it received leave stock.
pub fn delete_purchase_order<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let po = created(setup(
        a,
        "po-delete",
        "setup",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    setup(a, "po-delete", "receive", &receive(po, 4, 10));
    let stock = stock_of(&state(a).1, w.product).unwrap();
    let edits = |s: &ProjectionSnapshot| {
        (s.owner.as_ref().unwrap().book.purchasing.orders.iter())
            .find(|o| o.id == po)
            .map_or(0, |o| o.edits)
    };
    let count = edits(&state(a).1);
    exercise(
        a,
        "po-delete",
        &Intent::DeletePurchaseOrder { po, edits: count },
        &Intent::DeletePurchaseOrder {
            po,
            edits: count + 9,
        },
        Some(&Intent::DeletePurchaseOrder {
            po,
            edits: count + 1,
        }),
        Some(&Intent::DeletePurchaseOrder {
            po: po + 1_000,
            edits: 0,
        }),
        |s| {
            (s.owner.as_ref().unwrap().book.purchasing.orders.iter())
                .any(|o| o.id == po && o.deleted)
        },
    );
    assert_eq!(stock_of(&state(a).1, w.product), Some(stock - 4));
}

fn receive(po: u64, quantity: u32, remaining: u32) -> Intent {
    Intent::ReceivePurchaseOrder {
        po,
        date: Some(day()),
        today: day(),
        lines: vec![(quantity.into(), money(3_500))],
        remaining: vec![remaining.into()],
    }
}

/// `(received, remaining)` of the order's first line.
fn order_line(s: &ProjectionSnapshot, po: u64) -> Option<(Quantity, Quantity)> {
    let owner = s.owner.as_ref()?;
    let order = owner.purchase_orders.iter().find(|o| o.id == po)?;
    order.lines.first().map(|l| (l.received, l.remaining))
}

pub fn receive_purchase_order<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let po = created(setup(
        a,
        "receive",
        "setup",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    let (product, on_hand) = (w.product, w.on_hand);
    exercise(
        a,
        "receive",
        &receive(po, 4, 10),
        &receive(po, 5, 10),
        Some(&receive(po, 4, 9)),
        Some(&receive(po, 0, 10)),
        |s| {
            order_line(s, po) == Some((4.into(), 6.into()))
                && stock_of(s, product) == Some(on_hand + 4)
        },
    );
}

/// Where each lot came from and the pieces first put in it (DEC-042, HTML `lotsMapAll`): the
/// opening stock; each receipt, by its order, line and the line's receipt; a count that finds
/// more, a lot at the shortage's cost that day (the buy price the receipts set).
pub fn lot_sources<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::LotSource;
    let w = world(a);
    let product = |a: &A| {
        state(a)
            .1
            .owner
            .unwrap()
            .book
            .products
            .into_iter()
            .find(|p| p.id == w.product)
            .unwrap()
    };
    let opening = product(a);
    assert_eq!(
        (opening.lots[0].date, opening.lots[0].source),
        (None, Some(LotSource::Opening))
    );
    let po = created(setup(
        a,
        "lots",
        "po",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    setup(a, "lots", "first", &receive(po, 4, 10));
    setup(a, "lots", "second", &receive(po, 2, 6));
    let received = product(a);
    let pack = received.pack_size;
    let receipts: Vec<_> = received.lots[opening.lots.len()..]
        .iter()
        .map(|l| (l.source, l.first, l.unit_cost))
        .collect();
    assert_eq!(
        receipts,
        [
            (
                Some(LotSource::Receipt {
                    order: po,
                    line: 0,
                    receipt: 0
                }),
                Some(4 * pack),
                Some(money(3_500))
            ),
            (
                Some(LotSource::Receipt {
                    order: po,
                    line: 0,
                    receipt: 1
                }),
                Some(2 * pack),
                Some(money(3_500))
            ),
        ]
    );
    let packets = received.stock;
    let target = (packets + 2) * i64::from(pack);
    setup(
        a,
        "lots",
        "count",
        &Intent::CountStock {
            product: w.product,
            counted: packets + 2,
            fridge: None,
            date: day(),
            reason: Some("count".into()),
            note: None,
            on_hand: packets,
            loose: Some(0),
            on_hand_pieces: Some(received.piece_qty),
            pack: Some(pack),
        },
    );
    let counted = product(a);
    let found = counted.lots.last().unwrap();
    assert_eq!(
        (found.source, found.first, found.unit_cost, found.date),
        (
            Some(LotSource::Count),
            Some(u32::try_from(target - received.piece_qty).unwrap()),
            Some(money(3_500)),
            Some(day())
        )
    );
}

pub fn close_purchase_order<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let po = created(setup(
        a,
        "close",
        "setup",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    setup(a, "close", "receive", &receive(po, 4, 10));
    exercise(
        a,
        "close",
        &Intent::ClosePurchaseOrder {
            po,
            remaining: vec![6.into()],
        },
        &Intent::ClosePurchaseOrder {
            po,
            remaining: vec![5.into()],
        },
        Some(&Intent::ClosePurchaseOrder {
            po,
            remaining: vec![10.into()],
        }),
        Some(&Intent::ClosePurchaseOrder {
            po: 999,
            remaining: vec![6.into()],
        }),
        |s| order_line(s, po) == Some((4.into(), 0.into())),
    );
}

fn crate_terms(w: &World, id: Option<u64>, price: i64, components: bool) -> Intent {
    Intent::SaveCrate(CrateTerms {
        id,
        name: "Conformance Crate".into(),
        price: money(price),
        components: if components {
            vec![(w.product, 2.into(), false)]
        } else {
            Vec::new()
        },
    })
}

pub fn save_crate<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let id = created(exercise(
        a,
        "crate",
        &crate_terms(&w, None, 40_000, true),
        &crate_terms(&w, None, 41_000, true),
        None,
        Some(&crate_terms(&w, None, 40_000, false)),
        |s| s.crates.iter().any(|c| c.name == "Conformance Crate"),
    ));
    let (_, s) = state(a);
    assert!(
        s.crates
            .iter()
            .any(|c| c.id == id && c.price == money(40_000))
    );
    // L10316: a crate without a name is called Crate, in the log too.
    let Intent::SaveCrate(terms) = crate_terms(&w, None, 42_000, true) else {
        unreachable!("crate_terms() saves a crate")
    };
    let unnamed = Intent::SaveCrate(CrateTerms {
        name: "  ".into(),
        ..terms
    });
    let id = created(setup(a, "crate", "unnamed", &unnamed));
    let (_, s) = state(a);
    assert!(s.crates.iter().any(|c| c.id == id && c.name == "Crate"));
    let activity = &s.owner.as_ref().unwrap().book.activity;
    assert!(
        activity
            .iter()
            .any(|entry| entry.kind == "crate-save" && entry.subject == "Crate")
    );
}

fn crate_sale(w: &World, template: u64, draft: u64, quantity: u32, rate: i64) -> Intent {
    Intent::SellCrate(alm_sync::CrateSale {
        draft: alm_core::DraftId::new(draft),
        template,
        quantity: quantity.into(),
        customer: w.customer.clone(),
        date: day(),
        paid: money(20_000),
        rate: money(rate),
        components: vec![(w.product, 2.into(), false)],
        mode: alm_core::confirmation::PaymentMode::Cash,
        note: String::new(),
    })
}

/// A crate sold from a saved template takes each component's packets from stock.
pub fn sell_crate<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let template = created(setup(
        a,
        "cratesale",
        "template",
        &crate_terms(&w, None, 40_000, true),
    ));
    let (product, on_hand) = (w.product, w.on_hand);
    let outcome = exercise(
        a,
        "cratesale",
        &crate_sale(&w, template, 151, 1, 40_000),
        &crate_sale(&w, template, 151, 2, 40_000),
        Some(&crate_sale(&w, template, 152, 1, 41_000)),
        Some(&refused_terms(crate_sale(&w, template, 153, 1, 40_000))),
        |s| stock_of(s, product) == Some(on_hand - 2),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!(
        (receipt.draft, receipt.quantity, receipt.total),
        (alm_core::DraftId::new(151), 2, money(40_000))
    );
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("cratesale", "again"),
            &crate_sale(&w, template, 151, 1, 40_000)
        ),
        Err(AuthorityError::AlreadyPosted)
    );
}

/// A crate whose component is sold by the piece, for a product without checkout terms: each
/// piece is one packet (`linePackets`: `packetQty || 1`), alone and beside an item line.
pub fn sell_piece_crate<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let template = created(setup(
        a,
        "piececrate",
        "template",
        &Intent::SaveCrate(CrateTerms {
            id: None,
            name: "Piece Crate".into(),
            price: money(9_000),
            components: vec![(w.product, 3.into(), true)],
        }),
    ));
    let (product, on_hand) = (w.product, w.on_hand);
    let piece_sale = |draft: u64, quantity: u32| {
        Intent::SellCrate(alm_sync::CrateSale {
            draft: alm_core::DraftId::new(draft),
            template,
            quantity: quantity.into(),
            customer: w.customer.clone(),
            date: day(),
            paid: money(0),
            rate: money(9_000),
            components: vec![(w.product, 3.into(), true)],
            mode: alm_core::confirmation::PaymentMode::Cash,
            note: String::new(),
        })
    };
    let outcome = exercise(
        a,
        "piececrate",
        &piece_sale(181, 2),
        &piece_sale(181, 1),
        None,
        Some(&refused_terms(piece_sale(182, 1))),
        |s| stock_of(s, product) == Some(on_hand - 6),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!((receipt.quantity, receipt.total), (6, money(18_000)));
    let Intent::PostSale(mut mixed) = sale(&w, 183, 1, w.sell) else {
        unreachable!("a sale")
    };
    mixed.draft.add_crate_row(
        alm_core::CrateRow::new(
            std::num::NonZeroU32::MIN,
            vec![alm_core::CrateComponent::new(
                ProductId::new(w.product),
                std::num::NonZeroU32::new(2).unwrap(),
                alm_core::SaleUnit::Piece,
            )],
        )
        .with_price("Piece Crate".into(), money(9_000)),
    );
    let Outcome::Sale(receipt) = setup(a, "piececrate", "mixed", &Intent::PostSale(mixed)) else {
        panic!("a sale receipt")
    };
    assert_eq!(
        (receipt.quantity, receipt.total),
        (3, money(w.sell.minor_units() + 9_000))
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand - 9));
}

pub const LEGACY_A: &[u8] = include_bytes!("../../../alm-core/tests/legacy/rehearsal-a.json");
pub const LEGACY_B: &[u8] = include_bytes!("../../../alm-core/tests/legacy/rehearsal-b.json");
pub const LEGACY_SCHEMA3: &[u8] =
    include_bytes!("../../../alm-core/tests/legacy/schema3-authority.json");

pub fn legacy_plan(file: &[u8]) -> Intent {
    let (_, plan) = alm_core::legacy::import::plan_file(file).unwrap();
    Intent::ImportLegacy(Box::new(plan))
}

fn legacy(s: &ProjectionSnapshot) -> alm_core::legacy::import::LegacyImports {
    s.owner
        .as_ref()
        .map(|o| o.book.legacy.clone())
        .unwrap_or_default()
}

pub fn import_legacy_schema3<A: SalesAuthority>(a: &mut A) {
    let outcome = exercise(
        a,
        "legacyschema3",
        &legacy_plan(LEGACY_SCHEMA3),
        &legacy_plan(LEGACY_A),
        None,
        None,
        |s| !legacy(s).records.is_empty(),
    );
    assert_eq!(outcome, Outcome::Created(1));
    let imported = legacy(&state(a).1);
    assert_eq!(
        imported.manifests[0].count(alm_core::legacy::import::EntryStatus::Quarantined),
        4
    );
}

/// A synthetic backup with stock below zero (DEC-041): sold past its opening, counted lower.
const LEGACY_BELOW_ZERO: &[u8] = br#"{
  "meta": {"schema": 3, "name": "Synthetic below zero"},
  "customers": [{"id": "c_cust", "name": "Synthetic Customer"}],
  "products": [
    {"id": "p_lime", "item": "Synthetic Short Lime", "packetQty": 1, "buyRate": 70, "sellRate": 120},
    {"id": "p_soda", "item": "Synthetic Short Soda", "packetQty": 12, "buyRate": 38, "sellRate": 62.5}
  ],
  "stock": {"p_lime": {"opening": 2, "fridge": 1}, "p_soda": {"opening": -2}},
  "sales": [
    {"id": "b_1", "no": 1, "date": "2026-01-02", "customerId": "c_cust",
     "customerName": "Synthetic Customer", "total": 600, "paid": 0,
     "items": [{"item": "Synthetic Short Lime", "pid": "p_lime", "qty": 5, "rate": 120, "amount": 600}]}
  ],
  "stockLog": [
    {"id": "adj_1", "date": "2026-01-03", "key": "p_lime", "pid": "p_lime",
     "item": "Synthetic Short Lime", "from": -3, "to": -4, "delta": -1,
     "reason": "Count correction", "note": "", "eff": true}
  ]
}"#;

/// The backup imports whole and its stock lines reconcile; the shop's own stock does not move.
pub fn import_legacy_below_zero<A: SalesAuthority>(a: &mut A) {
    use alm_core::legacy::{LineStatus, live_numbers, reconcile};
    let (backup, plan) = alm_core::legacy::import::plan_file(LEGACY_BELOW_ZERO).unwrap();
    assert!(plan.quarantine.is_empty(), "{:?}", plan.quarantine);
    let stock = state(a).1.stock;
    let outcome = exercise(
        a,
        "legacybelow",
        &Intent::ImportLegacy(Box::new(plan)),
        &legacy_plan(LEGACY_A),
        None,
        None,
        |s| !legacy(s).records.is_empty(),
    );
    let Outcome::Created(id) = outcome else {
        panic!("a manifest, got {outcome:?}")
    };
    let (_, s) = state(a);
    assert_eq!(s.stock, stock, "an import stores records only");
    let book = &s.owner.as_ref().expect("the Owner's book").book;
    let opening = |key: &str| {
        book.legacy
            .records
            .iter()
            .find(|r| r.kind == "stock" && r.legacy_id == key)
            .map(|r| r.body["opening"].clone())
    };
    assert_eq!(
        (opening("p_lime"), opening("p_soda")),
        (Some(2.into()), Some((-2).into()))
    );
    let report = reconcile(&backup, &book.legacy, id, live_numbers(book)).unwrap();
    let lines: Vec<_> = report
        .sections
        .iter()
        .find(|x| x.name == "Stock by item and location")
        .expect("the stock section")
        .lines
        .iter()
        .map(|l| {
            (
                l.key.as_str(),
                l.legacy.as_deref(),
                l.authority.as_deref(),
                l.status.clone(),
            )
        })
        .collect();
    let line = |key, value| (key, Some(value), Some(value), LineStatus::Match);
    assert_eq!(
        lines,
        [
            line("p_lime Synthetic Short Lime", "shop -4 · fridge 1"),
            line("p_soda Synthetic Short Soda", "shop -2 · fridge 0"),
        ]
    );
    assert!(
        report
            .sections
            .iter()
            .filter(|x| x.name != "Numbering (shown, not issued)")
            .flat_map(|x| &x.lines)
            .all(|l| !matches!(l.status, LineStatus::Unexplained(_))),
        "{report:?}"
    );
}

const LEGACY_PARTS: &[u8] = include_bytes!("../../../alm-core/tests/legacy/part-quantities.json");

/// A part quantity of an old file is imported as it is, and one that would split a piece is set
/// aside. The app before this one sets every part quantity aside, and its plan is still taken.
pub fn import_legacy_parts<A: SalesAuthority>(a: &mut A) {
    use alm_core::legacy::import::{EntryStatus, PlannedQuarantine, is_canonical, plan_file};
    use alm_core::legacy::{live_numbers, reconcile};
    let (backup, plan) = plan_file(LEGACY_PARTS).unwrap();
    let outcome = exercise(
        a,
        "legacyparts",
        &Intent::ImportLegacy(Box::new(plan)),
        &legacy_plan(LEGACY_A),
        None,
        None,
        |s| !legacy(s).records.is_empty(),
    );
    let Outcome::Created(id) = outcome else {
        panic!("a manifest, got {outcome:?}")
    };
    let (_, s) = state(a);
    let book = &s.owner.as_ref().expect("the Owner's book").book;
    let body = |kind: &str, key: &str| {
        let record = book.legacy.records.iter().find(|r| r.kind == kind);
        record
            .filter(|r| r.legacy_id == key)
            .map(|r| r.body.clone())
            .unwrap()
    };
    assert_eq!(body("sale", "s1")["items"][0]["qty"], "0.5");
    assert_eq!(body("purchase_order", "o1")["items"][0]["ordered"], "2.5");
    assert_eq!(body("godown", "g")["qty"], "2.25");
    let aside = book.legacy.manifests[0].entries.iter();
    let aside: Vec<_> = aside
        .filter(|e| e.status == EntryStatus::Quarantined)
        .map(|e| e.legacy_id.as_str())
        .collect();
    assert_eq!(aside, ["l2", "o2", "k2", "s2", "s3", "s4", "t2"]);
    let report = reconcile(&backup, &book.legacy, id, live_numbers(book)).unwrap();
    assert!(
        report.sections.iter().all(|section| {
            section.name == "Numbering (shown, not issued)"
                || section
                    .lines
                    .iter()
                    .all(|l| !matches!(l.status, alm_core::legacy::LineStatus::Unexplained(_)))
        }),
        "{report:?}"
    );

    let file = br#"{"meta":{"schema":3,"name":"Synthetic Part Shop"},"products":[],
        "godown":[{"id":"ice","item":"Synthetic Block","qty":2.25}]}"#;
    let (_, plan) = plan_file(file).unwrap();
    let mut earlier = plan.clone();
    earlier.version = "legacy-map-2".into();
    let block = earlier.records.iter().position(|r| r.legacy_id == "ice");
    let block = earlier.records.remove(block.unwrap());
    earlier.quarantine.push(PlannedQuarantine {
        kind: block.kind,
        legacy_id: block.legacy_id,
        reason: "qty 2.25 is not a whole quantity".into(),
        source: block.source,
    });
    assert!(is_canonical(&earlier));
    let held = |a: &mut A| {
        let records = legacy(&state(a).1).records;
        let block = records.into_iter().find(|r| r.legacy_id == "ice");
        block.map(|r| r.body["qty"].clone())
    };
    setup(
        a,
        "legacyparts",
        "earlier",
        &Intent::ImportLegacy(Box::new(earlier)),
    );
    assert_eq!(held(a), None);
    setup(
        a,
        "legacyparts",
        "now",
        &Intent::ImportLegacy(Box::new(plan)),
    );
    assert_eq!(held(a), Some("2.25".into()));
}

pub fn import_legacy_b<A: SalesAuthority>(a: &mut A) {
    let outcome = exercise(
        a,
        "legacyb",
        &legacy_plan(LEGACY_B),
        &legacy_plan(LEGACY_A),
        None,
        None,
        |s| !legacy(s).records.is_empty(),
    );
    assert_eq!(outcome, Outcome::Created(1));
    let imported = legacy(&state(a).1);
    assert_eq!(
        imported.manifests[0].count(alm_core::legacy::import::EntryStatus::Quarantined),
        2
    );
}

/// A legacy file is imported once: a manifest, its records by legacy ID and a quarantine. The
/// same file under a new request changes nothing; a file that changed one record maps the
/// rest to what was imported and quarantines the changed one, with no duplicates.
pub fn import_legacy<A: SalesAuthority>(a: &mut A) {
    let outcome = exercise(
        a,
        "legacy",
        &legacy_plan(LEGACY_A),
        &legacy_plan(LEGACY_B),
        None,
        None,
        |s| !legacy(s).records.is_empty(),
    );
    assert_eq!(outcome, Outcome::Created(1));
    let first = legacy(&state(a).1);
    let manifest = &first.manifests[0];
    assert_eq!(manifest.version, alm_core::legacy::import::MAPPING_VERSION);
    assert_eq!(
        manifest.count(alm_core::legacy::import::EntryStatus::Quarantined),
        4
    );
    assert_eq!(
        a.submit(Role::Owner, &req("legacy", "again"), &legacy_plan(LEGACY_A)),
        Ok(Outcome::Created(1))
    );
    assert_eq!(legacy(&state(a).1), first, "the same file changes nothing");
    let edited = String::from_utf8(LEGACY_A.to_vec())
        .unwrap()
        .replace("\"amount\": 91,", "\"amount\": 92,");
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("legacy", "edited"),
            &legacy_plan(edited.as_bytes())
        ),
        Ok(Outcome::Created(2))
    );
    let after = legacy(&state(a).1);
    assert_eq!(after.records, first.records, "no duplicates");
    assert!(after.manifests[1].entries.iter().any(
        |e| e.legacy_id == "pay_1" && e.reason == "differs from the imported record payment-3"
    ));
    // A Manager pull carries none of it.
    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    assert!(manager.owner.is_none());
}

/// Refuses changed bytes, mapped bodies and pointers without recording an outcome;
/// accepts the original plan with its raw provenance intact.
pub fn import_legacy_source<A: SalesAuthority>(a: &mut A) {
    let (_, good) = alm_core::legacy::import::plan_file(LEGACY_A).unwrap();
    let mut tampered = good.clone();
    tampered.source = tampered
        .source
        .replacen("\"amount\": 91,", "\"amount\": 92,", 1);
    let mut missing = good.clone();
    missing.source.clear();
    let mut changed_body = good.clone();
    changed_body.records[0].body["name"] = serde_json::json!("Different synthetic name");
    let mut changed_pointer = good.clone();
    changed_pointer.quarantine[0].source = "/wrong".into();
    let before = state(a);
    for (tag, plan) in [
        ("tampered", tampered),
        ("missing", missing),
        ("body", changed_body),
        ("pointer", changed_pointer),
    ] {
        let request = req("legacysrc", tag);
        let error = a
            .submit(Role::Owner, &request, &Intent::ImportLegacy(Box::new(plan)))
            .expect_err("refused");
        assert!(
            matches!(error, AuthorityError::Rejected(_)),
            "{tag}: {error:?}"
        );
        assert_eq!(state(a), before, "{tag}: no effect");
        assert_eq!(a.status(Role::Owner, &request), Ok(None));
    }
    let outcome = exercise(
        a,
        "legacysrc",
        &Intent::ImportLegacy(Box::new(good.clone())),
        &legacy_plan(LEGACY_B),
        None,
        None,
        |s| !legacy(s).manifests.is_empty(),
    );
    assert_eq!(outcome, Outcome::Created(1));
    let manifest = legacy(&state(a).1).manifests.remove(0);
    let place = |id: &str| {
        manifest
            .entries
            .iter()
            .find(|e| e.legacy_id == id)
            .map(|e| e.source.clone())
    };
    let raw: serde_json::Value = serde_json::from_slice(LEGACY_A).unwrap();
    for id in ["b_1", "pay_4"] {
        let pointer = place(id).unwrap();
        assert_eq!(
            raw.pointer(&pointer).and_then(|r| r.get("id")),
            Some(&serde_json::json!(id)),
            "{id}"
        );
    }
}

/// The Owner's decision on a quarantined legacy record: kept excluded or imported as
/// corrected, with a reason, once; the book lists the decisions.
pub fn resolve_legacy_quarantine<A: SalesAuthority>(a: &mut A) {
    use alm_core::legacy::resolve::{Decision, QuarantineDecision, map_corrected};
    let (_, plan) = alm_core::legacy::import::plan_file(LEGACY_A).unwrap();
    setup(
        a,
        "legacyres",
        "import",
        &Intent::ImportLegacy(Box::new(plan)),
    );
    let manifest = legacy(&state(a).1).manifests.remove(0);
    let decide = |legacy: &str, decision, body, reason: &str| {
        let entry = manifest
            .entries
            .iter()
            .position(|e| e.legacy_id == legacy)
            .unwrap();
        Intent::ResolveLegacyQuarantine(Box::new(QuarantineDecision {
            manifest: manifest.id,
            entry: entry as u64,
            kind: manifest.entries[entry].kind.clone(),
            legacy_id: legacy.into(),
            decision,
            body,
            reason: reason.into(),
        }))
    };
    exercise(
        a,
        "legacyres",
        &decide("pay_9", Decision::KeepExcluded, None, "deleted in the shop"),
        &decide("pay_9", Decision::KeepExcluded, None, "another reason"),
        None,
        Some(&decide(
            "pay_1",
            Decision::KeepExcluded,
            None,
            "not quarantined",
        )),
        |s| !legacy(s).resolutions.is_empty(),
    );
    let raw: serde_json::Value = serde_json::from_slice(LEGACY_A).unwrap();
    let source = &manifest
        .entries
        .iter()
        .find(|e| e.legacy_id == "pay_4")
        .unwrap()
        .source;
    let mut corrected = raw.pointer(source).unwrap().clone();
    corrected["amount"] = serde_json::json!(10.01);
    let imports = legacy(&state(a).1);
    let body = map_corrected("payment", &corrected, &imports).unwrap();
    setup(
        a,
        "legacyres",
        "corrected",
        &decide("pay_4", Decision::ImportCorrected, Some(body), "rounded"),
    );
    let after = legacy(&state(a).1);
    assert_eq!(after.resolutions.len(), 2);
    let staged = after.resolutions[1].authority_id.clone().unwrap();
    assert!(
        after
            .records
            .iter()
            .any(|r| r.authority_id == staged && r.legacy_id == "pay_4")
    );
    assert!(
        a.submit(
            Role::Owner,
            &req("legacyres", "twice"),
            &decide("pay_4", Decision::KeepExcluded, None, "again")
        )
        .is_err()
    );
}

/// A restored backup is logged by the authority as the HTML's `restore` entry.
pub fn record_restore<A: SalesAuthority>(a: &mut A) {
    exercise(
        a,
        "restorelog",
        &Intent::RecordRestore,
        &Intent::SetReorderDefault { level: 3 },
        None,
        None,
        |s| {
            s.owner.as_ref().is_some_and(|o| {
                o.book
                    .activity
                    .iter()
                    .any(|row| row.kind == "restore" && row.message() == "Backup file restored")
            })
        },
    );
}

/// A crate bill is edited in place: crates and rate change, each component's packets follow.
pub fn edit_crate_sale<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let template = created(setup(
        a,
        "crateedit",
        "template",
        &crate_terms(&w, None, 40_000, true),
    ));
    setup(
        a,
        "crateedit",
        "sale",
        &crate_sale(&w, template, 155, 1, 40_000),
    );
    let (product, on_hand) = (w.product, stock_of(&state(a).1, w.product).unwrap());
    let edit = |crates: u32, rate: i64| Intent::EditSale {
        draft: alm_core::DraftId::new(155),
        lines: vec![(crates, rate)],
    };
    let outcome = exercise(
        a,
        "crateedit",
        &edit(2, 41_000),
        &edit(3, 41_000),
        None,
        // DEC-040: a total below the amount paid is now the customer's advance, not refused.
        Some(&edit(1, -1)),
        |s| stock_of(s, product) == Some(on_hand - 2),
    );
    assert!(
        matches!(outcome, Outcome::Sale(r) if r.quantity == 4 && r.total == money(82_000)),
        "{outcome:?}"
    );
    let (_, s) = state(a);
    let bill = sale_of(&s, 155).unwrap();
    assert_eq!(
        (bill.lines, bill.items.as_slice()),
        (1, &["Conformance Crate".to_owned()][..])
    );
}

/// A crate bill is cancelled (its packets back to stock) and restored like any bill.
pub fn cancel_crate_sale<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let template = created(setup(
        a,
        "cratecancel",
        "template",
        &crate_terms(&w, None, 40_000, true),
    ));
    setup(
        a,
        "cratecancel",
        "sale",
        &crate_sale(&w, template, 156, 1, 40_000),
    );
    let (product, on_hand) = (w.product, stock_of(&state(a).1, w.product).unwrap());
    exercise(
        a,
        "cratecancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(156),
            reason: None,
        },
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(156),
        },
        None,
        Some(&Intent::CancelSale {
            draft: alm_core::DraftId::new(997),
            reason: None,
        }),
        |s| {
            sale_of(s, 156).is_some_and(|x| x.cancelled)
                && stock_of(s, product) == Some(on_hand + 2)
        },
    );
    setup(
        a,
        "cratecancel",
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(156),
        },
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand));
}

/// A New Bill with an ordinary line and a crate row beside it (OPEN-013 mixed bill).
fn mixed_sale(w: &World, draft: u64, quantity: u32, price: Money, crates: u32) -> Intent {
    let Intent::PostSale(mut sale) = sale(w, draft, quantity, price) else {
        unreachable!("a sale")
    };
    sale.draft.add_crate_row(
        alm_core::CrateRow::new(
            std::num::NonZeroU32::new(crates).unwrap(),
            vec![alm_core::CrateComponent::new(
                ProductId::new(w.product),
                std::num::NonZeroU32::new(2).unwrap(),
                alm_core::SaleUnit::Case,
            )],
        )
        .with_price("Conformance Crate".into(), money(40_000)),
    );
    Intent::PostSale(sale)
}

/// A mixed bill posts its line and its crate's components from stock, lists one item per line
/// and per crate, is edited (line and crate), cancelled and restored like any bill.
pub fn mixed_sale_lifecycle<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let (product, on_hand) = (w.product, w.on_hand);
    let outcome = exercise(
        a,
        "mixed",
        &mixed_sale(&w, 171, 2, w.sell, 1),
        &mixed_sale(&w, 171, 2, w.sell, 2),
        Some(&mixed_sale(&w, 172, 2, money(w.sell.minor_units() + 1), 1)),
        Some(&refused_terms(mixed_sale(&w, 173, 1, w.sell, 1))),
        |s| sale_of(s, 171).is_some() && stock_of(s, product) == Some(on_hand - 4),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!(
        (receipt.quantity, receipt.total),
        (4, money(2 * w.sell.minor_units() + 40_000))
    );
    let bill = sale_of(&state(a).1, 171).unwrap().clone();
    assert_eq!(
        (bill.lines, bill.items.as_slice()),
        (2, &[w.item.clone(), "Conformance Crate".to_owned()][..])
    );
    let edit = |line: u32, crates: u32| Intent::EditSale {
        draft: alm_core::DraftId::new(171),
        lines: vec![(line, w.sell.minor_units()), (crates, 41_000)],
    };
    exercise(
        a,
        "mixededit",
        &edit(3, 2),
        &edit(1, 2),
        None,
        Some(&Intent::EditSale {
            draft: alm_core::DraftId::new(171),
            lines: vec![(3, w.sell.minor_units())],
        }),
        |s| stock_of(s, product) == Some(on_hand - 7),
    );
    let total = money(3 * w.sell.minor_units() + 82_000);
    assert_eq!(sale_of(&state(a).1, 171).map(|x| x.total), Some(total));
    setup(
        a,
        "mixed",
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(171),
            reason: None,
        },
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand));
    setup(
        a,
        "mixed",
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(171),
        },
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand - 7));
}

/// Two crate rows and no item line (HTML `saveBill` with only crate lines): a bill of crate rows
/// through `post_sale`, its components from stock, edited, cancelled and restored.
fn crate_only_sale(w: &World, draft: u64, first: u32, second: u32) -> Intent {
    let Intent::PostSale(mut sale) = mixed_sale(w, draft, 1, w.sell, first) else {
        unreachable!("a sale")
    };
    let mut only = alm_core::ProvisionalDraft::new(sale.draft.id(), Vec::new())
        .with_customer(sale.draft.customer().clone())
        .with_bill_date(sale.draft.bill_date());
    for row in sale.draft.crate_rows() {
        only.add_crate_row(row.clone());
    }
    only.add_crate_row(
        alm_core::CrateRow::new(
            std::num::NonZeroU32::new(second).unwrap(),
            vec![alm_core::CrateComponent::new(
                ProductId::new(w.product),
                std::num::NonZeroU32::MIN,
                alm_core::SaleUnit::Case,
            )],
        )
        .with_price("Single Crate".into(), money(15_000)),
    );
    sale.draft = only;
    sale.prices = Vec::new();
    Intent::PostSale(sale)
}

pub fn crate_only_bill<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let (product, on_hand) = (w.product, w.on_hand);
    let outcome = exercise(
        a,
        "crateonly",
        &crate_only_sale(&w, 191, 1, 3),
        &crate_only_sale(&w, 191, 2, 3),
        None,
        Some(&refused_terms(crate_only_sale(&w, 192, 1, 1))),
        |s| sale_of(s, 191).is_some() && stock_of(s, product) == Some(on_hand - 5),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!(
        (receipt.quantity, receipt.total),
        (5, money(40_000 + 45_000))
    );
    let bill = sale_of(&state(a).1, 191).unwrap().clone();
    assert_eq!(
        (bill.lines, bill.items.as_slice()),
        (
            2,
            &["Conformance Crate".to_owned(), "Single Crate".to_owned()][..]
        )
    );
    setup(
        a,
        "crateonly",
        "edit",
        &Intent::EditSale {
            draft: alm_core::DraftId::new(191),
            lines: vec![(2, 40_000), (1, 14_000)],
        },
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand - 5));
    assert_eq!(
        sale_of(&state(a).1, 191).map(|x| x.total),
        Some(money(80_000 + 14_000))
    );
    setup(
        a,
        "crateonly",
        "cancel",
        &Intent::CancelSale {
            draft: alm_core::DraftId::new(191),
            reason: None,
        },
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand));
    setup(
        a,
        "crateonly",
        "restore",
        &Intent::RestoreSale {
            draft: alm_core::DraftId::new(191),
        },
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand - 5));
}

fn one_off_crate(w: &World, draft: u64, crates: u32, per_crate: u32, rate: i64) -> Intent {
    let Intent::PostSale(mut sale) = sale(w, draft, 1, w.sell) else {
        unreachable!("a sale")
    };
    let mut only = alm_core::ProvisionalDraft::new(sale.draft.id(), Vec::new())
        .with_customer(sale.draft.customer().clone())
        .with_bill_date(sale.draft.bill_date());
    only.add_crate_row(one_off_row(w, crates, per_crate, rate));
    sale.draft = only;
    sale.prices = Vec::new();
    Intent::PostSale(sale)
}

fn one_off_row(w: &World, crates: u32, per_crate: u32, rate: i64) -> alm_core::CrateRow {
    alm_core::CrateRow::new(
        std::num::NonZeroU32::new(crates).unwrap(),
        vec![alm_core::CrateComponent::new(
            ProductId::new(w.product),
            std::num::NonZeroU32::new(per_crate).unwrap(),
            alm_core::SaleUnit::Case,
        )],
    )
    .with_price("Built Crate".into(), money(rate))
}

/// A crate built on the bill (HTML `openCrateBuilder`), alone on it, is not a saved crate: it
/// posts through `post_sale` with one crate row and no item line, by a Manager here, and is
/// edited with other contents and price, cancelled by the Manager and restored by the Owner.
pub fn one_off_crate_bill<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let (product, on_hand) = (w.product, w.on_hand);
    let outcome = exercise(
        a,
        "oneoff",
        &one_off_crate(&w, 195, 2, 2, 23_000),
        &one_off_crate(&w, 195, 3, 2, 23_000),
        None,
        Some(&refused_terms(one_off_crate(&w, 196, 1, 1, 100))),
        |s| sale_of(s, 195).is_some() && stock_of(s, product) == Some(on_hand - 4),
    );
    let Outcome::Sale(receipt) = outcome else {
        panic!("a sale receipt")
    };
    assert_eq!((receipt.quantity, receipt.total), (4, money(46_000)));
    let bill = sale_of(&state(a).1, 195).unwrap().clone();
    assert_eq!(
        (bill.lines, bill.items.as_slice()),
        (1, &["Built Crate".to_owned()][..])
    );
    // Edit Bill: a kept crate row keeps its contents; other contents (3 packets a crate) at
    // another price make it a new row in its place, as the builder sends it.
    let edit = Intent::EditBill {
        draft: DraftId::new(195),
        edit: Box::new(alm_core::confirmation::BillEdit {
            revision: 0,
            customer: DraftCustomer::Selected {
                id: DraftCustomerId::new(w.customer.0.clone()),
                name: w.customer.1.clone(),
            },
            date: day(),
            mode: alm_core::confirmation::PaymentMode::Cash,
            paid: money(0),
            loading_rate: money(0),
            lines: Vec::new(),
            crates: vec![alm_core::confirmation::EditedCrate {
                keep: None,
                row: one_off_row(&w, 2, 3, 31_000),
            }],
            note: None,
        }),
    };
    assert_eq!(
        a.submit(Role::Manager, &req("oneoff", "edit"), &edit)
            .map(|o| matches!(o, Outcome::Sale(_))),
        Ok(true)
    );
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, product), Some(on_hand - 6));
    assert_eq!(sale_of(&s, 195).map(|x| x.total), Some(money(62_000)));
    assert_eq!(
        a.submit(
            Role::Manager,
            &req("oneoff", "cancel"),
            &Intent::CancelSale {
                draft: DraftId::new(195),
                reason: None,
            },
        ),
        Ok(Outcome::Done)
    );
    assert_eq!(stock_of(&state(a).1, product), Some(on_hand));
    setup(
        a,
        "oneoff",
        "restore",
        &Intent::RestoreSale {
            draft: DraftId::new(195),
        },
    );
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, product), Some(on_hand - 6));
    assert_eq!(sale_of(&s, 195).map(|x| x.total), Some(money(62_000)));
    // The kept row at another price per crate.
    let Intent::EditBill { draft, mut edit } = edit else {
        unreachable!()
    };
    edit.revision = s
        .owner
        .as_ref()
        .unwrap()
        .book
        .sales
        .iter()
        .find(|x| x.draft == DraftId::new(195))
        .unwrap()
        .edits;
    edit.crates = vec![alm_core::confirmation::EditedCrate {
        keep: Some(0),
        row: one_off_row(&w, 2, 3, 30_000),
    }];
    setup(a, "oneoff", "price", &Intent::EditBill { draft, edit });
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, product), Some(on_hand - 6));
    assert_eq!(sale_of(&s, 195).map(|x| x.total), Some(money(60_000)));
}

/// The default reorder level: a later product saved with a blank level takes it.
pub fn set_reorder_default<A: SalesAuthority>(a: &mut A) {
    exercise(
        a,
        "reorder",
        &Intent::SetReorderDefault { level: 9 },
        &Intent::SetReorderDefault { level: 8 },
        None,
        None,
        |s| {
            s.owner
                .as_ref()
                .is_some_and(|o| o.book.settings.reorder_default == 9)
        },
    );
    let mut blank = product(77, true, "Conformance Default", 4_000);
    blank.reorder = None;
    setup(a, "reorder", "product", &Intent::SaveProduct(blank));
    let (_, s) = state(a);
    assert_eq!(
        s.products
            .iter()
            .find(|p| p.id == 77)
            .map(|p| p.reorder_level),
        Some(9)
    );
}

/// The shop's details, saved whole by the Owner from the version held. Every device pulls them;
/// a Manager what is printed. The commands that save one of the form's figures alone make a form
/// opened before them outdated.
pub fn save_shop_details<A: SalesAuthority>(a: &mut A) {
    let form = |version: u64| ShopDetailsTerms {
        version,
        name: " Conformance Drinks".into(),
        tagline: "Chilled".into(),
        owner: "Conformance Proprietor".into(),
        mobile: "9000000002".into(),
        address: "Shop 7\nSynthetic Chowk".into(),
        gstin: " 09ZZZZZ9999Z1Z9\u{a0}".into(),
        fssai: "12345678901234".into(),
        show_fssai: false,
        show_gstin: true,
        loading: money(150),
        reorder: 12,
    };
    let held = |a: &A| state(a).1.shop.expect("the shop's details");
    let start = held(a);
    assert!(!start.saved && start.profile.header() == [""; 4]);
    let version = start.profile.version;
    let good = Intent::SaveShopDetails(form(version));
    exercise(
        a,
        "shop",
        &good,
        &Intent::SaveShopDetails(ShopDetailsTerms {
            tagline: "Warm".into(),
            ..form(version)
        }),
        Some(&Intent::SaveShopDetails(form(version + 1))),
        Some(&Intent::SaveShopDetails(ShopDetailsTerms {
            loading: money(-1),
            ..form(version)
        })),
        |s| {
            let shop = s.shop.as_ref().unwrap();
            shop.saved
                && shop.profile.name == " Conformance Drinks"
                && shop.profile.gstin == "09ZZZZZ9999Z1Z9"
                && shop.profile.loading_charge() == money(150)
                && s.owner.as_ref().unwrap().book.settings.reorder_default == 12
        },
    );
    assert_eq!(
        a.submit(Role::Owner, &req("shop", "again"), &good),
        Err(AuthorityError::StaleReview),
        "the form that was saved is outdated"
    );
    assert!(matches!(
        a.submit(
            Role::Owner,
            &req("shop", "level"),
            &Intent::SaveShopDetails(ShopDetailsTerms {
                reorder: 2_147_483_648,
                ..form(version + 1)
            })
        ),
        Err(AuthorityError::Rejected(_))
    ));

    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    let (own, sent) = (held(a), manager.shop.unwrap());
    assert_eq!(own.profile.owner, "Conformance Proprietor");
    assert_eq!(sent, own.clone().for_role(Role::Manager));
    assert_eq!(sent.profile.header(), own.profile.header());
    assert_eq!(sent.profile.owner, "", "printed nowhere, so not sent");
    assert_eq!(manager.manager.unwrap().loading, money(150));

    for (tag, intent) in [
        ("loading", Intent::SetLoadingDefault { rate: money(200) }),
        ("reorder", Intent::SetReorderDefault { level: 7 }),
    ] {
        let before = held(a).profile.version;
        setup(a, "shop", tag, &intent);
        assert_eq!(
            a.submit(
                Role::Owner,
                &req("shop", &format!("before-{tag}")),
                &Intent::SaveShopDetails(form(before))
            ),
            Err(AuthorityError::StaleReview),
            "{tag}"
        );
    }
    let (_, s) = state(a);
    let shop = s.shop.unwrap().profile;
    assert_eq!(
        (shop.loading_charge(), shop.name.as_str()),
        (money(200), " Conformance Drinks")
    );
    let book = s.owner.unwrap().book;
    assert_eq!(book.settings.reorder_default, 7);
    let logged: Vec<_> = book
        .activity
        .iter()
        .filter(|row| row.kind == "shop-details")
        .collect();
    assert_eq!(logged.len(), 1, "the save alone");
    assert_eq!(logged[0].message(), "Shop details saved");
    assert_eq!((logged[0].amount, logged[0].detail.as_str()), (None, ""));
}

pub fn delete_crate<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let id = created(setup(
        a,
        "cratedel",
        "setup",
        &crate_terms(&w, None, 40_000, true),
    ));
    exercise(
        a,
        "cratedel",
        &Intent::DeleteCrate { id },
        &Intent::DeleteCrate { id: id + 1 },
        None,
        Some(&Intent::DeleteCrate { id: 999 }),
        |s| !s.crates.iter().any(|c| c.id == id),
    );
}

pub fn save_opening<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let id = w.customer.0.clone();
    let before = state(a)
        .1
        .customers
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .balance
        .minor_units();
    let opening = |customer: &str, amount: i64| Intent::SaveOpening {
        customer: customer.into(),
        amount: Some(money(amount)),
        date: Some(BillDate::new(2025, 4, 1).unwrap()),
    };
    exercise(
        a,
        "opening",
        &opening(&id, 15_000),
        &opening(&id, 16_000),
        None,
        Some(&opening("conformance-nobody", 15_000)),
        |s| {
            s.customers
                .iter()
                .any(|c| c.id == id && c.balance.minor_units() == before + 15_000)
        },
    );
}

pub fn save_godown<A: SalesAuthority>(a: &mut A) {
    let row = |cases: &str| Intent::SaveGodown {
        item: "Conformance Soda".into(),
        cases: cases.into(),
        note: "back room".into(),
    };
    exercise(
        a,
        "godown",
        &row("9"),
        &row("10"),
        None,
        Some(&row("1.5005")),
        |s| {
            s.godown
                .iter()
                .any(|g| g.item == "Conformance Soda" && g.cases == 9)
        },
    );
}

pub fn delete_godown<A: SalesAuthority>(a: &mut A) {
    let _ = world(a);
    for (tag, item) in [("ice", "Conformance Ice"), ("soda", "Conformance Soda")] {
        let row = Intent::SaveGodown {
            item: item.into(),
            cases: "9".into(),
            note: "back room".into(),
        };
        setup(a, "godowndel", tag, &row);
    }
    let stock = state(a).1.products;
    // The name in any letters, as the list keeps one row for it.
    let delete = |item: &str| Intent::DeleteGodown { item: item.into() };
    exercise(
        a,
        "godowndel",
        &delete(" conformance SODA "),
        &delete("Conformance Ice"),
        None,
        Some(&delete("Conformance Water")),
        |s| !s.godown.iter().any(|g| g.item == "Conformance Soda"),
    );
    let after = state(a);
    assert!(after.1.godown.iter().any(|g| g.item == "Conformance Ice"));
    assert_eq!(after.1.products, stock, "billing stock is not affected");
    // The second press under a new request: nothing is left to remove, and it says so.
    let second = a.submit(
        Role::Owner,
        &req("godowndel", "2"),
        &delete("Conformance Soda"),
    );
    assert!(
        matches!(&second, Err(AuthorityError::Rejected(why)) if why.contains(GODOWN_ROW_GONE)),
        "{second:?}"
    );
    assert_eq!(state(a), after);
}

pub fn count_stock<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let snapshot = state(a).1;
    let product_row = snapshot
        .owner
        .as_ref()
        .unwrap()
        .book
        .products
        .iter()
        .find(|p| p.id == w.product)
        .unwrap();
    let (pieces, pack) = (product_row.piece_qty, product_row.pack_size);
    let count = |product: u64, counted: i64, on_hand: i64| Intent::CountStock {
        product,
        counted,
        fridge: Some(2),
        date: day(),
        reason: Some("damage".into()),
        note: Some("conformance".into()),
        on_hand,
        loose: Some(0),
        on_hand_pieces: Some(if on_hand == w.on_hand {
            pieces
        } else {
            pieces + 1
        }),
        pack: Some(pack),
    };
    let (product, on_hand) = (w.product, w.on_hand);
    exercise(
        a,
        "count",
        &count(product, on_hand - 3, on_hand),
        &count(product, on_hand - 4, on_hand),
        Some(&count(product, on_hand - 3, on_hand + 1)),
        Some(&count(99_999, 1, 1)),
        |s| stock_of(s, product) == Some(on_hand - 3),
    );
}

pub fn count_stock_exact_review<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let before = state(a);
    let product = before
        .1
        .owner
        .as_ref()
        .unwrap()
        .book
        .products
        .iter()
        .find(|p| p.id == w.product)
        .unwrap();
    for (role, tag, pieces, pack) in [
        (
            Role::Owner,
            "pieces-owner",
            product.piece_qty + 1,
            product.pack_size,
        ),
        (
            Role::Manager,
            "pieces-manager",
            product.piece_qty + 1,
            product.pack_size,
        ),
        (
            Role::Owner,
            "pack-owner",
            product.piece_qty,
            product.pack_size + 1,
        ),
        (
            Role::Manager,
            "pack-manager",
            product.piece_qty,
            product.pack_size + 1,
        ),
    ] {
        let request = req("countexact", tag);
        let intent = Intent::CountStock {
            product: w.product,
            counted: w.on_hand,
            fridge: Some(3),
            date: day(),
            reason: None,
            note: None,
            on_hand: w.on_hand,
            loose: None,
            on_hand_pieces: Some(pieces),
            pack: Some(pack),
        };
        assert_eq!(
            a.submit(role, &request, &intent),
            Err(AuthorityError::StaleReview)
        );
        assert_eq!(state(a), before);
        assert_eq!(a.status(role, &request), Ok(None));
    }
}

pub fn import_legacy_old_map_refused<A: SalesAuthority>(a: &mut A) {
    let (_, mut plan) =
        alm_core::legacy::import::plan_file(br#"{"meta":{"schema":3},"products":[]}"#).unwrap();
    plan.version = "legacy-map-1".into();
    assert!(alm_core::legacy::import::is_canonical(&plan));
    let intent = Intent::ImportLegacy(Box::new(plan));
    let before = state(a);
    let request = req("legacyold", "fresh");
    assert!(matches!(
        a.submit(Role::Owner, &request, &intent),
        Err(AuthorityError::Rejected(_))
    ));
    assert_eq!(state(a), before);
    assert_eq!(a.status(Role::Owner, &request), Ok(None));
}

/// A standalone GST bill record as the device builds it.
pub fn gst_bill(id: u64, number: u64, customer: &str) -> String {
    gst_bill_priced(id, number, customer, 10_500)
}

/// One Synthetic Water line at `rate` paise.
pub fn gst_bill_priced(id: u64, number: u64, customer: &str, rate: i64) -> String {
    let lines = [GstBillLineInput {
        item: "Synthetic Water 1 L",
        unit: GstUnit::Piece,
        quantity: Quantity::ONE,
        inclusive_rate: Money::from_minor_units(rate),
        gst_basis_points: 500,
        ..GstBillLineInput::BLANK
    }];
    let scratch = alm_core::confirmation::demo_fixture::fixture().unwrap();
    let draft = GstBillDraft {
        id: GstBillId(id),
        number: GstBillNumber(number),
        customer: "placeholder",
        date: Some(day()),
        lines: &lines,
        ..GstBillDraft::default()
    };
    let mut bill = scratch.gst_bill_record(Role::Owner, &draft).unwrap();
    bill.customer = customer.into();
    bill.to_record_text().unwrap()
}

fn saved_gst<A: SalesAuthority>(a: &mut A, case: &str, id: u64) -> u64 {
    let number = a
        .allocate_gst_number(Role::Owner, &gst_bill_key(id))
        .unwrap();
    setup(
        a,
        case,
        "setup",
        &Intent::SaveGstBill {
            bill: gst_bill(id, number, "Conformance Buyer"),
        },
    );
    number
}

/// A GST invoice whose total has paise saves as it is; the invoice rounds it off (row 68).
pub fn gst_bill_with_paise<A: SalesAuthority>(a: &mut A) {
    let number = a
        .allocate_gst_number(Role::Owner, &gst_bill_key(56))
        .unwrap();
    let outcome = a
        .submit(
            Role::Owner,
            &req("gst-paise", "save"),
            &Intent::SaveGstBill {
                bill: gst_bill_priced(56, number, "Paise Buyer", 10_550),
            },
        )
        .unwrap();
    assert_eq!(outcome, Outcome::GstNumber(number));
    let (_, snapshot) = state(a);
    let book = snapshot.owner.unwrap().book;
    let bill = book.gst_bills.iter().find(|bill| bill.id.0 == 56).unwrap();
    assert_eq!(bill.lines[0].amount, money(10_550));
}

pub fn allocate_gst_number<A: SalesAuthority>(a: &mut A) {
    let key = gst_bill_key(40);
    let before = state(a);
    assert_eq!(
        a.allocate_gst_number(Role::Manager, &key),
        Err(AuthorityError::Denied)
    );
    assert_eq!(state(a), before, "Manager allocation left an effect");
    let first = a.allocate_gst_number(Role::Owner, &key).unwrap();
    assert_eq!(a.allocate_gst_number(Role::Owner, &key), Ok(first));
    assert_eq!(
        a.allocate_gst_number(Role::Owner, &gst_bill_key(41)),
        Ok(first + 1)
    );
}

pub fn save_gst_bill<A: SalesAuthority>(a: &mut A) {
    let number = a
        .allocate_gst_number(Role::Owner, &gst_bill_key(50))
        .unwrap();
    let outcome = exercise(
        a,
        "gst",
        &Intent::SaveGstBill {
            bill: gst_bill(50, number, "Conformance Buyer"),
        },
        &Intent::SaveGstBill {
            bill: gst_bill(50, number, "Other Buyer"),
        },
        Some(&Intent::SaveGstBill {
            bill: gst_bill(50, number + 1, "Conformance Buyer"),
        }),
        Some(&Intent::SaveGstBill {
            bill: gst_bill(50, number, ""),
        }),
        |s| {
            s.gst_bills
                .iter()
                .any(|b| b.id == 50 && b.number == number && !b.cancelled)
        },
    );
    assert_eq!(outcome, Outcome::GstNumber(number));

    let second = a
        .allocate_gst_number(Role::Owner, &gst_bill_key(59))
        .unwrap();
    assert_ne!(number, second);
    let create = Intent::SaveReviewedGstBill {
        bill: gst_bill(59, second, "Second Device Buyer"),
        previous: None,
    };
    let request = RequestId::new("gst-second-device-save").unwrap();
    assert_eq!(
        a.submit(Role::Owner, &request, &create),
        Ok(Outcome::GstNumber(second))
    );
    assert_eq!(
        a.submit(Role::Owner, &request, &create),
        Ok(Outcome::GstNumber(second))
    );
    let edit = Intent::SaveReviewedGstBill {
        bill: gst_bill(59, second, "Edited Buyer"),
        previous: Some(1),
    };
    setup(a, "gst-second-device", "first-editor", &edit);
    let stale = Intent::SaveReviewedGstBill {
        bill: gst_bill(59, second, "Another Editor"),
        previous: Some(1),
    };
    assert_eq!(
        a.submit(
            Role::Owner,
            &RequestId::new("gst-second-device-stale").unwrap(),
            &stale
        ),
        Err(AuthorityError::StaleReview)
    );
    let (_, snapshot) = state(a);
    let book = snapshot.owner.unwrap().book;
    assert!(
        book.gst_bills
            .iter()
            .any(|bill| bill.id.0 == 50 && bill.customer == "Conformance Buyer")
    );
    assert!(
        book.gst_bills
            .iter()
            .any(|bill| bill.id.0 == 59 && bill.customer == "Edited Buyer")
    );
}

pub fn cancel_gst_bill<A: SalesAuthority>(a: &mut A) {
    saved_gst(a, "gstcancel", 50);
    exercise(
        a,
        "gstcancel",
        &Intent::CancelGstBill { id: 50 },
        &Intent::DeleteGstBill { id: 50 },
        None,
        Some(&Intent::CancelGstBill { id: 999 }),
        |s| s.gst_bills.iter().any(|b| b.id == 50 && b.cancelled),
    );
}

pub fn delete_gst_bill<A: SalesAuthority>(a: &mut A) {
    let number = saved_gst(a, "gstdel", 50);
    exercise(
        a,
        "gstdel",
        &Intent::DeleteGstBill { id: 50 },
        &Intent::CancelGstBill { id: 50 },
        None,
        Some(&Intent::DeleteGstBill { id: 999 }),
        |s| !s.gst_bills.iter().any(|b| b.id == 50),
    );
    // Deleting the highest-numbered bill frees its number, as in the HTML.
    assert_eq!(
        a.allocate_gst_number(Role::Owner, &gst_bill_key(51)),
        Ok(number)
    );
}

pub fn import_gst_bill<A: SalesAuthority>(a: &mut A) {
    let taken = saved_gst(a, "gstimport", 50);
    let import = |id: u64, number: u64| Intent::ImportGstBill {
        bill: Some(gst_bill(id, number, "Moved Buyer")),
        deleted: None,
    };
    exercise(
        a,
        "gstimport",
        &import(60, 60),
        &import(60, 61),
        None,
        Some(&import(61, taken)),
        |s| s.gst_bills.iter().any(|b| b.id == 60 && b.number == 60),
    );
}

/// An unknown outcome resolves by lookup against the stored intent, with no effect: nothing
/// committed before the first send, the original outcome after it, and another intent under
/// the same request is reported, never run. DEC-034: a Manager looks up only its own requests.
pub fn lookup<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let good = sale(&w, 151, 1, w.sell);
    let other = sale(&w, 151, 2, w.sell);
    let request = req("lookup", "1");
    let before = state(a);
    assert_eq!(
        a.lookup(Role::Owner, &request, &good),
        Ok(alm_sync::Lookup::NotCommitted)
    );
    assert_eq!(
        a.lookup(Role::Manager, &request, &good),
        Ok(alm_sync::Lookup::NotCommitted)
    );
    assert_eq!(state(a), before, "lookup has no effect");
    let first = a.submit(Role::Owner, &request, &good).unwrap();
    let committed = state(a);
    assert_eq!(
        a.lookup(Role::Manager, &request, &good),
        Err(AuthorityError::Denied),
        "a Manager cannot look up the Owner's request"
    );
    assert_eq!(state(a), committed, "the denied lookup has no effect");
    let mine = req("lookup", "manager");
    let manager_sale = sale(&w, 152, 1, w.sell);
    let receipt = a.submit(Role::Manager, &mine, &manager_sale).unwrap();
    assert_eq!(
        a.lookup(Role::Manager, &mine, &manager_sale),
        Ok(alm_sync::Lookup::Committed(receipt)),
        "a Manager looks up its own request"
    );
    let after = state(a);
    assert_eq!(
        a.lookup(Role::Owner, &request, &good),
        Ok(alm_sync::Lookup::Committed(first))
    );
    assert_eq!(
        a.lookup(Role::Owner, &request, &other),
        Ok(alm_sync::Lookup::OtherIntent)
    );
    assert_eq!(state(a), after, "lookup has no effect");
}

/// A Manager pull carries no owner values. DEC-034: it carries the customers with their
/// balances and contacts (as the Owner's pull) and the book without a cost; the other lists it
/// computes from that book.
fn submit_as<A: SalesAuthority>(a: &mut A, role: Role, tag: &str, intent: &Intent) -> Outcome {
    a.submit(role, &req("short", tag), intent)
        .unwrap_or_else(|e| panic!("short {tag} as {role:?}: {e:?}"))
}

/// DEC-041 (HTML `saveBill`): bills post beyond the stock for either role, short at the buy
/// price; receipts and counts cover the oldest shortage first; cancel, restore and edit move the
/// same pieces before and after a cover.
pub fn selling_more_than_stock<A: SalesAuthority>(a: &mut A) {
    use alm_core::projection::book::BookProduct;
    let w = world(a);
    let product = |s: &ProjectionSnapshot| -> BookProduct {
        s.owner
            .as_ref()
            .expect("the Owner's book")
            .book
            .products
            .iter()
            .find(|p| p.id == w.product)
            .cloned()
            .expect("the product in the book")
    };
    let stock = |a: &A| stock_of(&state(a).1, w.product).expect("stock");
    let shorts = |s: &ProjectionSnapshot, draft: u64| -> Vec<(u32, Money)> {
        book_sale(s, draft)
            .shorts
            .iter()
            .map(|x| (x.piece_qty, x.unit_cost))
            .collect()
    };
    let short_pieces =
        |s: &ProjectionSnapshot, draft: u64| -> u32 { shorts(s, draft).iter().map(|x| x.0).sum() };
    let consistent = |a: &A, step: &str| {
        let (_, s) = state(a);
        let book = &s.owner.as_ref().unwrap().book;
        let p = product(&s);
        let lots: i64 = p.lots.iter().map(|l| i64::from(l.piece_qty)).sum();
        let short: i64 = book
            .sales
            .iter()
            .filter(|x| !x.cancelled)
            .flat_map(|x| &x.shorts)
            .filter(|x| x.product == w.product)
            .map(|x| i64::from(x.piece_qty))
            .sum::<i64>()
            + i64::from(p.count_short);
        assert_eq!(
            p.piece_qty,
            lots - short,
            "{step}: the stock is the lots less what is short"
        );
        assert!(
            lots == 0 || short == 0,
            "{step}: short while a lot holds pieces"
        );
        let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
        assert!(
            manager.owner.is_none(),
            "{step}: a Manager pulls no Owner book"
        );
        let book = &manager.manager.as_ref().expect("a Manager book").book;
        assert!(
            book.sales
                .iter()
                .all(|x| x.cost.is_none() && x.allocations.is_empty() && x.shorts.is_empty()),
            "{step}: a Manager pulls no cost and no shortage"
        );
        assert_eq!(
            book.products
                .iter()
                .find(|x| x.id == w.product)
                .map(|x| x.piece_qty),
            Some(p.piece_qty),
            "{step}: a Manager pulls the same stock"
        );
    };

    let (_, s) = state(a);
    let seed = product(&s);
    assert_eq!(
        seed.pack_size, 1,
        "the seed sells this product a piece a packet"
    );
    let first_unit = if seed.buy.minor_units() > 0 {
        seed.buy
    } else {
        seed.lots
            .iter()
            .rev()
            .find_map(|l| l.unit_cost)
            .unwrap_or(money(0))
    };
    let held: i64 = seed
        .lots
        .iter()
        .map(|l| i64::from(l.piece_qty) * l.unit_cost.expect("a costed seed lot").minor_units())
        .sum();
    let beyond = u32::try_from(w.on_hand + 3).unwrap();
    exercise(
        a,
        "short",
        &sale(&w, 201, beyond, w.sell),
        &sale(&w, 201, beyond + 1, w.sell),
        Some(&sale(&w, 202, 1, money(w.sell.minor_units() + 1))),
        Some(&refused_terms(sale(&w, 203, 1, w.sell))),
        |s| sale_of(s, 201).is_some() && stock_of(s, w.product) == Some(-3),
    );
    let (_, s) = state(a);
    assert_eq!(shorts(&s, 201), [(3, first_unit)]);
    let cost = book_sale(&s, 201).cost;
    assert_eq!(
        cost,
        Some(money(held + 3 * first_unit.minor_units())),
        "the lots at their cost and the rest at the short rate"
    );
    consistent(a, "a sale beyond the stock");

    let template = created(setup(
        a,
        "short",
        "template",
        &crate_terms(&w, None, 40_000, true),
    ));
    submit_as(
        a,
        Role::Manager,
        "crate",
        &crate_sale(&w, template, 211, 2, 40_000),
    );
    let mrp = state(a)
        .1
        .products
        .iter()
        .find(|p| p.id == w.product)
        .and_then(|p| p.label.mrp)
        .expect("the seed's MRP");
    let Intent::PostSale(mut piece) = sale(&w, 212, 2, mrp) else {
        unreachable!("a sale")
    };
    let line = piece.draft.lines()[0].with_unit(alm_core::SaleUnit::Piece);
    piece
        .draft
        .replace_line(std::num::NonZeroUsize::MIN, line)
        .unwrap();
    piece.paid = money(0);
    submit_as(a, Role::Owner, "piece", &Intent::PostSale(piece));
    submit_as(a, Role::Manager, "walk-in", &walk_in_sale(&w, 213, 1));
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, w.product), Some(-10));
    for (draft, pieces) in [(201, 3), (211, 4), (212, 2), (213, 1)] {
        assert_eq!(short_pieces(&s, draft), pieces, "bill {draft} short");
    }
    consistent(a, "a crate, Pieces and a walk-in beyond the stock");

    let po = created(setup(
        a,
        "short",
        "po",
        &purchase(&w, Some("Conformance Depot"), 12),
    ));
    setup(a, "short", "receive-some", &receive(po, 4, 12));
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, w.product), Some(-6));
    assert_eq!(
        short_pieces(&s, 201),
        0,
        "the oldest shortage is covered first"
    );
    assert_eq!(short_pieces(&s, 211), 3);
    let lot = u64::try_from(product(&s).lots.len() - 1).unwrap();
    let first = book_sale(&s, 201);
    assert!(
        first
            .allocations
            .iter()
            .any(|x| x.lot == lot && x.piece_qty == 3),
        "the covered pieces are the bill's pieces of the receipt: {:?}",
        first.allocations
    );
    assert_eq!(first.cost, cost, "a cover keeps the bill's cost");
    consistent(a, "a receipt covering some");
    setup(a, "short", "receive-rest", &receive(po, 8, 8));
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, w.product), Some(2), "all covered, and more");
    for draft in [201, 211, 212, 213] {
        assert_eq!(short_pieces(&s, draft), 0, "bill {draft} covered");
    }
    consistent(a, "a receipt covering all and more");

    let count = |s: &ProjectionSnapshot, counted: i64| Intent::CountStock {
        product: w.product,
        counted,
        fridge: None,
        date: day(),
        reason: Some("count".into()),
        note: None,
        on_hand: stock_of(s, w.product).unwrap(),
        loose: Some(0),
        on_hand_pieces: Some(product(s).piece_qty),
        pack: Some(product(s).pack_size),
    };
    submit_as(a, Role::Manager, "count", &count(&state(a).1, -2));
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, w.product), Some(-2), "a count below zero");
    assert_eq!(product(&s).count_short, 2, "the count's own shortage");
    consistent(a, "a count below zero");

    submit_as(a, Role::Owner, "bill", &sale(&w, 214, 1, w.sell));
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, w.product), Some(-3));
    assert_eq!(
        shorts(&s, 214),
        [(1, product(&s).buy)],
        "short at the last buy price"
    );
    let cancel = |draft: u64| Intent::CancelSale {
        draft: DraftId::new(draft),
        reason: None,
    };
    let restore = |draft: u64| Intent::RestoreSale {
        draft: DraftId::new(draft),
    };
    let edit = |quantity: u32| Intent::EditSale {
        draft: DraftId::new(214),
        lines: vec![(quantity, w.sell.minor_units())],
    };
    for (role, tag, intent, expected) in [
        (Role::Manager, "cancel-short", cancel(214), -2),
        (Role::Owner, "restore-short", restore(214), -3),
        (Role::Manager, "edit-short-up", edit(3), -5),
        (Role::Manager, "edit-short-down", edit(1), -3),
    ] {
        submit_as(a, role, tag, &intent);
        assert_eq!(stock(a), expected, "{tag}");
        consistent(a, tag);
    }

    let po = created(setup(
        a,
        "short",
        "po-2",
        &purchase(&w, Some("Conformance Depot"), 10),
    ));
    setup(a, "short", "receive-cover", &receive(po, 5, 10));
    let (_, s) = state(a);
    assert_eq!(stock_of(&s, w.product), Some(2));
    assert_eq!(product(&s).count_short, 0, "the count's shortage first");
    assert_eq!(short_pieces(&s, 214), 0);
    let lot = u64::try_from(product(&s).lots.len() - 1).unwrap();
    let holds = |s: &ProjectionSnapshot| -> Vec<(u64, i64)> {
        book_sale(s, 214)
            .allocations
            .iter()
            .map(|x| (x.lot, x.piece_qty))
            .collect()
    };
    assert_eq!(holds(&s), [(lot, 1)]);
    consistent(a, "a receipt covering the count first");
    for (role, tag, intent, expected) in [
        (Role::Manager, "cancel-covered", cancel(214), 3),
        (Role::Owner, "restore-covered", restore(214), 2),
        (Role::Manager, "edit-covered-up", edit(5), -2),
        (Role::Manager, "edit-covered-down", edit(1), 2),
    ] {
        submit_as(a, role, tag, &intent);
        assert_eq!(stock(a), expected, "{tag}");
        consistent(a, tag);
    }
    let (_, s) = state(a);
    assert_eq!(
        holds(&s),
        [(lot, 1)],
        "the bill holds its piece of the receipt"
    );
    assert_eq!(short_pieces(&s, 214), 0);
    assert_eq!(
        book_sale(&s, 201).cost,
        cost,
        "the first bill's cost never moved"
    );
}

pub fn manager_pull<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    setup(a, "pull", "sale", &sale(&w, 141, 1, w.sell));
    let batch = a.pull(Role::Manager, None).unwrap();
    assert_eq!(batch.role, Role::Manager);
    let s = batch.snapshot.unwrap();
    assert!(s.owner.is_none());
    let owner = a.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    assert_eq!(s.customers, owner.customers);
    let book = &s.manager.as_ref().expect("the Manager's book").book;
    assert!(
        book.sales
            .iter()
            .any(|sale| sale.draft == DraftId::new(141))
    );
    assert!(
        book.sales
            .iter()
            .all(|sale| sale.cost.is_none() && sale.allocations.is_empty())
    );
    assert!(
        book.products
            .iter()
            .all(|p| p.buy.is_zero() && p.lots.is_empty())
    );
    assert!(s.sales.is_empty() && s.stock.is_empty());
    assert!(s.products.is_empty() && s.suppliers.is_empty() && s.receipts.is_empty());
    assert!(!s.catalog.is_empty());
    let current = a.pull(Role::Owner, None).unwrap();
    let owner_since = alm_sync::PullSince::new(current.checkpoint, current.as_of_ms);
    assert_eq!(
        a.pull(Role::Owner, Some(owner_since)).unwrap().snapshot,
        None
    );
    let mgr_since = alm_sync::PullSince::new(batch.checkpoint, batch.as_of_ms);
    let same_day = a.pull(Role::Manager, Some(mgr_since)).unwrap();
    assert_eq!(same_day.snapshot, None);
    assert_eq!(same_day.rows, None);
    let yesterday =
        alm_sync::PullSince::new(batch.checkpoint, batch.as_of_ms.saturating_sub(86_400_000));
    assert!(
        a.pull(Role::Manager, Some(yesterday))
            .unwrap()
            .snapshot
            .is_some()
    );
}

/// Two devices of one account each mint their first request ID: both post, with no conflict.
/// An identical retry from either returns its original receipt; reusing the other device's ID
/// with another intent is refused, as is one `account-n` ID minted by both (the earlier form).
pub fn two_devices<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let mint = |device: &str| {
        RequestId::new(&format!(
            "{}-1",
            alm_sync::request_prefix("conf-shop", device)
        ))
        .unwrap()
    };
    let (first, second) = (mint("dev-00000000000000a1"), mint("dev-00000000000000b2"));
    assert_ne!(first, second);
    let (sale_a, sale_b) = (sale(&w, 161, 1, w.sell), sale(&w, 162, 1, w.sell));
    let Ok(Outcome::Sale(receipt_a)) = a.submit(Role::Owner, &first, &sale_a) else {
        panic!("device A posts")
    };
    let Ok(Outcome::Sale(receipt_b)) = a.submit(Role::Owner, &second, &sale_b) else {
        panic!("device B's first command posts too")
    };
    assert_ne!(receipt_a.invoice, receipt_b.invoice);
    let after = state(a);
    assert_eq!(
        a.submit(Role::Owner, &second, &sale_b),
        Ok(Outcome::Sale(receipt_b))
    );
    assert_eq!(
        a.submit(Role::Owner, &first, &sale_a),
        Ok(Outcome::Sale(receipt_a))
    );
    assert_eq!(
        a.submit(Role::Owner, &first, &sale(&w, 163, 1, w.sell)),
        Err(AuthorityError::Conflict)
    );
    let shared = RequestId::new("conf-shop-1").unwrap();
    a.submit(Role::Owner, &shared, &sale(&w, 164, 1, w.sell))
        .unwrap();
    let before = state(a);
    assert_eq!(
        a.submit(Role::Owner, &shared, &sale(&w, 165, 1, w.sell)),
        Err(AuthorityError::Conflict),
        "one ID from two devices is a conflict"
    );
    assert_eq!(state(a), before);
    assert_ne!(after, before);
}

/// Two devices of one account each post their first draft: both are numbered 1 on their device
/// but carry the device's origin, so neither is refused as already posted and each gets its
/// own invoice. The same draft again (new request) is already posted; cancelling device B's
/// draft 1 leaves device A's and the earlier bare draft 1 alone.
pub fn two_devices_first_draft<A: SalesAuthority>(a: &mut A) {
    let w = world(a);
    let origin = |device: &str| alm_sync::request_prefix("conf-shop", device);
    let first_draft =
        |device: &str| DraftId::scoped(&origin(device), 1).expect("a device's draft ID");
    let (draft_a, draft_b) = (
        first_draft("dev-00000000000000e1"),
        first_draft("dev-00000000000000f2"),
    );
    assert_eq!((draft_a.value(), draft_b.value()), (1, 1));
    assert_ne!(draft_a, draft_b);
    let legacy = setup(a, "firstdraft", "legacy", &sale(&w, 1, 1, w.sell));
    let request = |device: &str| {
        RequestId::new(&format!("{}-1", origin(device))).expect("a device's request ID")
    };
    let Ok(Outcome::Sale(receipt_a)) = a.submit(
        Role::Owner,
        &request("dev-00000000000000e1"),
        &draft_sale(&w, draft_a, 2, w.sell),
    ) else {
        panic!("device A's first draft posts")
    };
    let Ok(Outcome::Sale(receipt_b)) = a.submit(
        Role::Owner,
        &request("dev-00000000000000f2"),
        &draft_sale(&w, draft_b, 2, w.sell),
    ) else {
        panic!("device B's first draft posts too")
    };
    let Outcome::Sale(legacy) = legacy else {
        panic!("a sale receipt")
    };
    assert_eq!((receipt_a.draft, receipt_b.draft), (draft_a, draft_b));
    assert_ne!(receipt_a.invoice, receipt_b.invoice);
    assert_ne!(receipt_a.invoice, legacy.invoice);
    let before = state(a);
    assert_eq!(
        a.submit(
            Role::Owner,
            &req("firstdraft", "again"),
            &draft_sale(&w, draft_b, 2, w.sell)
        ),
        Err(AuthorityError::AlreadyPosted)
    );
    assert_eq!(state(a), before);
    let (_, s) = &before;
    for (draft, receipt) in [(draft_a, receipt_a), (draft_b, receipt_b)] {
        let row = s
            .sales
            .iter()
            .find(|x| x.draft_id == draft)
            .expect("listed");
        assert_eq!(
            (row.invoice, row.packets),
            (receipt.invoice, receipt.quantity)
        );
    }
    // The core cancels only the latest stock movement: the last-posted bill, device B's.
    setup(
        a,
        "firstdraft",
        "cancel",
        &Intent::CancelSale {
            draft: draft_b,
            reason: None,
        },
    );
    let (_, s) = state(a);
    let cancelled = |draft: DraftId| {
        s.sales
            .iter()
            .find(|x| x.draft_id == draft)
            .unwrap()
            .cancelled
    };
    assert!(cancelled(draft_b));
    assert!(!cancelled(draft_a));
    assert!(!cancelled(DraftId::new(1)));
}

/// 24 pieces to a packet, and 5.
const BOX: u64 = 791;
const FIVE: u64 = 792;
const SPLIT_BOX: &str = "Conformance Box has 24 pieces in a packet: this quantity would split a \
                         piece. Enter one that comes to whole pieces.";
const SPLIT_FIVE: &str = "Conformance Five has 5 pieces in a packet: this quantity would split a \
                          piece. Enter one that comes to whole pieces.";
const PART_PIECE: &str = "Pieces of Conformance Box must be a whole number.";

fn q(text: &str) -> Quantity {
    Quantity::parse_signed(text).unwrap()
}

/// The box at ₹100.01 a packet and the five-piece one at ₹55, with nothing in stock.
fn part_products<A: SalesAuthority>(a: &mut A) -> World {
    for (id, tag, item, pack, sell) in [
        (BOX, "box", "Conformance Box", 24, 10_001),
        (FIVE, "five", "Conformance Five", 5, 5_500),
    ] {
        let terms = ProductTerms {
            pack: std::num::NonZeroU32::new(pack),
            ..product(id, true, item, sell)
        };
        setup(a, "part", tag, &Intent::SaveProduct(terms));
    }
    world(a)
}

fn part_order(product: Option<u64>, item: &str, cases: &str) -> PurchaseOrderTerms {
    PurchaseOrderTerms {
        supplier: Some((None, "Conformance Depot".into())),
        date: Some(day()),
        note: String::new(),
        lines: vec![PurchaseLineTerms {
            item: item.into(),
            product,
            ordered: q(cases),
            rate: money(4_800),
        }],
    }
}

fn part_receive(po: u64, cases: &str, rate: i64, remaining: &str) -> Intent {
    Intent::ReceivePurchaseOrder {
        po,
        date: Some(day()),
        today: day(),
        lines: vec![(q(cases), money(rate))],
        remaining: vec![q(remaining)],
    }
}

/// Refused for both roles in these words, with nothing changed.
fn refused<A: SalesAuthority>(a: &mut A, tag: &str, intent: &Intent, words: &str) {
    let before = state(a);
    for (role, tag) in [
        (Role::Owner, format!("{tag}-owner")),
        (Role::Manager, format!("{tag}-manager")),
    ] {
        if role == Role::Owner || manager_may(intent) {
            // The hosted function's words come after its SQLSTATE and `invalid_terms`.
            let result = a.submit(role, &req("part-refused", &tag), intent);
            assert!(
                matches!(&result, Err(AuthorityError::Rejected(why)) if why.ends_with(words)),
                "{tag}: {result:?}"
            );
        }
    }
    assert_eq!(state(a), before, "{tag}: a refusal left an effect");
}

/// Pieces of `product` in stock, and in each lot received.
fn pieces(s: &ProjectionSnapshot, product: u64) -> (i64, Vec<u32>) {
    let book = &s.owner.as_ref().unwrap().book;
    let row = book.products.iter().find(|p| p.id == product).unwrap();
    let lots = row.lots.iter().filter(|lot| lot.date.is_some());
    (row.piece_qty, lots.map(|lot| lot.piece_qty).collect())
}

/// DEC-044: a part of a packet is ordered and received by either role when it comes to whole
/// pieces, and is kept as typed; an item that is not in the list has no pack to split.
pub fn part_purchase_orders<A: SalesAuthority>(a: &mut A) {
    part_products(a);
    let save =
        |cases: &str| Intent::SavePurchaseOrder(part_order(Some(BOX), "Conformance Box", cases));
    let ordered = |s: &ProjectionSnapshot| {
        let orders = &s.owner.as_ref().unwrap().purchase_orders;
        orders.iter().any(|o| o.lines[0].ordered == q("1.5"))
    };
    let po = created(exercise(
        a,
        "part-po",
        &save("1.5"),
        &save("1.25"),
        None,
        Some(&save("0.01")),
        ordered,
    ));
    refused(a, "po", &save("0.01"), SPLIT_BOX);
    let edit = |product, item: &str, cases: &str| Intent::EditPurchaseOrder {
        po,
        edits: 0,
        terms: part_order(Some(product), item, cases),
    };
    refused(
        a,
        "po-edit",
        &edit(FIVE, "Conformance Five", "2.5"),
        SPLIT_FIVE,
    );
    setup(a, "part-po", "edit", &edit(BOX, "Conformance Box", "2.5"));

    let goods = |cases: &str, remaining: &str| Intent::ReceiveGoods {
        po,
        date: Some(day()),
        today: day(),
        lines: vec![q(cases)],
        remaining: vec![q(remaining)],
    };
    exercise(
        a,
        "part-goods",
        &goods("0.25", "2.5"),
        &goods("0.5", "2.5"),
        Some(&goods("0.25", "2.25")),
        Some(&goods("0.01", "2.5")),
        |s| order_line(s, po) == Some((q("0.25"), q("2.25"))) && pieces(s, BOX) == (6, vec![6]),
    );
    refused(a, "goods", &goods("0.01", "2.25"), SPLIT_BOX);
    let split = part_receive(po, "0.01", 9_600, "2.25");
    refused(a, "receive", &split, SPLIT_BOX);
    setup(
        a,
        "part-po",
        "receive",
        &part_receive(po, "1.125", 9_600, "2.25"),
    );
    let (_, s) = state(a);
    assert_eq!(order_line(&s, po), Some((q("1.375"), q("1.125"))));
    assert_eq!(pieces(&s, BOX), (33, vec![6, 27]));
    let book = &s.owner.as_ref().unwrap().book;
    let row = book.products.iter().find(|p| p.id == BOX).unwrap();
    assert_eq!(row.stock, 1, "a whole packet and nine pieces");
    let order = book.purchasing.orders.iter().find(|o| o.id == po).unwrap();
    let received: Vec<_> = order.lines[0].receipts.iter().map(|r| r.quantity).collect();
    assert_eq!(received, [q("0.25"), q("1.125")]);
    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    assert!(manager.owner.is_none(), "a Manager pulls no Owner values");
    let seen = &manager.manager.unwrap().book.purchasing.orders;
    let seen = seen.iter().find(|o| o.id == po).unwrap();
    assert_eq!(
        (seen.lines[0].ordered, seen.lines[0].received),
        (q("2.5"), q("1.375"))
    );
    assert_eq!(seen.lines[0].rate, money(0), "a Manager pulls no rate");

    setup(
        a,
        "part-po",
        "close",
        &Intent::ClosePurchaseOrder {
            po,
            remaining: vec![q("1.125")],
        },
    );
    assert_eq!(order_line(&state(a).1, po), Some((q("1.375"), q("0"))));
    // More than is left takes what is left.
    let unlisted = part_order(None, "Conformance Unlisted", "0.333");
    let po = created(setup(
        a,
        "part-po",
        "unlisted",
        &Intent::SavePurchaseOrder(unlisted),
    ));
    let all = part_receive(po, "9.5", 0, "0.333");
    setup(a, "part-po", "unlisted-receive", &all);
    assert_eq!(order_line(&state(a).1, po), Some((q("0.333"), q("0"))));
}

/// Lots of 6 pieces at ₹2 and 48 at ₹3.
fn part_stock<A: SalesAuthority>(a: &mut A) -> World {
    let w = part_products(a);
    let po = created(setup(
        a,
        "part",
        "po",
        &Intent::SavePurchaseOrder(part_order(Some(BOX), "Conformance Box", "2.25")),
    ));
    let first = part_receive(po, "0.25", 4_800, "2.25");
    setup(a, "part", "first-lot", &first);
    setup(a, "part", "second-lot", &part_receive(po, "2", 7_200, "2"));
    w
}

fn part_line(product: u64, quantity: &str) -> DraftLine {
    DraftLine::new(ProductId::new(product), q(quantity))
}

fn part_row(quantity: &str, components: &[(u64, &str, alm_core::SaleUnit)]) -> alm_core::CrateRow {
    let components = components
        .iter()
        .map(|&(product, each, unit)| {
            alm_core::CrateComponent::new(ProductId::new(product), q(each), unit)
        })
        .collect();
    alm_core::CrateRow::new(q(quantity), components)
        .with_price("Conformance Party".into(), money(20_101))
}

fn part_sale(
    w: &World,
    draft: u64,
    lines: Vec<(DraftLine, i64)>,
    crates: Vec<alm_core::CrateRow>,
) -> Intent {
    let Intent::PostSale(mut sale) = sale(w, draft, 1, w.sell) else {
        unreachable!("a sale")
    };
    let (lines, prices): (Vec<_>, Vec<_>) = lines.into_iter().unzip();
    let mut bill = ProvisionalDraft::new(sale.draft.id(), lines)
        .with_customer(sale.draft.customer().clone())
        .with_bill_date(sale.draft.bill_date())
        .with_loading_rate(money(149));
    for row in crates {
        bill.add_crate_row(row);
    }
    sale.draft = bill;
    sale.prices = prices.into_iter().map(money).collect();
    sale.paid = money(0);
    Intent::PostSale(sale)
}

fn part_edit(
    w: &World,
    draft: u64,
    revision: u64,
    lines: Vec<alm_core::confirmation::EditedLine>,
    crates: Vec<alm_core::confirmation::EditedCrate>,
) -> Intent {
    Intent::EditBill {
        draft: DraftId::new(draft),
        edit: Box::new(alm_core::confirmation::BillEdit {
            revision,
            customer: DraftCustomer::Selected {
                id: DraftCustomerId::new(w.customer.0.clone()),
                name: w.customer.1.clone(),
            },
            date: day(),
            mode: alm_core::confirmation::PaymentMode::Cash,
            paid: money(0),
            loading_rate: money(149),
            lines,
            crates,
            note: None,
        }),
    }
}

/// `(line, lot pieces)` in the order the bill took them.
fn taken(sale: &alm_core::projection::book::BookSale) -> Vec<(u64, i64)> {
    let taken = sale.allocations.iter();
    taken.map(|x| (x.line, x.piece_qty)).collect()
}

/// DEC-044: half a packet out of two lots, its amount and its loading rounded once each; then
/// edited, cancelled and restored, always in whole pieces; one that splits a piece is refused.
pub fn part_packet_over_two_lots<A: SalesAuthority>(a: &mut A) {
    use alm_core::confirmation::EditedLine;
    let w = part_stock(a);
    let half = |draft: u64, quantity: &str, price: i64| {
        part_sale(&w, draft, vec![(part_line(BOX, quantity), price)], vec![])
    };
    let outcome = exercise(
        a,
        "part-sale",
        &half(301, "0.5", 10_001),
        &half(301, "0.75", 10_001),
        Some(&half(302, "0.5", 10_002)),
        Some(&half(303, "0.01", 10_001)),
        |s| sale_of(s, 301).is_some() && pieces(s, BOX) == (42, vec![0, 42]),
    );
    // ₹50.005 → ₹50.01 and ₹0.745 → ₹0.75; no whole packet.
    assert!(
        matches!(outcome, Outcome::Sale(r) if r.total == money(5_076) && r.quantity == 0),
        "{outcome:?}"
    );
    let (_, s) = state(a);
    let sold = book_sale(&s, 301);
    assert_eq!(sold.lines[0].quantity, q("0.5"));
    assert_eq!(taken(&sold), [(0, 6), (0, 6)]);
    assert_eq!(sold.cost, Some(money(6 * 200 + 6 * 300)));
    let manager = a.pull(Role::Manager, None).unwrap().snapshot.unwrap();
    let book = manager.manager.unwrap().book;
    let seen = book.sales.iter().find(|x| x.draft == DraftId::new(301));
    let seen = seen.unwrap();
    assert_eq!((seen.lines[0].quantity, seen.cost), (q("0.5"), None));

    let five = |quantity: &str| vec![(part_line(FIVE, quantity), 5_500)];
    refused(
        a,
        "sale",
        &part_sale(&w, 304, five("0.5"), vec![]),
        SPLIT_FIVE,
    );
    let piece = part_line(BOX, "1.5").with_unit(alm_core::SaleUnit::Piece);
    let piece = piece.with_rate(Some(money(500)));
    let piece = part_sale(&w, 304, vec![(piece, 500)], vec![]);
    refused(a, "piece", &piece, PART_PIECE);

    let kept = |quantity: &str| EditedLine {
        keep: Some(0),
        line: part_line(BOX, quantity),
        price: money(10_001),
    };
    let added = |quantity: &str| EditedLine {
        keep: None,
        line: part_line(FIVE, quantity),
        price: money(5_500),
    };
    let edit = |lines| part_edit(&w, 301, 0, lines, vec![]);
    refused(a, "edit-kept", &edit(vec![kept("0.01")]), SPLIT_BOX);
    refused(
        a,
        "edit-added",
        &edit(vec![kept("0.5"), added("0.5")]),
        SPLIT_FIVE,
    );
    // Beyond the stock too (DEC-041): one piece of the five-piece packet, short.
    let edited = edit(vec![kept("0.75"), added("0.2")]);
    let outcome = a.submit(Role::Manager, &req("part-sale", "edit"), &edited);
    // ₹75.0075, ₹11, and 0.95 packets at ₹1.49.
    assert!(
        matches!(outcome, Ok(Outcome::Sale(r)) if r.total == money(7_501 + 1_100 + 142)),
        "{outcome:?}"
    );
    let (_, s) = state(a);
    let edited = book_sale(&s, 301);
    assert_eq!(pieces(&s, BOX), (36, vec![0, 36]));
    assert_eq!(pieces(&s, FIVE).0, -1);
    assert_eq!(edited.lines[0].quantity, q("0.75"));
    assert_eq!(edited.lines[1].quantity, q("0.2"));

    let cancel = Intent::CancelSale {
        draft: DraftId::new(301),
        reason: None,
    };
    setup(a, "part-sale", "cancel", &cancel);
    assert_eq!(pieces(&state(a).1, BOX), (54, vec![6, 48]));
    assert_eq!(pieces(&state(a).1, FIVE).0, 0);
    let restore = Intent::RestoreSale {
        draft: DraftId::new(301),
    };
    setup(a, "part-sale", "restore", &restore);
    let (_, s) = state(a);
    let restored = book_sale(&s, 301);
    assert_eq!(pieces(&s, BOX), (36, vec![0, 36]));
    assert_eq!(pieces(&s, FIVE).0, -1);
    assert_eq!((restored.total, restored.cost), (edited.total, edited.cost));
    assert_eq!(restored.lines, edited.lines);
}

/// DEC-044: half a crate takes half of each thing in it, a repeated product line by line, and is
/// refused when one of them would be split; a saved crate holds part packets the same way.
pub fn part_crates<A: SalesAuthority>(a: &mut A) {
    use alm_core::SaleUnit::{Case, Piece};
    use alm_core::confirmation::EditedCrate;
    let w = part_stock(a);
    let contents = [
        (BOX, "1", Case),
        (FIVE, "2", Case),
        (BOX, "0.5", Case),
        (BOX, "6", Piece),
    ];
    let bill =
        |draft: u64, crates: &str| part_sale(&w, draft, vec![], vec![part_row(crates, &contents)]);
    let outcome = exercise(
        a,
        "part-crate",
        &bill(311, "0.5"),
        &bill(311, "1"),
        None,
        Some(&bill(312, "0.25")),
        |s| sale_of(s, 311).is_some() && pieces(s, BOX) == (33, vec![0, 33]),
    );
    // Half of ₹201.01 → ₹100.51; ½ + 1 + ¼ + ⅛ packets at ₹1.49 → ₹2.79.
    assert!(
        matches!(outcome, Outcome::Sale(r) if r.total == money(10_330) && r.quantity == 1),
        "{outcome:?}"
    );
    let (_, s) = state(a);
    let sold = book_sale(&s, 311);
    assert_eq!(sold.crate_rows[0].quantity, q("0.5"));
    assert_eq!(sold.crate_rows[0].components[2], (BOX, q("0.5"), false));
    assert_eq!(taken(&sold), [(0, 6), (0, 6), (2, 6), (3, 3)]);
    assert_eq!(pieces(&s, FIVE).0, -5);

    let split = [(BOX, "1", Case), (FIVE, "1", Case)];
    let split = part_sale(
        &w,
        312,
        vec![(part_line(BOX, "0.5"), 10_001)],
        vec![part_row("0.5", &split)],
    );
    refused(a, "crate", &split, SPLIT_FIVE);
    let half_piece = part_row("2", &[(BOX, "0.5", Piece)]);
    let half_piece = part_sale(&w, 312, vec![], vec![half_piece]);
    refused(a, "crate-piece", &half_piece, PART_PIECE);
    let more = |quantity: &str| {
        let row = EditedCrate {
            keep: Some(0),
            row: part_row(quantity, &contents),
        };
        part_edit(&w, 311, 0, vec![], vec![row])
    };
    refused(a, "crate-edit", &more("0.25"), SPLIT_FIVE);
    setup(a, "part-crate", "edit", &more("1.5"));
    let (_, s) = state(a);
    // 63 pieces of the box: nine beyond the stock.
    assert_eq!(pieces(&s, BOX), (-9, vec![0, 0]));
    assert_eq!(sale_of(&s, 311).unwrap().total, money(30_152 + 838));

    let saved = |cases: &str| {
        Intent::SaveCrate(CrateTerms {
            id: None,
            name: "Conformance Half".into(),
            price: money(12_001),
            components: vec![(BOX, q(cases), false), (BOX, q("6"), true)],
        })
    };
    refused(a, "saved", &saved("0.01"), SPLIT_BOX);
    let template = created(setup(a, "part-crate", "save", &saved("0.5")));
    let sell = |draft: u64, crates: &str| {
        Intent::SellCrate(alm_sync::CrateSale {
            draft: DraftId::new(draft),
            template,
            quantity: q(crates),
            customer: w.customer.clone(),
            date: day(),
            paid: money(0),
            rate: money(12_001),
            components: vec![(BOX, q("0.5"), false), (BOX, q("6"), true)],
            mode: alm_core::confirmation::PaymentMode::Cash,
            note: String::new(),
        })
    };
    refused(a, "saved-sale", &sell(313, "0.25"), SPLIT_BOX);
    let outcome = a.submit(Role::Manager, &req("part-crate", "sell"), &sell(313, "0.5"));
    assert!(
        matches!(outcome, Ok(Outcome::Sale(r)) if r.total == money(6_001)),
        "{outcome:?}"
    );
    assert_eq!(pieces(&state(a).1, BOX).0, -18);

    // The edit an earlier app left waiting names whole crates only.
    let waiting = |draft: u64, crates: u32| Intent::EditSale {
        draft: DraftId::new(draft),
        lines: vec![(crates, 20_101)],
    };
    setup(a, "part-crate", "waiting", &waiting(311, 1));
    let (_, s) = state(a);
    assert_eq!(pieces(&s, BOX).0, 3, "42 pieces of the box instead of 63");
    assert_eq!(sale_of(&s, 311).unwrap().total, money(20_101 + 559));
    let thin = part_row("2", &[(FIVE, "0.1", Case)]);
    let thin = part_sale(&w, 314, vec![], vec![thin]);
    setup(a, "part-crate", "thin", &thin);
    refused(a, "crate-waiting", &waiting(314, 1), SPLIT_FIVE);
}

/// Godown rows have no pack: cases are kept as typed, and a rename adds them exactly.
pub fn part_godown<A: SalesAuthority>(a: &mut A) {
    let row = |item: &str, cases: &str| Intent::SaveGodown {
        item: item.into(),
        cases: cases.into(),
        note: String::new(),
    };
    let cases = |s: &ProjectionSnapshot, item: &str| {
        s.godown.iter().find(|g| g.item == item).map(|g| g.cases)
    };
    part_products(a);
    exercise(
        a,
        "part-godown",
        &row("Conformance Box", "2.25"),
        &row("Conformance Box", "2.5"),
        None,
        Some(&row("Conformance Box", "")),
        |s| cases(s, "Conformance Box") == Some(q("2.25")),
    );
    for bad in ["1.0005", "-1", "1e2", "0,5", "."] {
        refused(
            a,
            &format!("godown-{}", bad.len()),
            &row("Conformance Box", bad),
            "Enter quantity (cases)",
        );
    }
    setup(a, "part-godown", "other", &row("Conformance Crated", ".5"));
    let renamed = Intent::SaveProduct(ProductTerms {
        reviewed: Some((money(3_000), money(10_001))),
        ..product(BOX, false, "Conformance Crated", 10_001)
    });
    setup(a, "part-godown", "rename", &renamed);
    let (_, s) = state(a);
    assert_eq!(cases(&s, "Conformance Crated"), Some(q("2.75")));
    assert_eq!(cases(&s, "Conformance Box"), None);
}

/// DEC-044 on a GST invoice, which moves no stock: a part case is kept as typed with its amount
/// to the paisa, whatever its pack; a part piece is refused.
pub fn part_gst<A: SalesAuthority>(a: &mut A) {
    let number = a
        .allocate_gst_number(Role::Owner, &gst_bill_key(61))
        .unwrap();
    let bill = |unit: GstUnit, quantity: &str, amount: i64| {
        let text = gst_bill_priced(61, number, "Part Buyer", 1_001);
        let mut bill = GstBill::from_record_text(&text).unwrap();
        let line = &mut bill.lines[0];
        (line.unit, line.quantity, line.amount) = (unit, q(quantity), money(amount));
        Intent::SaveReviewedGstBill {
            bill: bill.to_record_text().unwrap(),
            previous: None,
        }
    };
    for (tag, unit, quantity, amount, words) in [
        (
            "piece",
            GstUnit::Piece,
            "1.5",
            1_502,
            "A quantity of pieces must be a whole number",
        ),
        ("none", GstUnit::Case, "0", 0, ""),
    ] {
        refused_gst(a, tag, &bill(unit, quantity, amount), words);
    }
    // 0.5 × ₹10.01 is ₹5.005, half up.
    setup(a, "part-gst", "save", &bill(GstUnit::Case, "0.5", 501));
    let (_, s) = state(a);
    let saved = &s.owner.as_ref().unwrap().book.gst_bills;
    let line = &saved.iter().find(|bill| bill.id.0 == 61).unwrap().lines[0];
    assert_eq!((line.quantity, line.amount), (q("0.5"), money(501)));
}

fn refused_gst<A: SalesAuthority>(a: &mut A, tag: &str, intent: &Intent, words: &str) {
    let before = state(a);
    let result = a.submit(Role::Owner, &req("part-gst-refused", tag), intent);
    match words {
        "" => assert!(result.is_err(), "{tag}: {result:?}"),
        _ => assert!(
            matches!(&result, Err(AuthorityError::Rejected(why)) if why.ends_with(words)),
            "{tag}: {result:?}"
        ),
    }
    assert_eq!(state(a), before, "{tag}: a refusal left an effect");
}

/// One `#[test]` per case for an authority built by `$make`.
#[macro_export]
macro_rules! conformance_tests {
    ($make:expr $(, $mode:meta)?) => {
        $crate::conformance_tests!(
            $make; [$($mode)?];
            post_sale, cancel_sale, restore_sale, edit_sale, cancel_any_bill, edit_whole_bill, bill_note,
            record_receipt, receipt_note, edit_customer, delete_customer, save_cash_day, cash_day_notes,
            delete_cash_day, add_product, edit_product, product_tax_and_costs, rename_product_godown, delete_product, add_supplier, supplier_contacts,
            set_supplier_prices, save_purchase_order, edit_purchase_order, delete_purchase_order, receive_purchase_order, lot_sources,
            close_purchase_order, save_crate, sell_crate, sell_piece_crate, edit_crate_sale, cancel_crate_sale, mixed_sale_lifecycle, crate_only_bill, one_off_crate_bill, walk_in_sale_lifecycle, payment_on_a_bill, loose_pieces_and_typed_rates, delete_crate, set_reorder_default, save_shop_details, record_restore, import_legacy_schema3, save_opening, save_godown, delete_godown,
            count_stock, count_stock_exact_review, allocate_gst_number, save_gst_bill, gst_bill_with_paise, cancel_gst_bill, delete_gst_bill,
            import_gst_bill, manager_pull, lookup, two_devices, two_devices_first_draft,
            selling_more_than_stock, part_purchase_orders, part_packet_over_two_lots, part_crates, part_godown, part_gst
        );
        $crate::conformance_tests!(
            $make; [$($mode)?]; returns:
            goods_that_come_back, parts_that_come_back, money_given_back, cash_day_below_zero, gst_goods_that_come_back
        );
    };
    ($make:expr; $mode:tt; $module:ident: $($case:ident),+ $(,)?) => {
        $($crate::conformance_tests!(@case $make; $case; $module::$case; $mode);)+
    };
    ($make:expr; $mode:tt; $($case:ident),+ $(,)?) => {
        $($crate::conformance_tests!(@case $make; $case; $case; $mode);)+
    };
    (@case $make:expr; $name:ident; $($case:ident)::+; [$($mode:meta)?]) => {
        #[test]
        $(#[$mode])?
        fn $name() {
            let mut authority = $make.expect("the local authority fixture must be configured");
            conformance::$($case)::+(&mut authority);
        }
    };
}

#[macro_export]
macro_rules! legacy_conformance_tests {
    ($make:expr $(, $mode:meta)?) => {
        $crate::legacy_conformance_tests!(@case $make; legacy_import_a; import_legacy; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_b; import_legacy_b; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_source; import_legacy_source; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_old_map; import_legacy_old_map_refused; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_resolution; resolve_legacy_quarantine; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_below_zero; import_legacy_below_zero; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_parts; import_legacy_parts; [$($mode)?]);
        $crate::legacy_conformance_tests!(@case $make; legacy_import_returns; returns::import_legacy_returns; [$($mode)?]);
    };
    (@case $make:expr; $name:ident; $($case:ident)::+; [$($mode:meta)?]) => {
        #[test]
        $(#[$mode])?
        fn $name() {
            let mut authority = $make.expect("the authority fixture must be configured");
            conformance::$($case)::+(&mut authority);
        }
    };
}
