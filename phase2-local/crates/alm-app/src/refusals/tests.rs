use std::num::NonZeroU32;

use alm_core::confirmation::ConfirmationError;
use alm_core::confirmation::owner_billing::{NewBillPricingError, OwnerBillingError};
use alm_core::provisional_preview::ProvisionalPreviewError;
use alm_core::{DraftId, ProductId, ProvisionalDraft};
use alm_sync::AuthorityError;

use super::{NO_ITEM, pricing, user_message};
use crate::Trial;
use crate::bill_entry::{Header, HeaderIntent, Line};
use crate::billing_tests::day;
use crate::screen_tests::Root;

/// Every variant name of the core, sync and store errors that can reach a screen.
const VARIANTS: &[&str] = &[
    "AccessDenied",
    "InvalidAmount",
    "InvalidDraft",
    "UnsupportedSalesRecord",
    "DraftNotFound",
    "MissingBillableItems",
    "MissingCustomerName",
    "MissingBillDate",
    "StaleReview",
    "RequestConflict",
    "DraftAlreadyPosted",
    "Overflow",
    "UnknownProduct",
    "UnsupportedCrateRow",
    "SplitsPiece",
    "PartPiece",
    "UnsupportedRounding",
    "Confirmation",
    "NoSavedDraft",
    "NoReview",
    "ReviewLimit",
    "LoadingCharge",
    "NotJson",
    "NoProducts",
    "PickCustomer",
    "NotQuarantined",
    "AlreadyResolved",
    "NoReason",
    "AlreadyImported",
    "Unresolved",
    "DigestMismatch",
    "ActiveDraftMismatch",
    "DurableStoreRequired",
    "InvalidSnapshot",
    "InvalidMetadata",
    "ItemNameRequired",
    "InvalidCases",
    "MissingItems",
    "MissingCustomer",
    "MissingDate",
    "InvalidGstin",
    "InvalidEway",
    "RowNotFound",
    "InvalidLineDisplay",
    "DateOutOfRange",
    "UnsupportedRecord",
    "InvalidPrice",
    "PieceRateRequired",
    "InvalidMrp",
    "OrderNotFound",
    "OrderNotPending",
    "StaleOrderNote",
    "NoUsableRows",
    "MissingSupplier",
    "InvalidReceipt",
    "ReceiptOverflow",
    "UnknownFrozenCost",
    "ProductNotFound",
    "ProductIdInUse",
    "ProductInUse",
    "DuplicateName",
    "MissingSaleDate",
    "InvalidCount",
    "InvalidFridgeCount",
    "MissingLoosePieces",
    "InvalidLoosePieces",
    "InvalidPacketQuantity",
    "PackChangeWithStock",
    "EmptyCart",
    "QuantityOutOfRange",
    "AmountOverflow",
    "SupplierNotFound",
    "SaleNotFound",
    "MissingTax",
    "InvalidArchive",
    "VersionOverflow",
    "AlreadyPosted",
    "Rejected",
    "Denied",
    "Unavailable",
    "SignedOut",
    "Refused",
    "InvalidPath",
    "InvalidAccountScope",
    "AccountStoreMismatch",
    "TooManyLines",
    "InvalidOutput",
    "ProductEntry",
    "Calculation",
    "Corrupt",
    "Storage",
    "Sqlite",
];

/// No type name, no debug braces or paths, not empty.
fn assert_clean(message: &str, from: &str) {
    assert!(!message.trim().is_empty(), "{from}: empty");
    assert!(
        !message.contains(['{', '}']) && !message.contains("::"),
        "{from}: debug output in {message:?}"
    );
    for word in message.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
        assert!(
            !VARIANTS.contains(&word),
            "{from}: type name {word} in {message:?}"
        );
        let camel = word
            .as_bytes()
            .windows(2)
            .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase());
        assert!(!camel, "{from}: type-like word {word} in {message:?}");
    }
}

#[test]
fn physical_count_refusals_use_the_same_words_for_core_and_authority_errors() {
    use alm_core::confirmation::PhysicalCountError;

    for (error, expected) in [
        (
            PhysicalCountError::MissingLoosePieces,
            "Enter loose pieces (0 if none).",
        ),
        (
            PhysicalCountError::InvalidLoosePieces,
            "Loose pieces must be a whole number.",
        ),
    ] {
        assert_eq!(user_message(&format!("{error:?}")), expected);
    }
    for (reason, expected) in [
        (
            "invalid_terms: Enter loose pieces (0 if none).",
            "Enter loose pieces (0 if none).",
        ),
        (
            "invalid_terms: Loose pieces must be a whole number.",
            "Loose pieces must be a whole number.",
        ),
    ] {
        let rejected = AuthorityError::Rejected(reason.into());
        assert_eq!(crate::device::refused(&rejected), expected);
    }
}

#[test]
fn pcs_per_packet_refusals_read_the_same_from_the_core_the_simulation_and_sql() {
    use alm_core::confirmation::{
        PACKET_QUANTITY_INVALID, PACKET_QUANTITY_WITH_STOCK, ProductEntryError,
    };

    for (error, expected) in [
        (
            ProductEntryError::InvalidPacketQuantity,
            PACKET_QUANTITY_INVALID,
        ),
        (
            ProductEntryError::PackChangeWithStock,
            PACKET_QUANTITY_WITH_STOCK,
        ),
    ] {
        assert_eq!(user_message(&format!("{error:?}")), expected);
        let simulation = AuthorityError::Rejected(expected.into());
        let sql = AuthorityError::Rejected(format!("ALM05 invalid_terms: {expected}"));
        for refusal in [simulation, sql] {
            assert_eq!(crate::device::refused(&refusal), expected, "{refusal:?}");
        }
        assert_clean(expected, "Pcs/Packet");
    }
}

#[test]
fn piece_rate_and_mrp_refusals_read_the_same_from_the_core_the_simulation_and_sql() {
    use alm_core::confirmation::{MRP_INVALID, PIECE_RATE_REQUIRED, ProductEntryError};

    for (debug, expected) in [
        (format!("{:?}", ProductEntryError::InvalidMrp), MRP_INVALID),
        (
            format!(
                "{:?}",
                OwnerBillingError::Confirmation(ConfirmationError::PieceRateRequired)
            ),
            PIECE_RATE_REQUIRED,
        ),
        (
            format!(
                "{:?}",
                NewBillPricingError::PieceRateRequired(ProductId::new(2))
            ),
            PIECE_RATE_REQUIRED,
        ),
    ] {
        assert_eq!(user_message(&debug), expected, "{debug}");
        let simulation = AuthorityError::Rejected(expected.into());
        let sql = AuthorityError::Rejected(format!("ALM05 invalid_terms: {expected}"));
        for refusal in [simulation, sql] {
            assert_eq!(crate::device::refused(&refusal), expected, "{refusal:?}");
        }
        assert_clean(expected, "DEC-039");
        // DEC-034: neither names a cost.
        for word in ["cost", "buy", "margin", "profit"] {
            assert!(!expected.to_lowercase().contains(word), "{expected}");
        }
    }
}

#[test]
fn purchase_order_refusals_read_the_same_from_the_simulation_and_sql() {
    use alm_core::confirmation::PurchaseError;
    for error in [
        PurchaseError::Untraceable,
        PurchaseError::MissingSupplier,
        PurchaseError::MissingItems,
        PurchaseError::MissingDate,
    ] {
        let words = error.to_string();
        let simulation = AuthorityError::Rejected(words.clone());
        let sql = AuthorityError::Rejected(format!("ALM05 invalid_terms: {words}"));
        for refusal in [simulation, sql] {
            assert_eq!(crate::device::refused(&refusal), words, "{refusal:?}");
        }
    }
}

#[test]
fn every_refusal_reads_as_words_not_debug_output() {
    let mut samples: Vec<String> = VARIANTS
        .iter()
        .flat_map(|v| {
            [
                (*v).to_owned(),
                format!("Confirmation({v})"),
                format!("Rejected(\"{v}\")"),
                format!("{v} {{ existing: \"Lime\" }}"),
            ]
        })
        .collect();
    samples.extend([
        format!(
            "{:?}",
            OwnerBillingError::Confirmation(ConfirmationError::StaleReview)
        ),
        format!(
            "{:?}",
            NewBillPricingError::Items(ProvisionalPreviewError::UnknownProduct(ProductId::new(9)))
        ),
        format!(
            "{:?}",
            AuthorityError::Rejected("invalid_terms: whole packs".into())
        ),
        format!(
            "{:?}",
            AuthorityError::Rejected("weird \"quoted\" {thing}".into())
        ),
        format!("{:?}", AuthorityError::Unavailable),
        "Io(Os { code: 2, kind: NotFound, message: \"No such file or directory\" })".into(),
        "SomethingNew(Inner { x: 1 })".into(),
    ]);
    for sample in &samples {
        assert_clean(&user_message(sample), sample);
    }
    for reason in [
        "InvalidDraft",
        "invalid_terms: whole packs",
        "Unexpected reason {x}",
    ] {
        let error = AuthorityError::Rejected(reason.into());
        assert_clean(&crate::device::refused(&error), reason);
    }
    assert_eq!(user_message("MissingBillableItems"), NO_ITEM);
    let shop = alm_core::confirmation::demo_fixture::fixture().unwrap();
    assert_eq!(
        pricing(
            &shop,
            &NewBillPricingError::Crates(ConfirmationError::InvalidAmount)
        ),
        "The crate's pieces don't make whole packets."
    );
    let split = ConfirmationError::SplitsPiece {
        product: ProductId::new(1),
        pack: NonZeroU32::new(5).unwrap(),
    };
    assert_eq!(
        pricing(&shop, &NewBillPricingError::Crates(split)),
        "Synthetic Lime has 5 pieces in a packet: this quantity would split a piece. Enter one that comes to whole pieces."
    );
}

#[test]
fn add_item_on_an_empty_row_says_what_the_html_says() {
    for payload in [
        r#"{"product":"","quantity":"1"}"#,
        r#"{"product":" ","quantity":""}"#,
        r#"{"quantity":"1"}"#,
        r#"{"product":"abc","quantity":"1"}"#,
    ] {
        let line = tauri::ipc::InvokeResponseBody::Json(payload.into())
            .deserialize::<Line>()
            .expect("the form always decodes");
        assert_eq!(line.picked().unwrap_err(), NO_ITEM, "{payload}");
    }
    let line = tauri::ipc::InvokeResponseBody::Json(r#"{"product":"1","quantity":"2"}"#.into())
        .deserialize::<Line>()
        .unwrap();
    assert_eq!(line.picked().unwrap(), (ProductId::new(1), 2.into()));
}

const TABS: &[&str] = &[
    "bill",
    "review",
    "sales",
    "customers",
    "expenses",
    "dashboard",
    "reorder",
    "stock",
    "godown",
    "gstsales",
    "products",
    "suppliers",
    "order",
    "purchases",
    "crates",
    "ratelist",
    "reports",
    "settings",
    "counter",
    "rateprint",
    "gst",
    "estimate",
    "poprint",
];

/// Refused commands and every screen, as the Owner and as the Manager, show words only.
#[test]
fn refused_commands_and_rendered_screens_show_no_type_names() {
    let root = Root::new("refusal-words");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let mut errors = Vec::new();
    for owner in [true, false] {
        trial.set_owner(owner).unwrap();
        trial.current = None;
        trial.render("bill").unwrap();
        errors.push(
            trial
                .bill_add(ProductId::new(999), NonZeroU32::MIN)
                .unwrap_err(),
        );
        errors.push(
            trial
                .bill_header(Header::new(
                    "batch1-customer",
                    "2025-04-30",
                    None,
                    HeaderIntent::Save,
                ))
                .unwrap_err(),
        );
        errors.push(
            trial
                .bill_header(Header::new(
                    "nobody",
                    "2025-04-30",
                    None,
                    HeaderIntent::Select,
                ))
                .unwrap_err(),
        );
        errors.push(
            trial
                .bill_header(Header::new(
                    "batch1-customer",
                    "x",
                    None,
                    HeaderIntent::Select,
                ))
                .unwrap_err(),
        );
        errors.push(trial.bill_crate_post("0").unwrap_err());
        errors.push(trial.bill_crate_add(999, NonZeroU32::MIN).unwrap_err());
        errors.push(
            trial
                .sale_prepare(&crate::billing::Terms {
                    date: "2025-04-30".into(),
                    paid: "abc".into(),
                    mode: String::new(),
                })
                .unwrap_err(),
        );
        errors.push(trial.sale_confirm(42).unwrap_err());
        errors.push(trial.estimate_html(DraftId::new(999)).unwrap_err());
        errors.push(trial.bill_image(DraftId::new(999)).map(|_| ()).unwrap_err());
        trial
            .edit_bill(|draft| {
                *draft = ProvisionalDraft::new(
                    draft.id(),
                    vec![alm_core::DraftLine::new(
                        ProductId::new(999),
                        NonZeroU32::MIN,
                    )],
                );
                Ok(true)
            })
            .unwrap();
        for tab in TABS {
            let html = trial.render(tab).unwrap_or_else(|error| error);
            for word in VARIANTS {
                let hit = html.match_indices(word).any(|(at, _)| {
                    let before = html[..at].chars().next_back().unwrap_or(' ');
                    let after = html[at + word.len()..].chars().next().unwrap_or(' ');
                    !before.is_ascii_alphanumeric() && !after.is_ascii_alphanumeric()
                });
                assert!(!hit, "{tab} (owner {owner}) shows {word}");
            }
        }
        errors.push(trial.message.clone());
    }
    for error in errors.iter().filter(|e| !e.is_empty()) {
        assert_clean(error, error);
    }
}

/// K: the authority's "Pick the order date" is not "Pick the bill date", and a bare code such
/// as "ALM05 invalid_terms" is never shown as if it were words.
#[test]
fn an_order_date_and_a_bare_authority_code_read_right() {
    assert_eq!(
        user_message(r#"Rejected("invalid_terms: Pick the order date")"#),
        "Pick the order date"
    );
    for code in ["ALM05 invalid_terms", "ALM08 invalid_state"] {
        assert_eq!(
            user_message(&format!(r#"Rejected("{code}")"#)),
            super::FALLBACK,
            "{code}"
        );
    }
}

/// K: the authority's sentences for a person reach the screen as written, not the fallback.
#[test]
fn the_authoritys_sentences_reach_the_screen() {
    for sentence in [
        "Enter supplier",
        "Type an item name",
        "Enter at least one quantity to receive",
    ] {
        assert_eq!(
            user_message(&format!(r#"Rejected("ALM05 invalid_terms: {sentence}")"#)),
            sentence
        );
    }
    assert_eq!(
        user_message(r#"Rejected("ALM05 invalid_terms: line")"#),
        super::FALLBACK
    );
    // The SQL's "Invalid receipt" is the core's InvalidReceipt, in the app's words.
    for refusal in [
        r#"Rejected("ALM05 invalid_terms: Invalid receipt")"#,
        "InvalidReceipt",
    ] {
        assert_eq!(user_message(refusal), super::RECEIVE, "{refusal}");
    }
}

/// A refused split names its item, whatever words or quotes the name holds (DEC-044).
#[test]
fn a_split_quantity_reads_as_written_whatever_the_items_name() {
    use alm_core::confirmation::{part_piece, splits_piece};
    let pack = NonZeroU32::new(5).unwrap();
    for item in ["Synthetic Lime", "customer date Cola", "1\" stale line"] {
        for sentence in [splits_piece(item, pack), part_piece(item)] {
            let sql = AuthorityError::Rejected(format!("ALM05 invalid_terms: {sentence}"));
            for refusal in [AuthorityError::Rejected(sentence.clone()), sql] {
                assert_eq!(crate::device::refused(&refusal), sentence, "{refusal:?}");
            }
        }
    }
    for error in [
        ConfirmationError::SplitsPiece {
            product: ProductId::new(1),
            pack,
        },
        ConfirmationError::PartPiece(ProductId::new(1)),
    ] {
        assert_clean(&user_message(&format!("{error:?}")), "DEC-044");
    }
}

/// What a server says of a backup names bills, items and customers, whose names can hold the words
/// of other refusals.
#[test]
fn a_backup_that_was_not_taken_is_said_as_written() {
    use alm_core::confirmation::filled::FillError;
    for error in [
        FillError::Holds("customers"),
        FillError::Stock("Denied {5 mm}: stale_review".into()),
        FillError::Differs("owner › book › sales › row 3 › date".into()),
    ] {
        let sentence = error.words();
        for debug in [
            format!(r#"Rejected("ALM05 invalid_terms: {sentence}")"#),
            format!("{:?}", AuthorityError::Rejected(sentence.clone())),
        ] {
            assert_eq!(user_message(&debug), sentence, "{debug}");
        }
    }
}

/// Review 3: Delete's and a second customer's sentences read as written from the authority and
/// from the simulation, whatever the customer's name begins with.
#[test]
fn a_customers_sentences_read_as_written_whatever_the_name() {
    for sentence in [
        "ravi still owes ₹13 — settle it first (Receive Payment or a bill), then delete",
        "राम has an advance of ₹5 — settle it first (Receive Payment or a bill), then delete",
        "Synthetic Customer still owes ₹1 — settle it first (Receive Payment or a bill), then delete",
        "A customer called “ravi” already exists — add a surname or area to tell them apart",
    ] {
        for debug in [
            format!(r#"Rejected("ALM05 invalid_terms: {sentence}")"#),
            format!("{:?}", alm_sync::AuthorityError::Rejected(sentence.into())),
        ] {
            assert_eq!(user_message(&debug), sentence, "{debug}");
        }
    }
}
