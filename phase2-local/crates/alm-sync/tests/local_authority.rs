//! The development authority simulation against the `SalesAuthority` contract.
use std::num::NonZeroU32;

use alm_core::confirmation::demo_fixture::{customer_id, directory, fixture};
use alm_core::confirmation::owner_billing::priced_draft;
use alm_core::{
    BillDate, DraftCustomer, DraftId, DraftLine, Money, ProductId, ProvisionalDraft, Role,
};
use alm_sync::{
    AuthorityError, Intent, LocalAuthority, Outcome, RequestId, SaleIntent, SalesAuthority,
};

fn day() -> BillDate {
    BillDate::new(2025, 4, 30).unwrap()
}

fn draft(id: u64, qty: u32) -> ProvisionalDraft {
    ProvisionalDraft::new(
        DraftId::new(id),
        vec![DraftLine::new(
            ProductId::new(1),
            NonZeroU32::new(qty).unwrap(),
        )],
    )
    .with_customer(DraftCustomer::Selected {
        id: customer_id(),
        name: "Synthetic Customer".into(),
    })
    .with_bill_date(Some(day()))
}

fn sale(authority: &LocalAuthority, id: u64, qty: u32) -> SaleIntent {
    let draft = draft(id, qty);
    let prices = priced_draft(authority.fixture(), Role::Owner, &draft)
        .unwrap()
        .lines
        .iter()
        .map(|line| line.unit_price)
        .collect();
    SaleIntent {
        draft,
        date: day(),
        paid: Money::from_minor_units(2_000),
        prices,
        mode: alm_core::confirmation::PaymentMode::Cash,
    }
}

fn request(text: &str) -> RequestId {
    RequestId::new(text).unwrap()
}

fn seeded() -> LocalAuthority {
    let mut authority =
        LocalAuthority::new(fixture().unwrap(), directory()).with_clock(|| 1_700_000_000_000);
    authority.set_role_caller(Role::Owner, "local-device", "local-owner");
    authority.set_role_caller(Role::Manager, "local-device", "local-manager");
    authority
}

#[test]
fn identical_retry_returns_the_original_receipt_and_reuse_conflicts() {
    let mut authority = seeded();
    let intent = sale(&authority, 1, 2);
    let first = authority
        .post_sale(Role::Owner, &request("trial-1"), &intent)
        .unwrap();
    assert_eq!((first.invoice, first.total.minor_units()), (1, 24_100));
    let checkpoint = authority.checkpoint();
    let again = authority
        .post_sale(Role::Owner, &request("trial-1"), &intent)
        .unwrap();
    assert_eq!(again, first);
    assert_eq!(authority.checkpoint(), checkpoint, "no second effect");
    let other = sale(&authority, 1, 3);
    assert_eq!(
        authority.post_sale(Role::Owner, &request("trial-1"), &other),
        Err(AuthorityError::Conflict)
    );
    assert_eq!(
        authority.post_sale(Role::Owner, &request("trial-2"), &intent),
        Err(AuthorityError::AlreadyPosted)
    );
    // DEC-034: a Manager posts through the same idempotent path.
    let manager = sale(&authority, 2, 1);
    let posted = authority
        .post_sale(Role::Manager, &request("trial-3"), &manager)
        .unwrap();
    assert_eq!(posted.invoice, 2);
    assert_eq!(
        authority.post_sale(Role::Manager, &request("trial-3"), &manager),
        Ok(posted)
    );
}

#[test]
fn stale_terms_and_failures_leave_no_effect() {
    let mut authority = seeded();
    let mut intent = sale(&authority, 1, 2);
    intent.prices = vec![Money::from_minor_units(1)];
    assert_eq!(
        authority.post_sale(Role::Owner, &request("trial-1"), &intent),
        Err(AuthorityError::StaleReview)
    );
    // DEC-041, DEC-044: neither the stock nor money given back refuses a sale; a loading rate
    // below zero still does.
    let mut loading_below_zero = sale(&authority, 1, 2);
    loading_below_zero.draft = loading_below_zero
        .draft
        .with_loading_rate(Money::from_minor_units(-1));
    assert!(matches!(
        authority.post_sale(Role::Owner, &request("trial-1"), &loading_below_zero),
        Err(AuthorityError::Rejected(_))
    ));
    assert_eq!(authority.checkpoint(), 0);
    assert_eq!(authority.status(Role::Owner, &request("trial-1")), Ok(None));
    let ok = sale(&authority, 1, 2);
    assert!(
        authority
            .post_sale(Role::Owner, &request("trial-1"), &ok)
            .is_ok()
    );
    let too_many = sale(&authority, 2, 500);
    assert!(
        authority
            .post_sale(Role::Owner, &request("trial-2"), &too_many)
            .is_ok()
    );
    assert!(authority.product_stock(ProductId::new(1)).unwrap() < 0);
}

#[test]
fn lost_response_commits_once_and_status_or_retry_resolves_it() {
    let mut authority = seeded();
    let intent = sale(&authority, 1, 2);
    authority.lose_next_response();
    assert_eq!(
        authority.post_sale(Role::Owner, &request("trial-1"), &intent),
        Err(AuthorityError::Unavailable)
    );
    let status = authority.status(Role::Owner, &request("trial-1")).unwrap();
    let Some(Outcome::Sale(receipt)) = status else {
        panic!("committed")
    };
    assert_eq!(
        authority.post_sale(Role::Owner, &request("trial-1"), &intent),
        Ok(receipt)
    );
    assert_eq!(authority.checkpoint(), 1);
    assert_eq!(
        authority.status(Role::Manager, &request("trial-1")),
        Err(AuthorityError::Denied)
    );
}

mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

#[test]
fn journal_replay_restores_state_requests_and_gst_numbers() {
    let dir = scratch_retry::create(&std::env::temp_dir(), "alm-sync-journal-").unwrap();
    let path = dir.join("journal.txt");
    let _ = std::fs::remove_file(&path);
    let mut authority = LocalAuthority::open(&path, fixture().unwrap(), directory()).unwrap();
    let intent = sale(&authority, 1, 2);
    let receipt = authority
        .post_sale(Role::Owner, &request("trial-1"), &intent)
        .unwrap();
    authority
        .record_receipt(
            Role::Owner,
            &request("trial-2"),
            "batch1-customer",
            day(),
            Money::from_minor_units(1_000),
            true,
        )
        .unwrap();
    authority
        .set_cancelled(
            Role::Owner,
            &request("trial-3"),
            alm_core::DraftId::new(1),
            true,
        )
        .unwrap();
    authority
        .set_cancelled(
            Role::Owner,
            &request("trial-4"),
            alm_core::DraftId::new(1),
            false,
        )
        .unwrap();
    let edited = authority
        .edit_sale(
            Role::Owner,
            &request("trial-5"),
            alm_core::DraftId::new(1),
            vec![(3, 11_800)],
        )
        .unwrap();
    assert_eq!(edited.total.minor_units(), 35_400);
    let gst = authority
        .allocate_gst_number(Role::Owner, "bill-a")
        .unwrap();
    assert_eq!(
        authority.allocate_gst_number(Role::Owner, "bill-a"),
        Ok(gst)
    );
    assert_eq!(
        authority.allocate_gst_number(Role::Owner, "bill-b"),
        Ok(gst + 1)
    );
    assert_eq!(
        authority.allocate_gst_number(Role::Manager, "bill-c"),
        Err(AuthorityError::Denied)
    );
    let before = authority.pull(Role::Owner, None).unwrap();
    drop(authority);

    let mut reopened = LocalAuthority::open(&path, fixture().unwrap(), directory()).unwrap();
    let after = reopened.pull(Role::Owner, None).unwrap();
    assert_eq!(after.checkpoint, before.checkpoint);
    assert_eq!(after.snapshot, before.snapshot);
    assert_eq!(
        reopened.post_sale(Role::Owner, &request("trial-1"), &intent),
        Ok(receipt)
    );
    assert_eq!(
        reopened.allocate_gst_number(Role::Owner, "bill-b"),
        Ok(gst + 1)
    );
    assert_eq!(
        reopened
            .pull(
                Role::Owner,
                Some(alm_sync::PullSince::new(after.checkpoint, after.as_of_ms))
            )
            .unwrap()
            .snapshot,
        None
    );
    std::fs::write(&path, "R\ttrial-9\tcancel draft=99\n").unwrap();
    assert!(LocalAuthority::open(&path, fixture().unwrap(), directory()).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn old_changed_packet_count_replays_without_admitting_new_blank_counts() {
    let dir = scratch_retry::create(&std::env::temp_dir(), "alm-count-replay-").unwrap();
    let path = dir.join("journal.txt");
    let mut shop = fixture().unwrap();
    shop.set_checkout_product(
        ProductId::new(1),
        alm_core::confirmation::ProductTerms {
            pack: NonZeroU32::new(3).unwrap(),
            piece_price: Money::from_minor_units(5_000),
            case_price: Money::from_minor_units(12_000),
        },
    )
    .unwrap();
    let count = shop
        .open_physical_count(Role::Owner, ProductId::new(1))
        .unwrap();
    let old = Intent::CountStock {
        product: 1,
        counted: count.on_hand + 1,
        fridge: None,
        date: day(),
        reason: None,
        note: None,
        on_hand: count.on_hand,
        loose: None,
        on_hand_pieces: None,
        pack: None,
    };
    let target = (count.on_hand + 1) * i64::from(count.pack);
    std::fs::write(
        &path,
        format!("R\told-count\t{}\t1700000000000\n", old.canonical()),
    )
    .unwrap();
    let recovered = LocalAuthority::open(&path, shop.clone(), directory()).unwrap();
    assert_eq!(
        recovered.fixture().product_stock_pieces(ProductId::new(1)),
        Some(target)
    );
    assert_eq!(
        recovered.lookup(Role::Owner, &request("old-count"), &old),
        Ok(alm_sync::Lookup::Committed(Outcome::Done))
    );
    let mut fresh = LocalAuthority::new(shop, directory());
    assert!(matches!(
        fresh.submit(Role::Owner, &request("new-count"), &old),
        Err(AuthorityError::Rejected(_))
    ));
    assert_eq!(fresh.checkpoint(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn exact_counts_allow_both_roles_and_preserve_atomicity() {
    use alm_core::confirmation::manual_cashbook::ManualCashBook;
    use alm_core::confirmation::{PhysicalCountInput, ProductTerms};
    let product = ProductId::new(1);
    for role in [Role::Owner, Role::Manager] {
        for (counted, loose, expected) in [
            (4, None, Some(27)),
            (4, Some(0), Some(24)),
            (4, Some(3), Some(27)),
            (5, None, None),
            (5, Some(0), Some(30)),
            (3, Some(8), Some(26)),
            (i64::from(u32::MAX), Some(1), None),
        ] {
            let mut shop = fixture().unwrap();
            shop.set_checkout_product(
                product,
                ProductTerms {
                    pack: NonZeroU32::new(6).unwrap(),
                    piece_price: Money::from_minor_units(2_000),
                    case_price: Money::from_minor_units(12_000),
                },
            )
            .unwrap();
            shop.submit_physical_count(
                Role::Owner,
                PhysicalCountInput {
                    product,
                    counted: "4",
                    loose: Some("3"),
                    on_hand_pieces: None,
                    pack: None,
                    fridge: None,
                    date: day(),
                    reason: None,
                    note: None,
                },
            )
            .unwrap();
            let mut authority = LocalAuthority::new(shop, directory());
            let before = authority
                .fixture()
                .owner_book(Role::Owner, &ManualCashBook::default())
                .unwrap();
            let id = request("exact-count");
            let intent = Intent::CountStock {
                product: 1,
                counted,
                loose,
                on_hand: 4,
                on_hand_pieces: Some(27),
                pack: Some(6),
                fridge: Some(2),
                date: day(),
                reason: None,
                note: None,
            };
            let result = authority.submit(role, &id, &intent);
            let held = authority
                .fixture()
                .open_physical_count(role, product)
                .unwrap();
            let after = authority
                .fixture()
                .owner_book(Role::Owner, &ManualCashBook::default())
                .unwrap();
            let moved = expected.is_some_and(|n| n != 27);
            assert_eq!(held.on_hand_pieces, expected.unwrap_or(27));
            assert_eq!(held.fridge, if expected.is_some() { 2 } else { 0 });
            assert_eq!(
                after.settings.movement,
                before.settings.movement + u64::from(moved)
            );
            if !moved {
                assert_eq!(after.products[0].lots, before.products[0].lots);
            }
            if expected.is_some() {
                assert_eq!(result, Ok(Outcome::Done));
            } else {
                assert!(matches!(result, Err(AuthorityError::Rejected(_))));
                assert_eq!(authority.status(role, &id), Ok(None));
                assert_eq!(authority.checkpoint(), 0);
            }
            let book = authority
                .pull(Role::Owner, None)
                .unwrap()
                .snapshot
                .unwrap()
                .owner
                .unwrap()
                .book;
            assert_eq!(book.activity.len(), usize::from(moved));
        }
        let mut single = seeded();
        let held = single.fixture().open_physical_count(role, product).unwrap();
        let intent = Intent::CountStock {
            product: 1,
            counted: 7,
            loose: None,
            on_hand: held.on_hand,
            on_hand_pieces: Some(held.on_hand_pieces),
            pack: Some(1),
            fridge: None,
            date: day(),
            reason: None,
            note: None,
        };
        assert_eq!(
            single.submit(role, &request("pack-one"), &intent),
            Ok(Outcome::Done)
        );
        assert_eq!(single.fixture().product_stock_pieces(product), Some(7));
    }
}

#[test]
fn count_review_goes_stale_when_pack_changes_even_at_zero_stock() {
    for role in [Role::Owner, Role::Manager] {
        let mut shop = fixture().unwrap();
        let terms = |pack| alm_core::confirmation::ProductTerms {
            pack: NonZeroU32::new(pack).unwrap(),
            piece_price: Money::from_minor_units(5_000),
            case_price: Money::from_minor_units(12_000),
        };
        shop.set_checkout_product(ProductId::new(1), terms(3))
            .unwrap();
        let current = shop
            .open_physical_count(Role::Owner, ProductId::new(1))
            .unwrap();
        let (pieces, pack) = (current.on_hand_pieces, current.pack);
        shop.submit_physical_count(
            Role::Owner,
            alm_core::confirmation::PhysicalCountInput {
                product: ProductId::new(1),
                counted: "0",
                loose: Some("0"),
                on_hand_pieces: Some(pieces),
                pack: Some(pack),
                fridge: None,
                date: day(),
                reason: None,
                note: None,
            },
        )
        .unwrap();
        let mut authority = LocalAuthority::new(shop, directory());
        let intent = Intent::CountStock {
            product: 1,
            counted: 0,
            fridge: Some(5),
            date: day(),
            reason: None,
            note: None,
            on_hand: 0,
            loose: None,
            on_hand_pieces: Some(0),
            pack: Some(3),
        };
        authority
            .fixture_mut()
            .set_checkout_product(ProductId::new(1), terms(4))
            .unwrap();
        let checkpoint = authority.checkpoint();
        let request = request("stale-pack");
        assert_eq!(
            authority.submit(role, &request, &intent),
            Err(AuthorityError::StaleReview)
        );
        assert_eq!(authority.checkpoint(), checkpoint);
        assert_eq!(authority.status(role, &request), Ok(None));
        assert_eq!(
            authority
                .fixture()
                .open_physical_count(Role::Owner, ProductId::new(1))
                .unwrap()
                .fridge,
            0
        );
    }
}

#[test]
fn count_review_goes_stale_after_a_one_piece_crate_sale_without_changing_whole_packets() {
    use alm_core::{CrateComponent, CrateRow, SaleUnit};
    let seed = alm_sync::shop_day::opening().unwrap();
    let product = alm_sync::shop_day::PRODUCT;
    let mut authority = LocalAuthority::new(seed.shop, seed.directory);
    let mut draft = ProvisionalDraft::new(DraftId::new(401), Vec::new())
        .with_customer(DraftCustomer::Selected {
            id: alm_core::DraftCustomerId::new(alm_sync::shop_day::CUSTOMER.into()),
            name: alm_sync::shop_day::NAME.into(),
        })
        .with_bill_date(Some(day()))
        .with_loading_rate(alm_sync::shop_day::LOADING);
    let push_piece = |draft: &mut ProvisionalDraft| {
        draft.add_crate_row(
            CrateRow::new(
                NonZeroU32::MIN,
                vec![CrateComponent::new(
                    product,
                    NonZeroU32::MIN,
                    SaleUnit::Piece,
                )],
            )
            .with_price("One Loose".into(), Money::from_minor_units(500)),
        );
    };
    push_piece(&mut draft);
    let post = |draft| SaleIntent {
        draft,
        date: day(),
        paid: Money::from_minor_units(0),
        prices: Vec::new(),
        mode: alm_core::confirmation::PaymentMode::Cash,
    };
    authority
        .post_sale(
            Role::Manager,
            &request("open-with-loose"),
            &post(draft.clone()),
        )
        .unwrap();
    let held = authority
        .fixture()
        .open_physical_count(Role::Manager, product)
        .unwrap();
    assert_eq!((held.on_hand, held.on_hand_pieces), (0, 1));
    let count = Intent::CountStock {
        product: product.value(),
        counted: held.on_hand,
        loose: None,
        on_hand: held.on_hand,
        on_hand_pieces: Some(held.on_hand_pieces),
        pack: Some(held.pack),
        fridge: Some(7),
        date: day(),
        reason: None,
        note: None,
    };
    let mut second = ProvisionalDraft::new(DraftId::new(402), Vec::new())
        .with_customer(draft.customer().clone())
        .with_bill_date(Some(day()))
        .with_loading_rate(alm_sync::shop_day::LOADING);
    push_piece(&mut second);
    authority
        .post_sale(
            Role::Manager,
            &request("one-piece-between-open-save"),
            &post(second),
        )
        .unwrap();
    for (role, key) in [
        (Role::Owner, "stale-owner"),
        (Role::Manager, "stale-manager"),
    ] {
        assert_eq!(
            authority.submit(role, &request(key), &count),
            Err(AuthorityError::StaleReview)
        );
        assert_eq!(authority.status(role, &request(key)), Ok(None));
    }
    let actual = authority
        .fixture()
        .open_physical_count(Role::Owner, product)
        .unwrap();
    assert_eq!(
        (actual.on_hand, actual.on_hand_pieces, actual.fridge),
        (0, 0, 0)
    );
}

/// DEC-034: a Manager's pull holds its customers and cost-free book beside the catalog, and no
/// owner values or sales list.
#[test]
fn the_manager_pull_holds_no_owner_values() {
    let mut authority = seeded();
    let intent = sale(&authority, 1, 2);
    authority
        .post_sale(Role::Owner, &request("trial-1"), &intent)
        .unwrap();
    let owner = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
    assert_eq!(owner.sales.len(), 1);
    assert!(owner.owner.is_some());
    let manager = authority.pull(Role::Manager, None).unwrap();
    assert_eq!(manager.role, Role::Manager);
    let manager = manager.snapshot.unwrap();
    assert!(manager.owner.is_none());
    assert!(manager.sales.is_empty() && manager.stock.is_empty());
    assert_eq!(manager.customers, owner.customers);
    assert_eq!(manager.manager.unwrap().book.sales.len(), 1);
    assert_eq!(manager.catalog.len(), 2);
    let _ = Intent::CancelSale {
        draft: alm_core::DraftId::new(1),
        reason: None,
    };
}

/// The simulation's pull carries the `pull_projection` rows: the same sections, and only the
/// catalog, customer names and cost-free book for a Manager; the Owner's other screens are
/// computed from its `book` rows.
#[test]
fn pull_uses_the_hosted_row_format() {
    let authority = LocalAuthority::new(fixture().unwrap(), directory());
    let keys = |role: Role| {
        let batch = authority.pull(role, None).unwrap();
        let wire = alm_sync::wire::encode_batch(&batch);
        assert_eq!(alm_sync::wire::decode_batch(&wire, role), Ok(batch));
        let mut keys: Vec<String> = wire["rows"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(_, v)| !v.is_null() && v.as_array().is_none_or(|a| !a.is_empty()))
            .map(|(k, _)| k.clone())
            .collect();
        keys.sort();
        (keys, wire)
    };
    let (manager, wire) = keys(Role::Manager);
    // DEC-034: and the Manager's cost-free book and New Bill loading charge, and the shop's
    // details it prints.
    assert_eq!(
        manager,
        ["catalog", "customer_names", "customers", "manager", "shop"]
    );
    assert!(!wire.to_string().contains("dev_state"));
    let text = wire.to_string().to_lowercase();
    for word in [
        "cost",
        "buy",
        "margin",
        "lots",
        "allocations",
        "quotes",
        "activity",
    ] {
        assert!(!text.contains(word), "{word} in a Manager pull");
    }
    let (owner, wire) = keys(Role::Owner);
    assert_eq!(
        owner,
        ["catalog", "customers", "owner", "products", "shop", "stock"]
    );
    let owner_keys: Vec<&String> = wire["rows"]["owner"].as_object().unwrap().keys().collect();
    assert!(owner_keys.iter().any(|k| *k == "book"));
    assert!(!wire.to_string().contains("dev_state"));
}

/// DEC-041: stock below zero round-trips for both roles; a Manager's rows carry no shortage.
#[test]
fn stock_below_zero_travels_in_the_hosted_row_format() {
    let mut authority = seeded();
    let round_trip = |authority: &LocalAuthority, role: Role| {
        let batch = authority.pull(role, None).unwrap();
        let wire = alm_sync::wire::encode_batch(&batch);
        assert_eq!(alm_sync::wire::decode_batch(&wire, role), Ok(batch));
        wire
    };
    for role in [Role::Owner, Role::Manager] {
        let text = round_trip(&authority, role).to_string();
        for key in ["count_short", "shorts", "next_short"] {
            assert!(
                !text.contains(key),
                "{key} in a {role:?} pull with no shortage"
            );
        }
    }
    let sale = Intent::PostSale(sale(&authority, 1, 53));
    authority
        .submit(Role::Manager, &request("below-sale"), &sale)
        .unwrap();
    let count = Intent::CountStock {
        product: 2,
        counted: -2,
        fridge: None,
        date: day(),
        reason: Some("count".into()),
        note: None,
        on_hand: 40,
        loose: Some(0),
        on_hand_pieces: Some(40),
        pack: Some(1),
    };
    authority
        .submit(Role::Manager, &request("below-count"), &count)
        .unwrap();

    let wire = round_trip(&authority, Role::Owner);
    let rows = &wire["rows"];
    let on_hand = |product: u64| {
        rows["stock"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["product"] == product)
            .map(|r| r["on_hand"].clone())
    };
    assert_eq!(
        (on_hand(1), on_hand(2)),
        (Some((-3).into()), Some((-2).into()))
    );
    let book = &rows["owner"]["book"];
    let product = |id: u64| {
        book["products"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(
        (product(1)["stock"].clone(), product(1)["piece_qty"].clone()),
        ((-3).into(), (-3).into())
    );
    assert!(product(1)["count_short"].is_null());
    assert_eq!(product(2)["count_short"], 2);
    assert_eq!(book["settings"]["next_short"], 1);
    assert_eq!(
        book["sales"][0]["shorts"],
        serde_json::json!([[0, 1, 3, 1, 7_000, 0, ["371000", "1", 53]]])
    );

    let manager = round_trip(&authority, Role::Manager);
    let text = manager.to_string();
    for word in ["shorts", "cost", "lots", "allocations"] {
        assert!(!text.contains(word), "{word} in a Manager pull");
    }
    let products = manager["rows"]["manager"]["book"]["products"]
        .as_array()
        .unwrap();
    let lime = products.iter().find(|p| p["id"] == 1).unwrap();
    assert_eq!(lime["piece_qty"], -3, "the Manager sees the same stock");
}

/// The reconciliation report for each synthetic legacy file, against what the authority holds
/// after the import (read back through a pull): every difference is explained by a quarantined
/// record except the numbering, where the authority's live series would reissue legacy numbers
/// (OPEN-003); the report computed before the import (dry run) is the same.
#[test]
fn legacy_imports_reconcile_against_the_authority_rows() {
    use alm_core::legacy::{LineStatus, dry_run_plan, live_numbers, reconcile};
    for (file, bytes, quarantined, unexplained) in [
        (
            "rehearsal-a",
            &include_bytes!("../../alm-core/tests/legacy/rehearsal-a.json")[..],
            4,
            2,
        ),
        (
            "rehearsal-b",
            &include_bytes!("../../alm-core/tests/legacy/rehearsal-b.json")[..],
            2,
            1,
        ),
    ] {
        let mut authority = seeded();
        let (backup, plan) = alm_core::legacy::import::plan_file(bytes).unwrap();
        let book = |a: &LocalAuthority| {
            a.pull(Role::Owner, None)
                .unwrap()
                .snapshot
                .unwrap()
                .owner
                .unwrap()
                .book
        };
        let before = book(&authority);
        let dry = dry_run_plan(&backup, &plan, &before.legacy, live_numbers(&before));
        let Ok(Outcome::Created(id)) = authority.submit(
            Role::Owner,
            &request(&format!("legacy-{file}")),
            &Intent::ImportLegacy(Box::new(plan)),
        ) else {
            panic!("{file}: imported")
        };
        let after = book(&authority);
        assert_eq!(
            after.settings, before.settings,
            "{file}: no live series moved"
        );
        assert_eq!(after.sales, before.sales, "{file}: nothing posted");
        let report = reconcile(&backup, &after.legacy, id, live_numbers(&after)).unwrap();
        assert_eq!(report, dry, "{file}: the dry run predicted the import");
        assert_eq!(report.quarantined.len(), quarantined, "{file}");
        let open: Vec<_> = report
            .sections
            .iter()
            .flat_map(|s| s.lines.iter().map(move |l| (s.name, l)))
            .filter(|(_, l)| matches!(l.status, LineStatus::Unexplained(_)))
            .map(|(s, l)| (s, l.key.clone()))
            .collect();
        assert_eq!(open.len(), unexplained, "{file}: {open:?}");
        assert!(
            open.iter()
                .all(|(s, _)| *s == "Numbering (shown, not issued)"),
            "{file}: {open:?}"
        );
    }
}

/// A device pull from a checkpoint carries only what changed: the device rebuilds from what it
/// holds and equals a full pull; a checkpoint older than the kept history, or rows held for
/// another role, get everything again; a Manager's changes carry no Owner rows.
#[test]
fn pulls_from_a_checkpoint_carry_only_the_changes() {
    use alm_core::projection::stored::{LIST_EDITS, NAMED_LISTS};
    for format in [LIST_EDITS, NAMED_LISTS] {
        pulls_carry_only_the_changes_in(format);
    }
}

fn pulls_carry_only_the_changes_in(format: u64) {
    use alm_core::projection::PulledRows;
    use alm_core::projection::stored::NAMED_LISTS;
    use alm_sync::delta::device_rows;
    let added = |delta: &serde_json::Value| -> usize {
        if format == NAMED_LISTS {
            return delta["added"].as_object().unwrap().len();
        }
        let lists = delta["lists"].as_object().unwrap().values();
        lists
            .filter_map(|list| list["put"].as_array().map(Vec::len))
            .sum()
    };
    let mut authority = seeded();
    authority.answer_in(format);
    for n in 1..=10 {
        let intent = sale(&authority, n, 1);
        authority
            .post_sale(Role::Owner, &request(&format!("trial-{n}")), &intent)
            .unwrap();
    }
    let first = authority.pull(Role::Owner, None).unwrap();
    let mut held = device_rows(None, &first).unwrap().unwrap();
    let full_size = match &first.rows {
        Some(PulledRows::Full { rows, .. }) => rows.to_string().len(),
        other => panic!("a full first pull: {other:?}"),
    };
    let manager_first = authority.pull(Role::Manager, None).unwrap();
    let mut manager_held = device_rows(None, &manager_first).unwrap().unwrap();
    let mut since = alm_sync::PullSince::new(first.checkpoint, first.as_of_ms);
    let mut manager_since =
        alm_sync::PullSince::new(manager_first.checkpoint, manager_first.as_of_ms);
    for (n, tag) in [(11, "trial-11"), (12, "trial-12")] {
        let intent = sale(&authority, n, 1);
        authority
            .post_sale(Role::Owner, &request(tag), &intent)
            .unwrap();
        let batch = authority.pull(Role::Owner, Some(since)).unwrap();
        let Some(PulledRows::Changes(delta)) = &batch.rows else {
            panic!("changes only: {:?}", batch.rows)
        };
        let rows_held: usize = held.lists.values().map(Vec::len).sum();
        let added = added(delta);
        assert!(
            added > 0 && added < rows_held,
            "{added} of {rows_held} rows"
        );
        assert!(full_size > 0);
        held = device_rows(Some(&held), &batch).unwrap().unwrap();
        let fresh = authority.pull(Role::Owner, None).unwrap();
        assert_eq!(Some(&held), device_rows(None, &fresh).unwrap().as_ref());
        let fresh = fresh.snapshot.unwrap();
        assert_eq!(held.snapshot(Role::Owner).unwrap(), fresh);
        since = alm_sync::PullSince::new(batch.checkpoint, batch.as_of_ms);
        let manager = authority.pull(Role::Manager, Some(manager_since)).unwrap();
        if let Some(PulledRows::Changes(delta)) = &manager.rows {
            let text = delta.to_string();
            assert!(
                !text.contains("\"owner\"") && !text.contains("cost"),
                "{text}"
            );
            manager_held = device_rows(Some(&manager_held), &manager).unwrap().unwrap();
            let snapshot = manager_held.snapshot(Role::Manager).unwrap();
            assert!(snapshot.owner.is_none());
        }
        manager_since = alm_sync::PullSince::new(manager.checkpoint, manager.as_of_ms);
    }
    // Nothing new: no rows at all.
    assert_eq!(authority.pull(Role::Owner, Some(since)).unwrap().rows, None);
    // History older than kept: everything again.
    authority.keep_changes(1);
    let _ = authority.pull(Role::Owner, None).unwrap();
    for (n, tag) in [(13, "trial-13"), (14, "trial-14"), (15, "trial-15")] {
        let intent = sale(&authority, n, 1);
        authority
            .post_sale(Role::Owner, &request(tag), &intent)
            .unwrap();
        let _ = authority.pull(Role::Owner, None).unwrap();
    }
    assert!(matches!(
        authority.pull(Role::Owner, Some(since)).unwrap().rows,
        Some(PulledRows::Full { .. })
    ));
    // Rows held for the Owner role while the authority now grants a Manager: everything.
    let latest = authority.pull(Role::Owner, None).unwrap();
    authority.set_granted(Some(Role::Manager));
    let batch = authority
        .pull(
            Role::Owner,
            Some(alm_sync::PullSince::new(
                latest.checkpoint.saturating_sub(1),
                latest.as_of_ms,
            )),
        )
        .unwrap();
    assert_eq!(batch.role, Role::Manager);
    assert!(matches!(batch.rows, Some(PulledRows::Full { .. })));
}

/// Pcs/Packet (DEC-035): a pack of six counts pieces; a declared pack changes only at zero stock.
#[test]
fn pcs_per_packet_saved_through_the_authority_counts_pieces_and_guards_changes() {
    let mut a = seeded();
    let mut step = 0;
    let mut submit = |a: &mut LocalAuthority, intent: &Intent| {
        step += 1;
        a.submit(Role::Owner, &request(&format!("pack-{step}")), intent)
    };
    let save = |pack: u32, new: bool| {
        Intent::SaveProduct(alm_sync::ProductTerms {
            id: 3,
            new,
            item: "Synthetic Six Pack".into(),
            brand: String::new(),
            buy: Money::from_minor_units(3_000),
            sell: Money::from_minor_units(6_000),
            reorder: None,
            reviewed: None,
            pack: NonZeroU32::new(pack),
            label: None,
            tax: None,
            costs: None,
        })
    };
    let book = |a: &LocalAuthority| {
        a.pull(Role::Owner, None)
            .unwrap()
            .snapshot
            .unwrap()
            .owner
            .unwrap()
            .book
    };
    let six = |a: &LocalAuthority| {
        let book = book(a);
        let product = book.products.iter().find(|p| p.id == 3).unwrap();
        let terms = book.checkout_terms.iter().find(|t| t.0 == 3).copied();
        (product.piece_qty, product.pack_size, terms.map(|t| t.1))
    };

    assert_eq!(submit(&mut a, &save(6, true)), Ok(Outcome::Done));
    let Ok(Outcome::Created(po)) = submit(
        &mut a,
        &Intent::SavePurchaseOrder(alm_sync::PurchaseOrderTerms {
            supplier: Some((None, "Synthetic Wholesale".into())),
            date: Some(day()),
            note: String::new(),
            lines: vec![alm_sync::PurchaseLineTerms {
                item: "Synthetic Six Pack".into(),
                product: Some(3),
                ordered: 5.into(),
                rate: Money::from_minor_units(3_000),
            }],
        }),
    ) else {
        panic!("the order is created")
    };
    let receive = Intent::ReceivePurchaseOrder {
        po,
        date: Some(day()),
        today: day(),
        lines: vec![(5.into(), Money::from_minor_units(3_000))],
        remaining: vec![5.into()],
    };
    assert_eq!(submit(&mut a, &receive), Ok(Outcome::Done));
    assert_eq!(six(&a), (30, 6, Some(6)));
    let loose = [(3, 4.into(), true)];
    let Ok(Outcome::Created(template)) = submit(
        &mut a,
        &Intent::SaveCrate(alm_sync::CrateTerms {
            id: None,
            name: "Loose Four".into(),
            price: Money::from_minor_units(4_000),
            components: loose.to_vec(),
        }),
    ) else {
        panic!("the crate is created")
    };
    let sold = submit(
        &mut a,
        &Intent::SellCrate(alm_sync::CrateSale {
            draft: DraftId::new(41),
            template,
            quantity: 1.into(),
            customer: ("batch1-customer".into(), "Synthetic Customer".into()),
            date: day(),
            paid: Money::from_minor_units(0),
            rate: Money::from_minor_units(4_000),
            components: loose.to_vec(),
            mode: alm_core::confirmation::PaymentMode::Cash,
            note: String::new(),
        }),
    );
    assert!(matches!(sold, Ok(Outcome::Sale(_))), "{sold:?}");
    assert_eq!(six(&a), (26, 6, Some(6)));

    assert_eq!(
        submit(&mut a, &save(12, false)),
        Err(AuthorityError::Rejected(
            alm_core::confirmation::PACKET_QUANTITY_WITH_STOCK.into()
        ))
    );
    assert_eq!(six(&a), (26, 6, Some(6)));

    let count = Intent::CountStock {
        product: 3,
        counted: 0,
        fridge: None,
        date: day(),
        reason: Some("count".into()),
        note: None,
        on_hand: 4,
        loose: Some(0),
        on_hand_pieces: Some(26),
        pack: Some(6),
    };
    assert_eq!(submit(&mut a, &count), Ok(Outcome::Done));
    assert_eq!(submit(&mut a, &save(12, false)), Ok(Outcome::Done));
    assert_eq!(six(&a), (0, 12, Some(12)));
}

/// DEC-040: a journal written before the Payment Mode (its sale lines name none) replays as cash
/// and stays byte for byte; an online and a Credit sale appended after it replay in their modes.
#[test]
fn a_journal_from_before_the_payment_mode_replays_as_cash_beside_online_and_credit_sales() {
    use alm_core::confirmation::PaymentMode;
    let dir = scratch_retry::create(&std::env::temp_dir(), "alm-paymode-journal-").unwrap();
    let path = dir.join("journal.txt");
    let earlier = "R\ttrial-1\tsale draft=1 customer=s:batch1-customer:Synthetic%20Customer billdate=2025-04-30 date=2025-04-30 paid=2000 lines=1x2@12050\t1700000000000\n";
    std::fs::write(&path, earlier).unwrap();
    let mut authority = LocalAuthority::open(&path, fixture().unwrap(), directory()).unwrap();
    for (id, mode) in [(2, PaymentMode::Online), (3, PaymentMode::Credit)] {
        let intent = SaleIntent {
            mode,
            ..sale(&authority, id, 1)
        };
        authority
            .submit(
                Role::Owner,
                &request(&format!("trial-{id}")),
                &Intent::PostSale(intent),
            )
            .unwrap();
    }
    let modes = |authority: &LocalAuthority| {
        let snapshot = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
        let mut sales: Vec<_> = snapshot.sales.iter().map(|s| (s.invoice, s.mode)).collect();
        sales.sort_unstable_by_key(|(invoice, _)| *invoice);
        let book = snapshot.owner.unwrap().book;
        assert_eq!(
            book.sales.iter().map(|s| s.mode).collect::<Vec<_>>(),
            sales.iter().map(|(_, mode)| *mode).collect::<Vec<_>>()
        );
        sales
    };
    let expected = [
        (1, PaymentMode::Cash),
        (2, PaymentMode::Online),
        (3, PaymentMode::Credit),
    ];
    assert_eq!(modes(&authority), expected);
    drop(authority);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with(earlier),
        "the earlier line is kept byte for byte"
    );
    let lines: Vec<_> = text.lines().collect();
    assert!(lines[1].contains(" mode=online\t") && lines[2].contains(" mode=credit\t"));
    let reopened = LocalAuthority::open(&path, fixture().unwrap(), directory()).unwrap();
    assert_eq!(modes(&reopened), expected);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A journal holding a cancel, a restore and a line-only edit written before Reasons and
/// whole-bill edits replays byte for byte; a cancel with a Reason and a whole-bill edit
/// appended after them replay to the same state, Reason and activity entry after a reopen.
#[test]
fn a_journal_replays_earlier_cancels_and_edits_beside_reasons_and_whole_bill_edits() {
    use alm_core::confirmation::{BillEdit, EditedLine, PaymentMode};
    let dir = scratch_retry::create(&std::env::temp_dir(), "alm-anybill-journal-").unwrap();
    let path = dir.join("journal.txt");
    let earlier = concat!(
        "R\ttrial-1\tsale draft=1 customer=s:batch1-customer:Synthetic%20Customer billdate=2025-04-30 date=2025-04-30 paid=2000 lines=1x2@12050\t1700000000000\n",
        "R\ttrial-2\tcancel draft=1\t1700000000001\n",
        "R\ttrial-3\trestore draft=1\t1700000000002\n",
        "R\ttrial-4\tedit draft=1 lines=3@11800\t1700000000003\n",
    );
    std::fs::write(&path, earlier).unwrap();
    let mut authority = LocalAuthority::open(&path, fixture().unwrap(), directory()).unwrap();
    authority
        .submit(
            Role::Owner,
            &request("trial-5"),
            &Intent::PostSale(sale(&authority, 2, 1)),
        )
        .unwrap();
    authority
        .submit(
            Role::Manager,
            &request("trial-6"),
            &Intent::CancelSale {
                draft: alm_core::DraftId::new(2),
                reason: Some("order returned".into()),
            },
        )
        .unwrap();
    let edit = Intent::EditBill {
        draft: alm_core::DraftId::new(1),
        edit: Box::new(BillEdit {
            revision: 3,
            customer: alm_core::DraftCustomer::Selected {
                id: alm_core::DraftCustomerId::new("batch1-market".into()),
                name: "Synthetic Market".into(),
            },
            date: day(),
            mode: PaymentMode::Online,
            paid: Money::from_minor_units(10_000),
            loading_rate: Money::from_minor_units(0),
            lines: vec![
                EditedLine {
                    keep: Some(0),
                    line: DraftLine::new(alm_core::ProductId::new(1), NonZeroU32::new(1).unwrap()),
                    price: Money::from_minor_units(11_800),
                },
                EditedLine {
                    keep: None,
                    line: DraftLine::new(alm_core::ProductId::new(1), NonZeroU32::new(2).unwrap()),
                    price: Money::from_minor_units(12_050),
                },
            ],
            crates: Vec::new(),
            note: None,
        }),
    };
    let receipt = authority
        .submit(Role::Manager, &request("trial-7"), &edit)
        .unwrap();
    assert!(
        matches!(receipt, Outcome::Sale(r) if r.invoice == 1 && r.total.minor_units() == 35_900)
    );
    let seen = |authority: &LocalAuthority| {
        let snapshot = authority.pull(Role::Owner, None).unwrap().snapshot.unwrap();
        let mut sales: Vec<_> = snapshot
            .sales
            .iter()
            .map(|s| {
                (
                    s.invoice,
                    s.customer.clone(),
                    s.total.minor_units(),
                    s.cancelled,
                    s.cancel_reason.clone(),
                )
            })
            .collect();
        sales.sort();
        let book = snapshot.owner.unwrap().book;
        let cancels: Vec<_> = book
            .activity
            .iter()
            .filter(|r| r.kind == "bill-cancel")
            .map(|r| r.detail.clone())
            .collect();
        (sales, cancels)
    };
    let expected = (
        vec![
            (1, "Synthetic Market".to_owned(), 35_900, false, None),
            (
                2,
                "Synthetic Customer".to_owned(),
                12_050,
                true,
                Some("order returned".to_owned()),
            ),
        ],
        vec![String::new(), "order returned".to_owned()],
    );
    assert_eq!(seen(&authority), expected);
    drop(authority);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.starts_with(earlier),
        "earlier lines kept byte for byte"
    );
    assert!(text.contains("\tcancel draft=2 reason=order%20returned\t"));
    assert!(text.contains("\teditbill draft=1 rev=3 customer=s:batch1-market:Synthetic%20Market "));
    let reopened = LocalAuthority::open(&path, fixture().unwrap(), directory()).unwrap();
    assert_eq!(seen(&reopened), expected);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Both the app and the HTML show only the last 200 activity entries; the pull carries them
/// oldest first while the authority keeps the full history internally.
#[test]
fn owner_pull_carries_the_last_200_activity_entries_in_order() {
    let mut authority = seeded();
    for n in 1..=205_u64 {
        authority
            .post_sale(
                Role::Owner,
                &request(&format!("act-{n}")),
                &sale(&authority, n, 1),
            )
            .unwrap();
    }
    let book = authority
        .pull(Role::Owner, None)
        .unwrap()
        .snapshot
        .unwrap()
        .owner
        .unwrap()
        .book;
    assert_eq!(book.activity.len(), 200);
    let subjects: Vec<_> = book.activity.iter().map(|r| r.subject.as_str()).collect();
    let expected: Vec<_> = (6..=205_u64)
        .map(|n| format!("#{n} Synthetic Customer"))
        .collect();
    let expected_refs: Vec<_> = expected.iter().map(String::as_str).collect();
    assert_eq!(subjects, expected_refs);
}

/// Two products with less than a packet on hand change places by their pieces while both rows
/// still say 0 packets: the changes still fit what the device holds.
#[test]
fn pieces_that_change_no_stock_row_fit_what_a_device_holds() {
    use alm_sync::delta::device_rows;
    let mut authority = seeded();
    authority.answer_in(alm_core::projection::stored::LIST_EDITS);
    let mut n = 0;
    let mut send = |authority: &mut LocalAuthority, intent: Intent| {
        n += 1;
        authority
            .submit(Role::Owner, &request(&format!("pieces-{n}")), &intent)
            .unwrap();
    };
    for (id, item) in [(91, "Synthetic Box"), (92, "Synthetic Tray")] {
        let terms = alm_sync::ProductTerms {
            id,
            new: true,
            item: item.into(),
            brand: String::new(),
            buy: Money::from_minor_units(4_800),
            sell: Money::from_minor_units(5_000),
            reorder: Some(5),
            reviewed: None,
            pack: NonZeroU32::new(24),
            label: None,
            tax: None,
            costs: None,
        };
        send(&mut authority, Intent::SaveProduct(terms));
    }
    let count = |product, from, to| Intent::CountStock {
        product,
        counted: 0,
        fridge: None,
        date: day(),
        reason: Some("count".into()),
        note: None,
        on_hand: 0,
        loose: Some(to),
        on_hand_pieces: Some(from),
        pack: Some(24),
    };
    send(&mut authority, count(91, 0, 5));
    send(&mut authority, count(92, 0, 7));
    let first = authority.pull(Role::Owner, None).unwrap();
    let held = device_rows(None, &first).unwrap().unwrap();
    let since = alm_sync::PullSince::new(first.checkpoint, first.as_of_ms);
    send(&mut authority, count(91, 5, 9));
    let changes = authority.pull(Role::Owner, Some(since)).unwrap();
    let held = device_rows(Some(&held), &changes).expect("the changes fit");
    let fresh = authority.pull(Role::Owner, None).unwrap();
    assert_eq!(held, device_rows(None, &fresh).unwrap());
}
