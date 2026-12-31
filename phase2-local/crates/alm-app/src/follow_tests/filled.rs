//! A server that lost its data, filled again from the Owner's backup: what the Owner sees and
//! confirms, what the devices show after it, and what becomes of requests that waited meanwhile.
use alm_core::confirmation::filled::difference;
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::confirmation::{ConfirmationFixture, GstBillId, GstBillNumber};
use alm_core::permissions::OWNER_ONLY;
use alm_core::projection::rows::decode_rows;
use alm_store::OutboxStatus;
use alm_sync::LocalAuthority;

use super::archive::one_of_each;
use super::*;

const EMPTY: &str = "🛟 The server holds no shop data";
const EQUAL: &str = "Every row of the server is the file's ✓";

fn empty_server() -> LocalAuthority {
    let shop = ConfirmationFixture::new(ProductId::new(0), 0, rs(0)).unwrap();
    LocalAuthority::new(shop, BillingDirectory::default())
}

/// The server starts anew without its data, and the device follows it.
pub(crate) fn lose_the_data(trial: &mut Trial) {
    trial.authority = empty_server();
    trial.refresh().unwrap();
}

/// A shop with one of each record, saved to a file, whose server lost it.
fn lost(label: &str) -> (Root, Trial, String, Value) {
    let root = Root::new(label);
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    one_of_each(&mut trial);
    trial.refresh().unwrap();
    let name = trial.backup_create().unwrap();
    let rows = full_rows(&mut trial, LIST_EDITS).rows().unwrap();
    lose_the_data(&mut trial);
    (root, trial, name, rows)
}

fn settings(trial: &mut Trial) -> String {
    trial.draw("settings").unwrap()
}

fn fill(trial: &mut Trial, name: &str) {
    trial.fill_open(name).unwrap();
    trial.fill_confirm("fill").unwrap();
}

/// The row of the card's table that starts with `label`.
fn row<'a>(page: &'a str, label: &str) -> &'a str {
    let start = page.find(&format!("<tr><td>{label}</td>")).unwrap();
    &page[start..start + page[start..].find("</tr>").unwrap()]
}

#[test]
fn the_owner_fills_the_empty_server_from_a_backup_and_sees_both_beside_each_other() {
    let (_root, mut trial, name, rows) = lost("fill-owner");
    let page = settings(&mut trial);
    let button = format!(r#"data-action="backup_fill_open" data-q="{name}""#);
    assert!(page.contains(EMPTY) && page.contains(&button), "{page}");
    assert!(page.contains("the shop settings only"));

    trial.fill_open(&name).unwrap();
    let page = settings(&mut trial);
    assert!(page.contains(&format!("Fill the empty server from {name}")));
    assert!(page.contains("The shop as it was on <b>"));
    assert!(page.contains(r#"<form data-action="backup_fill" data-payload="terms""#));
    let bills = rows["owner"]["book"]["sales"].as_array().unwrap().len();
    assert_eq!(
        row(&page, "Bills"),
        format!(r#"<tr><td>Bills</td><td class="num">{bills}</td>"#)
    );
    assert!(row(&page, "Sales").contains(r#"<span class="priv">₹"#));

    let before = owner_rows(&trial);
    for word in ["", "yes", "fil"] {
        let refused = trial.fill_confirm(word).unwrap_err();
        assert!(refused.starts_with("FIELD\tfill-word\t"), "{refused}");
    }
    assert_eq!(owner_rows(&trial), before, "nothing was sent");
    assert!(trial.outbox.unresolved().unwrap().is_empty());

    trial.fill_confirm(" Fill ").unwrap();
    let page = settings(&mut trial);
    assert!(
        page.contains(EQUAL) && page.contains("The server took the backup ✓"),
        "{page}"
    );
    for label in ["Bills", "Sales", "Receivables", "Pieces in stock"] {
        let row = row(&page, label);
        let figures: Vec<_> = row.split(r#"<td class="num">"#).skip(1).collect();
        assert_eq!(figures[0], figures[1], "{label}");
    }
    assert!(!page.contains(EMPTY) && !page.contains("backup_fill_open"));
    let held = full_rows(&mut trial, LIST_EDITS);
    assert_eq!(difference(&rows, &held.rows().unwrap()), None);
    assert_holds_all_rows(&mut trial, LIST_EDITS, "after the fill");
    let entries = trial.outbox.entries().unwrap();
    let kept = entries.last().unwrap();
    assert_eq!(
        (kept.status, kept.intent.as_str()),
        (OutboxStatus::Confirmed, "-"),
        "the shop is not kept a second time"
    );

    trial.fill = None;
    assert!(!settings(&mut trial).contains(EQUAL));
    let refused = trial.fill_open(&name).unwrap_err();
    assert!(refused.starts_with("The server holds shop data"));
}

#[test]
fn only_the_owner_of_an_empty_server_is_offered_it() {
    let root = Root::new("fill-offer");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    submit(&mut trial, "offer-1", &Intent::RecordRestore).unwrap();
    trial.refresh().unwrap();
    let name = trial.backup_create().unwrap();
    let page = settings(&mut trial);
    assert!(!page.contains(EMPTY) && !page.contains("backup_fill"));
    assert!(page.contains("Only an empty server can be filled from a full backup"));
    assert!(trial.fill_open(&name).is_err());

    lose_the_data(&mut trial);
    assert!(settings(&mut trial).contains(EMPTY));
    // Offline nobody knows what the server holds.
    trial.mark_offline();
    let refused = trial.fill_open(&name).unwrap_err();
    assert!(
        refused.contains("not up to date with the server"),
        "{refused}"
    );
    trial.refresh().unwrap();

    trial.set_owner(false).unwrap();
    assert_eq!(trial.fill_open(&name), Err(OWNER_ONLY.into()));
    assert_eq!(trial.fill_confirm("FILL"), Err(OWNER_ONLY.into()));
    assert!(!settings(&mut trial).contains(EMPTY));
}

#[test]
fn a_file_that_cannot_fill_a_server_says_why() {
    let (_root, mut trial, name, _) = lost("fill-files");
    let dir = trial.backup_dir();
    let file = std::fs::read(dir.join(&name)).unwrap();
    let file: Value = serde_json::from_slice(&file).unwrap();
    let changed = |name: &str, change: &dyn Fn(&mut Value)| {
        let mut file = file.clone();
        change(&mut file);
        std::fs::write(dir.join(name), file.to_string()).unwrap();
    };
    changed("old.json", &|file| {
        file.as_object_mut().unwrap().remove("held");
        file["version"] = json!(1);
    });
    changed("broken.json", &|file| file["held"] = json!("lost"));
    changed("stock.json", &|file| {
        let pieces = &mut file["held"]["rows"]["owner"]["book"]["products"][0]["piece_qty"];
        *pieces = json!(pieces.as_i64().unwrap() + 1);
    });
    for (name, words) in [
        ("old.json", "from before backups kept the whole shop"),
        ("broken.json", "Not a valid ALM backup"),
        ("stock.json", "Nothing was changed."),
        ("none.json", "Unknown backup."),
        ("folder", "There is no full backup in the backup folder."),
    ] {
        let refused = trial.fill_open(name).unwrap_err();
        assert!(refused.contains(words), "{name}: {refused}");
        assert!(trial.fill.is_none());
    }
    let empty = trial.backup_create().unwrap();
    let refused = trial.fill_open(&empty).unwrap_err();
    assert!(refused.contains("holds no shop data either"), "{refused}");
    fill(&mut trial, &name);
    assert!(settings(&mut trial).contains(EQUAL));
}

/// The server takes the shop and its answer is lost: pressing again, or sending the waiting
/// request again after the app was opened anew, ends in the same shop, compared with the file.
#[test]
fn a_fill_whose_answer_was_lost_is_finished_once() {
    for again in ["the button", "the card", "a check"] {
        let (_root, mut trial, name, rows) = lost("fill-answer");
        trial.fill_open(&name).unwrap();
        trial.authority.lose_next_response();
        let error = trial.fill_confirm("FILL").unwrap_err();
        assert!(error.contains("may or may not have been saved"), "{error}");
        let waiting = trial.outbox.unresolved().unwrap();
        assert_eq!(waiting.len(), 1);
        let page = trial.draw("sales").unwrap();
        assert!(page.contains("the filling of the server from the backup may or may not be saved"));
        match again {
            "the button" => trial.fill_confirm("FILL").unwrap(),
            "the card" => {
                trial.fill = None;
                trial.retry(&waiting[0].request_id).unwrap();
            }
            _ => {
                trial.fill = None;
                trial.check_outbox_status().unwrap();
            }
        }
        let page = settings(&mut trial);
        assert!(page.contains(EQUAL), "{again}: {page}");
        assert!(trial.outbox.unresolved().unwrap().is_empty(), "{again}");
        let held = full_rows(&mut trial, LIST_EDITS).rows().unwrap();
        assert_eq!(difference(&rows, &held), None, "{again}");
    }
}

/// Another device filled the server while this one had the file open.
#[test]
fn a_server_that_was_filled_meanwhile_is_not_filled_again() {
    let (_root, mut trial, name, _) = lost("fill-meanwhile");
    trial.fill_open(&name).unwrap();
    let customer = Intent::SaveCustomer(CustomerContact {
        name: "First again".into(),
        ..CustomerContact::default()
    });
    submit(&mut trial, "meanwhile-1", &customer).unwrap();
    let refused = trial.fill_confirm("FILL").unwrap_err();
    assert_eq!(
        refused,
        "This server already holds customers: only an empty server can be filled from a backup. Nothing was changed."
    );
    let entries = trial.outbox.entries().unwrap();
    assert_eq!(entries.last().unwrap().intent, "-");
    assert_eq!(owner_rows(&trial).customers.len(), 1);
}

/// The server took the shop, but the device could not load it: it compares once it can, and says
/// where the rows are not the file's when something was saved in between.
#[test]
fn a_shop_that_could_not_be_loaded_yet_is_compared_later() {
    let (_root, mut trial, name, _) = lost("fill-later");
    trial.fill_open(&name).unwrap();
    trial.authority.fail_next_pulls(1_000);
    trial.fill_confirm("FILL").unwrap();
    assert!(trial.message.contains("could not load it yet") && trial.warns);
    let page = settings(&mut trial);
    assert!(page.contains("once it has loaded the shop") && !page.contains(EQUAL));
    assert!(!page.contains(r#"<th class="num">Server</th>"#));

    trial.authority.fail_next_pulls(0);
    let another = Intent::RecordRestore;
    submit(&mut trial, "between-1", &another).unwrap();
    trial.refresh().unwrap();
    let page = settings(&mut trial);
    assert!(page.contains(r#"<th class="num">Server</th>"#));
    assert!(
        page.contains("not the file's at owner › book › activity › row"),
        "{page}"
    );
}

/// A file's name and the names in its rows are a person's.
#[test]
fn the_card_escapes_what_came_from_the_file() {
    use crate::views::{FillReview, FillStage, FillView, fill_card};
    let root = Root::new("fill-escaped");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.refresh().unwrap();
    let rows = decode_rows(&rows_now(&mut trial), Role::Owner).unwrap();
    let totals = alm_core::confirmation::filled::ShopTotals::of(&rows).unwrap();
    let html = "<img src=x>\"";
    let offer = FillView::Offer(vec![(html.into(), html.into())]);
    let review = FillView::Review(FillReview {
        name: html,
        made: Some(html),
        other_server: true,
        file: &totals,
        stage: FillStage::Compared(&totals, Some(html)),
    });
    for view in [offer, review] {
        let card = fill_card(&view);
        assert!(card.contains("&lt;img src=x&gt;&quot;") && !card.contains("<img"));
    }
}

/// Puts the device on a server that was filled with `rows`.
fn serve(trial: &mut Trial, rows: &Value) {
    let checkpoint = trial.projection.checkpoint().unwrap().unwrap().0;
    trial.authority = empty_server().with_clock(|| 1_746_007_200_000);
    let rows = rows.to_string();
    let filled = Intent::FillFromBackup(Box::new(alm_sync::ShopFill { checkpoint, rows }));
    submit(trial, "serve-1", &filled).unwrap();
    trial.refresh().unwrap();
}

fn rows_now(trial: &mut Trial) -> Value {
    full_rows(trial, LIST_EDITS).rows().unwrap()
}

/// The shop without the log, which names the device a request came from, and without how often,
/// and in which place of the order, a bill and the shop's details were saved.
fn shop_of(trial: &mut Trial) -> Value {
    let mut rows = rows_now(trial);
    rows["shop"]["version"] = json!(0);
    let book = &mut rows["owner"]["book"];
    book["activity"] = json!([]);
    book["settings"]["movement"] = json!(0);
    for bill in book["sales"].as_array_mut().unwrap() {
        bill["edits"] = json!(0);
        bill["epoch"] = json!(0);
    }
    rows
}

/// What a filled server makes of a request the file holds already, sent again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fate {
    /// Nothing says that it is the same one, so the person is asked.
    Asked,
    /// The server's own rules do not take it a second time.
    Refused,
    /// It sets what is there already.
    Same,
}

/// Sends requests of `kinds` that waited while the server was lost and filled: one the file holds
/// already, and one that never came. The shop must end with each once.
fn waited(kinds: &[&'static str]) -> Vec<(&'static str, Fate)> {
    let (_root, mut trial, _, base) = lost("fill-waiting");
    let mut shop = Shop {
        dice: 0x5EED_0007,
        made: 900,
    };
    serve(&mut trial, &base);
    // What a request can be about: also a customer who owes nothing and an order just made.
    for (n, kind) in ["new customer", "order", "cancel"].into_iter().enumerate() {
        accepted(&mut trial, &mut shop, kind, &format!("base-{n}"));
    }
    let base = rows_now(&mut trial);
    let mut fates = Vec::new();
    for (n, kind) in kinds.iter().copied().enumerate() {
        serve(&mut trial, &base);
        let intent = accepted(&mut trial, &mut shop, kind, &format!("first-{n}"));
        fates.push((kind, sent_again(&mut trial, &base, &intent, n)));
    }
    fates
}

/// `intent` waits while the server is lost and filled: once from a file of the shop the device
/// is on, which holds it, and once from `base`, which does not.
fn sent_again(trial: &mut Trial, base: &Value, intent: &Intent, n: usize) -> Fate {
    let what = intent.canonical();
    let what = what.split(' ').next().unwrap();
    let (with_it, held) = (rows_now(trial), shop_of(trial));
    let wait = |trial: &mut Trial, id: &str| {
        trial.outbox.record(id, &intent.canonical()).unwrap();
        trial.check_outbox_status().unwrap();
        let page = trial.draw("sales").unwrap();
        assert!(page.contains("Sent before the server was filled from a backup"));
        page
    };

    serve(trial, &with_it);
    let id = format!("saved-{n}");
    let page = wait(trial, &id);
    let alone = difference(&held, &shop_of(trial));
    assert_eq!(alone, None, "{what}: nothing goes by itself");
    let fate = match trial.retry(&id) {
        Ok(_) => Fate::Same,
        Err(words) if words.starts_with("Nothing was sent.") => {
            assert!(page.contains(&format!(r#"data-action="outbox_another" data-q="{id}""#)));
            trial.outbox_remove(&id).unwrap();
            Fate::Asked
        }
        Err(_) => Fate::Refused,
    };
    let twice = difference(&held, &shop_of(trial));
    assert_eq!(twice, None, "{what}: twice");
    assert!(trial.outbox.unresolved().unwrap().is_empty(), "{what}");

    serve(trial, base);
    let id = format!("absent-{n}");
    let page = wait(trial, &id);
    if page.contains("outbox_another") {
        // The shop holds one that only looks like it.
        assert_eq!(fate, Fate::Asked, "{what}");
        trial.outbox_another(&id).unwrap();
    } else {
        trial.retry(&id).unwrap();
    }
    let lost = difference(&held, &shop_of(trial));
    assert_eq!(lost, None, "{what}: lost");
    fate
}

/// A command of `kind` that the server took.
fn accepted(trial: &mut Trial, shop: &mut Shop, kind: &str, request: &str) -> Intent {
    (0..40)
        .find_map(|n| {
            let intent = shop.intent(kind, &owner_rows(trial))?;
            submit(trial, &format!("{request}-{n}"), &intent).ok()?;
            Some(intent)
        })
        .unwrap_or_else(|| panic!("{kind}: never accepted"))
}

#[test]
fn a_request_that_waited_over_the_fill_is_neither_lost_nor_saved_twice() {
    let fates: Vec<_> = std::thread::scope(|scope| {
        let parts: Vec<_> = (KINDS.chunks(KINDS.len().div_ceil(4)))
            .map(|kinds| scope.spawn(|| waited(kinds)))
            .collect();
        (parts.into_iter())
            .flat_map(|part| part.join().unwrap())
            .collect()
    });
    let of = |wanted: Fate| -> Vec<_> {
        (fates.iter())
            .filter_map(|(kind, fate)| (*fate == wanted).then_some(*kind))
            .collect()
    };
    assert_eq!(
        of(Fate::Asked),
        ["payment", "order", "new crate", "cash day"]
    );
    // A bill by its draft, a name or number that is taken, or what each was made from.
    assert_eq!(
        of(Fate::Refused),
        [
            "bill",
            "mixed bill",
            "edit bill",
            "new customer",
            "delete customer",
            "new product",
            "edit product",
            "delete product",
            "add supplier",
            "delete supplier",
            "edit order",
            "receive order",
            "close order",
            "delete order",
            "delete crate",
            "delete cash day",
            "shop details",
            "stock count",
        ]
    );
    assert_eq!(
        of(Fate::Same),
        [
            "cancel",
            "restore",
            "edit lines",
            "opening",
            "edit customer",
            "edit supplier",
            "supplier prices",
            "edit crate",
            "godown",
            "edit cash day",
            "reorder level",
            "loading",
            "backup restored",
            "import",
        ]
    );
}

/// The kinds the generator does not make: a crate sold alone, and GST invoices, whose number
/// the lost server gave.
#[test]
fn a_waiting_crate_sale_or_gst_invoice_is_neither_lost_nor_saved_twice() {
    let (_root, mut trial, _, base) = lost("fill-waiting-more");
    serve(&mut trial, &base);
    let now = owner_rows(&trial);
    let book = &now.owner.as_ref().unwrap().book;
    let (customer, template) = (&now.customers[0], &book.crates.templates[0]);
    let sold = Intent::SellCrate(alm_sync::CrateSale {
        draft: DraftId::new(9_001),
        template: template.id,
        quantity: 1.into(),
        customer: (customer.id.clone(), customer.name.clone()),
        date: day(),
        paid: rs(0),
        rate: template.price,
        components: template.components.clone(),
        mode: PaymentMode::Credit,
        note: String::new(),
    });
    submit(&mut trial, "more-1", &sold).unwrap();
    assert_eq!(sent_again(&mut trial, &base, &sold, 1), Fate::Refused);

    serve(&mut trial, &base);
    let mut bill = book.gst_bills[0].clone();
    bill.id = GstBillId(9_002);
    let number = (trial.authority)
        .allocate_gst_number(Role::Owner, &alm_sync::gst_bill_key(9_002))
        .unwrap();
    bill.number = GstBillNumber(number);
    let bill = bill.to_record_text().unwrap();
    let saved = Intent::SaveReviewedGstBill {
        bill,
        previous: None,
    };
    submit(&mut trial, "more-2", &saved).unwrap();
    assert_eq!(sent_again(&mut trial, &base, &saved, 2), Fate::Refused);
    for (n, intent, fate) in [
        (3, Intent::CancelGstBill { id: 9_002 }, Fate::Same),
        // It is not there any more.
        (4, Intent::DeleteGstBill { id: 9_002 }, Fate::Refused),
    ] {
        let base = rows_now(&mut trial);
        submit(&mut trial, &format!("more-{n}"), &intent).unwrap();
        assert_eq!(sent_again(&mut trial, &base, &intent, n), fate);
    }
}

/// While the first server was lost, another invoice took the number a waiting one was given.
#[test]
fn a_waiting_gst_invoice_takes_the_next_number_when_its_own_is_taken() {
    let (_root, mut trial, _, base) = lost("fill-invoice");
    serve(&mut trial, &base);
    let mut bill = (owner_rows(&trial).owner.as_ref().unwrap().book).gst_bills[0].clone();
    bill.id = GstBillId(9_002);
    let mut invoice = |trial: &mut Trial, id: u64| {
        let number = (trial.authority)
            .allocate_gst_number(Role::Owner, &alm_sync::gst_bill_key(id))
            .unwrap();
        (bill.id, bill.number) = (GstBillId(id), GstBillNumber(number));
        let saved = Intent::SaveReviewedGstBill {
            bill: bill.to_record_text().unwrap(),
            previous: None,
        };
        (number, saved)
    };
    let (number, waiting) = invoice(&mut trial, 9_002);

    serve(&mut trial, &base);
    let (taken, other) = invoice(&mut trial, 9_003);
    assert_eq!(taken, number);
    submit(&mut trial, "other-1", &other).unwrap();
    (trial.outbox.record("wait-1", &waiting.canonical())).unwrap();
    trial.check_outbox_status().unwrap();
    trial.retry("wait-1").unwrap();
    let numbers = |trial: &Trial| -> Vec<_> {
        (owner_rows(trial)
            .owner
            .as_ref()
            .unwrap()
            .book
            .gst_bills
            .iter())
        .filter(|bill| bill.id.0 >= 9_002)
        .map(|bill| (bill.id.0, bill.number.0))
        .collect()
    };
    let mut held = numbers(&trial);
    held.sort_unstable();
    assert_eq!(held, [(9_002, number + 1), (9_003, number)]);
    assert!(trial.outbox.unresolved().unwrap().is_empty());
}

/// The same payment again: the person says whether it is the one the shop holds.
#[test]
fn a_waiting_payment_like_one_in_the_books_is_asked_about() {
    let (_root, mut trial, _, base) = lost("fill-payment");
    serve(&mut trial, &base);
    let payment = Intent::RecordReceipt {
        customer: owner_rows(&trial).customers[0].id.clone(),
        date: day(),
        amount: rs(777),
        online: false,
        note: String::new(),
    };
    submit(&mut trial, "payment-1", &payment).unwrap();
    let with_it = rows_now(&mut trial);
    serve(&mut trial, &with_it);
    let paid = |trial: &Trial| owner_rows(trial).receipts.len();
    let before = paid(&trial);
    (trial.outbox.record("wait-1", &payment.canonical())).unwrap();

    // The form typed again, and the card's button before the server was asked.
    for pressed in [
        trial.send(&payment).map(drop),
        trial.retry("wait-1").map(drop),
    ] {
        assert_eq!(
            pressed.unwrap_err(),
            "Nothing was sent. The server was filled from a backup after this payment was first sent, and it holds one like it. The Sales page asks whether it is the same one."
        );
    }
    assert_eq!(paid(&trial), before);
    let page = trial.draw("sales").unwrap();
    assert!(page.contains("The shop holds a payment like it."), "{page}");
    trial.outbox_another("wait-1").unwrap();
    assert_eq!(paid(&trial), before + 1, "a second one");
    assert!(trial.outbox_remove("wait-1").is_err(), "it was answered");

    // Removed, it is not sent, and the next press is a payment of its own.
    (trial.outbox.record("wait-2", &payment.canonical())).unwrap();
    trial.check_outbox_status().unwrap();
    trial.outbox_remove("wait-2").unwrap();
    assert_eq!(paid(&trial), before + 1);
    trial.send(&payment).unwrap();
    assert_eq!(paid(&trial), before + 2);
}

#[test]
fn both_roles_read_the_number_of_the_data_they_hold() {
    let root = Root::new("fill-number");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    for role in [Role::Owner, Role::Manager] {
        follow(&mut trial, role);
        let number = trial.projection.checkpoint().unwrap().unwrap().0;
        let page = settings(&mut trial);
        assert!(
            page.contains(&format!("has the number <b>{number}</b>")),
            "{role:?}"
        );
    }
}
