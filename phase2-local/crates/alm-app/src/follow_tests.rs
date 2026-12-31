//! A device that follows by changes only holds what a full pull brings: compared after random
//! commands of every kind, for both roles, with its files opened again in between; and changes
//! it cannot prove lead to one full pull.
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::confirmation::owner_billing::CustomerContact;
use alm_core::confirmation::{BillEdit, EditedLine, PaymentMode};
use alm_core::projection::book::{BookCustomerRef, BookOrderLine, BookSale};
use alm_core::projection::stored::{LIST_EDITS, NAMED_LISTS};
use alm_core::projection::{ProjectionSnapshot, PulledRows, StoredRows};
use alm_core::{
    BillDate, CrateComponent, CrateRow, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money,
    ProductId, ProvisionalDraft, Role, SaleUnit,
};
use alm_sync::delta::device_rows;
use alm_sync::{
    AuthorityError, CrateTerms, Intent, Outcome, ProductTerms, PullSince, PurchaseLineTerms,
    PurchaseOrderTerms, RequestId, SaleIntent, SalesAuthority, ShopDetailsTerms,
};
use serde_json::{Value, json};

use crate::Trial;
use crate::billing_tests::day;
use crate::device::{InitialPull, PullDone};
use crate::screen_tests::Root;

mod archive;
pub(crate) mod filled;

/// Every kind of command that changes what a pull brings.
const KINDS: &[&str] = &[
    "bill",
    "mixed bill",
    "cancel",
    "restore",
    "edit lines",
    "edit bill",
    "payment",
    "opening",
    "new customer",
    "edit customer",
    "delete customer",
    "new product",
    "edit product",
    "delete product",
    "add supplier",
    "edit supplier",
    "delete supplier",
    "supplier prices",
    "order",
    "edit order",
    "receive order",
    "close order",
    "delete order",
    "new crate",
    "edit crate",
    "delete crate",
    "godown",
    "cash day",
    "edit cash day",
    "delete cash day",
    "reorder level",
    "loading",
    "shop details",
    "stock count",
    "backup restored",
    "import",
];

fn rs(paise: i64) -> Money {
    Money::from_minor_units(paise)
}

fn some(n: usize) -> NonZeroU32 {
    NonZeroU32::new(u32::try_from(n).unwrap() + 1).unwrap()
}

/// Makes commands from what the shop holds, seeded.
struct Shop {
    dice: u64,
    made: u64,
}

impl Shop {
    /// Uniform in `0..n` (xorshift64*).
    fn below(&mut self, n: usize) -> usize {
        self.dice ^= self.dice >> 12;
        self.dice ^= self.dice << 25;
        self.dice ^= self.dice >> 27;
        let roll = self.dice.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32;
        usize::try_from(roll).unwrap() % n
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        (!of.is_empty()).then(|| &of[self.below(of.len())])
    }

    /// A number no command had yet.
    fn number(&mut self) -> u64 {
        self.made += 1;
        self.made
    }

    fn date(&mut self) -> BillDate {
        let days = ["2025-04-28", "2025-04-29", "2025-04-30"];
        days[self.below(days.len())].parse().unwrap()
    }

    fn mode(&mut self) -> PaymentMode {
        [PaymentMode::Cash, PaymentMode::Online, PaymentMode::Credit][self.below(3)]
    }

    fn bill(&mut self, now: &ProjectionSnapshot, crates: bool) -> Option<Intent> {
        let mut lines = Vec::new();
        let mut prices = Vec::new();
        let mut total = 0;
        for _ in 0..=self.below(2) {
            let product = self.pick(&now.products)?;
            if lines
                .iter()
                .all(|line: &DraftLine| line.product_id().value() != product.id)
            {
                let quantity = some(self.below(4));
                total += product.sell.minor_units() * i64::from(quantity.get());
                lines.push(DraftLine::new(ProductId::new(product.id), quantity));
                prices.push(product.sell);
            }
        }
        let customer = match self.below(4) {
            0 => DraftCustomer::Typed(alm_core::confirmation::WALK_IN.into()),
            _ => {
                let customer = self.pick(&now.customers)?;
                DraftCustomer::Selected {
                    id: DraftCustomerId::new(customer.id.clone()),
                    name: customer.name.clone(),
                }
            }
        };
        let listed = matches!(customer, DraftCustomer::Selected { .. });
        let date = self.date();
        let id = DraftId::new(1_000 + self.number());
        let mut draft = ProvisionalDraft::new(id, lines)
            .with_customer(customer)
            .with_bill_date(Some(date));
        if crates {
            let templates = &now.owner.as_ref()?.book.crates.templates;
            let template = self.pick(templates)?;
            let quantity = some(self.below(2));
            total += template.price.minor_units() * i64::from(quantity.get());
            let components = template
                .components
                .iter()
                .map(|&(product, quantity, piece)| {
                    let unit = if piece {
                        SaleUnit::Piece
                    } else {
                        SaleUnit::Case
                    };
                    CrateComponent::new(ProductId::new(product), quantity, unit)
                })
                .collect();
            draft.add_crate_row(
                CrateRow::new(quantity, components)
                    .with_price(template.name.clone(), template.price),
            );
        }
        // A bill of no listed customer is paid in full.
        let (paid, mode) = if listed {
            let paid = self.below(usize::try_from(total).unwrap() + 1);
            (i64::try_from(paid).unwrap(), self.mode())
        } else {
            (total, PaymentMode::Cash)
        };
        Some(Intent::PostSale(SaleIntent {
            draft,
            date,
            paid: rs(paid),
            prices,
            mode,
        }))
    }

    /// A bill whose lines are all sold by the case, without crates.
    fn plain_bill<'a>(&mut self, bills: &'a [BookSale]) -> Option<&'a BookSale> {
        let plain: Vec<&BookSale> = bills
            .iter()
            .filter(|bill| {
                !bill.cancelled
                    && bill.crate_rows.is_empty()
                    && bill.lines.iter().all(|line| !line.piece)
            })
            .collect();
        self.pick(&plain).copied()
    }

    fn whole_edit(&mut self, bill: &BookSale) -> Option<Intent> {
        let mut lines = Vec::new();
        for (at, line) in bill.lines.iter().enumerate() {
            lines.push(EditedLine {
                keep: Some(at),
                line: DraftLine::new(ProductId::new(line.product), some(self.below(4))),
                price: bill.prices[at],
            });
        }
        let customer = match &bill.customer {
            BookCustomerRef::Selected { id, name } => DraftCustomer::Selected {
                id: DraftCustomerId::new(id.clone()),
                name: name.clone(),
            },
            BookCustomerRef::Typed(_) | BookCustomerRef::Unassigned => return None,
        };
        Some(Intent::EditBill {
            draft: bill.draft,
            edit: Box::new(BillEdit {
                revision: bill.edits,
                customer,
                date: self.date(),
                mode: self.mode(),
                paid: rs(100),
                loading_rate: bill.loading_rate,
                lines,
                crates: Vec::new(),
                note: Some(format!("note {}", self.number())),
            }),
        })
    }

    fn order_terms(&mut self, now: &ProjectionSnapshot) -> Option<PurchaseOrderTerms> {
        let product = self.pick(&now.products)?;
        let line = PurchaseLineTerms {
            item: product.item.clone(),
            product: Some(product.id),
            ordered: some(self.below(9)).into(),
            rate: rs(3_000),
        };
        Some(PurchaseOrderTerms {
            supplier: Some((None, format!("Synthetic Depot {}", self.below(3)))),
            date: Some(self.date()),
            note: String::new(),
            lines: vec![line],
        })
    }

    fn cash_day(&mut self, id: Option<u64>) -> Intent {
        Intent::SaveCashDay {
            id,
            date: self.date(),
            amounts: CashBookAmounts {
                cash: rs(i64::try_from(self.number()).unwrap() * 100),
                ..CashBookAmounts::ZERO
            },
            notes: None,
        }
    }

    fn crate_terms(&mut self, now: &ProjectionSnapshot, id: Option<u64>) -> Option<Intent> {
        let product = self.pick(&now.products)?.id;
        Some(Intent::SaveCrate(CrateTerms {
            id,
            name: format!("Synthetic Crate {}", self.number()),
            price: rs(25_000),
            components: vec![(product, 2.into(), false)],
        }))
    }

    /// The next command of `kind`; `None` when the shop holds nothing it could be about.
    fn intent(&mut self, kind: &str, now: &ProjectionSnapshot) -> Option<Intent> {
        let owner = now.owner.as_ref()?;
        let book = &owner.book;
        // The orders nothing was received or closed of yet.
        let pending: Vec<_> = (book.purchasing.orders.iter())
            .filter(|order| {
                let untouched = |line: &BookOrderLine| line.received == 0 && line.closed == 0;
                !order.deleted && !order.cancelled && order.lines.iter().all(untouched)
            })
            .collect();
        Some(match kind {
            "bill" => self.bill(now, false)?,
            "mixed bill" => self.bill(now, true)?,
            "cancel" => Intent::CancelSale {
                draft: self.pick(&now.sales)?.draft_id,
                reason: Some("wrong order".into()),
            },
            "restore" => {
                let cancelled: Vec<_> = now.sales.iter().filter(|sale| sale.cancelled).collect();
                Intent::RestoreSale {
                    draft: self.pick(&cancelled)?.draft_id,
                }
            }
            "edit lines" => {
                let bill = self.plain_bill(&book.sales)?;
                Intent::EditSale {
                    draft: bill.draft,
                    lines: (bill.lines.iter().zip(&bill.prices))
                        .map(|(line, price)| {
                            (line.quantity.whole().unwrap() + 1, price.minor_units())
                        })
                        .collect(),
                }
            }
            "edit bill" => {
                let bill = self.plain_bill(&book.sales)?;
                self.whole_edit(bill)?
            }
            "payment" => Intent::RecordReceipt {
                customer: self.pick(&now.customers)?.id.clone(),
                date: self.date(),
                amount: rs(100),
                online: self.below(2) == 0,
                note: String::new(),
            },
            "opening" => Intent::SaveOpening {
                customer: self.pick(&now.customers)?.id.clone(),
                amount: Some(rs(i64::try_from(self.number()).unwrap() * 50)),
                date: None,
            },
            "new customer" => Intent::SaveCustomer(CustomerContact {
                name: format!("Synthetic Buyer {}", self.number()),
                ..CustomerContact::default()
            }),
            "edit customer" => {
                let customer = self.pick(&now.customers)?;
                // A new name moves the row to another place of the list.
                Intent::SaveCustomer(CustomerContact {
                    id: Some(customer.id.clone()),
                    name: format!("Synthetic {} Trader", self.number()),
                    was: Some(customer.name.clone()),
                    mobile: "90000 00009".into(),
                    ..CustomerContact::default()
                })
            }
            "delete customer" => {
                let settled: Vec<_> = (now.customers.iter())
                    .filter(|customer| customer.balance == rs(0))
                    .collect();
                Intent::DeleteCustomer {
                    id: self.pick(&settled)?.id.clone(),
                }
            }
            "new product" | "edit product" => {
                let edited = (kind == "edit product").then(|| self.pick(&now.products).cloned());
                let edited = edited.flatten();
                let next = now.products.iter().map(|p| p.id).max().unwrap_or(0) + 1;
                let buy = |id| owner.buy_rates.iter().find(|(p, _)| *p == id).map(|r| r.1);
                let number = self.number();
                Intent::SaveProduct(ProductTerms {
                    id: edited.as_ref().map_or(next, |p| p.id),
                    new: edited.is_none(),
                    item: (edited.as_ref())
                        .map_or_else(|| format!("Synthetic Item {number}"), |p| p.item.clone()),
                    brand: "Synthetic".into(),
                    buy: rs(4_000),
                    sell: rs(5_000 + i64::try_from(number).unwrap()),
                    reorder: None,
                    reviewed: (edited.as_ref()).and_then(|p| Some((buy(p.id)?, p.sell))),
                    pack: None,
                    label: None,
                    tax: None,
                    costs: None,
                })
            }
            "delete product" => Intent::DeleteProduct {
                id: now.products.last()?.id,
            },
            "add supplier" => Intent::AddSupplier {
                name: format!("Synthetic Supplier {}", self.number()),
                mobile: "90000 00008".into(),
                note: String::new(),
            },
            "edit supplier" => Intent::EditSupplier {
                id: self.pick(&now.suppliers)?.id,
                name: format!("Synthetic Mill {}", self.number()),
                mobile: String::new(),
                note: "by the canal".into(),
            },
            "delete supplier" => Intent::DeleteSupplier {
                id: self.pick(&now.suppliers)?.id,
            },
            "supplier prices" => Intent::SetSupplierPrices {
                product: self.pick(&now.products)?.id,
                rates: vec![(self.pick(&now.suppliers)?.id, Some(rs(3_100)))],
            },
            "order" => Intent::SavePurchaseOrder(self.order_terms(now)?),
            "edit order" => {
                let order = self.pick(&pending)?;
                Intent::EditPurchaseOrder {
                    po: order.id,
                    edits: order.edits,
                    terms: self.order_terms(now)?,
                }
            }
            "receive order" | "close order" => {
                let open: Vec<_> = (owner.purchase_orders.iter())
                    .filter(|order| order.lines.iter().any(|line| line.remaining != 0))
                    .collect();
                let order = self.pick(&open)?;
                let remaining = order.lines.iter().map(|line| line.remaining).collect();
                if kind == "close order" {
                    Intent::ClosePurchaseOrder {
                        po: order.id,
                        remaining,
                    }
                } else {
                    Intent::ReceivePurchaseOrder {
                        po: order.id,
                        date: Some(day()),
                        today: day(),
                        lines: (order.lines.iter())
                            .map(|line| (line.remaining.min(1.into()), line.rate))
                            .collect(),
                        remaining,
                    }
                }
            }
            "delete order" => {
                let order = self.pick(&pending)?;
                Intent::DeletePurchaseOrder {
                    po: order.id,
                    edits: order.edits,
                }
            }
            "new crate" => self.crate_terms(now, None)?,
            "edit crate" => {
                let id = self.pick(&now.crates)?.id;
                self.crate_terms(now, Some(id))?
            }
            "delete crate" => Intent::DeleteCrate {
                id: self.pick(&now.crates)?.id,
            },
            "godown" => Intent::SaveGodown {
                item: format!("Synthetic Ice {}", self.below(3)),
                cases: self.number().to_string(),
                note: String::new(),
            },
            "cash day" => self.cash_day(None),
            "edit cash day" => {
                let id = self.pick(&now.cash_days)?.id;
                self.cash_day(Some(id))
            }
            "delete cash day" => Intent::DeleteCashDay {
                id: self.pick(&now.cash_days)?.id,
            },
            "reorder level" => Intent::SetReorderDefault {
                level: u32::try_from(self.number()).unwrap(),
            },
            "loading" => Intent::SetLoadingDefault {
                rate: rs(i64::try_from(self.number()).unwrap()),
            },
            "shop details" => {
                let number = self.number();
                let profile = alm_core::synthetic_read_model::BusinessProfile {
                    name: format!("Synthetic Shop {number}"),
                    version: now.shop.as_ref()?.profile.version,
                    ..Default::default()
                };
                let level = u32::try_from(number).unwrap();
                Intent::SaveShopDetails(ShopDetailsTerms::new(&profile, level))
            }
            "stock count" => {
                let stock = self.pick(&now.stock)?;
                let product = book.products.iter().find(|p| p.id == stock.product)?;
                Intent::CountStock {
                    product: stock.product,
                    counted: stock.on_hand + 2,
                    fridge: None,
                    date: day(),
                    reason: Some("count".into()),
                    note: None,
                    on_hand: stock.on_hand,
                    loose: Some(0),
                    on_hand_pieces: Some(product.piece_qty),
                    pack: Some(product.pack_size),
                }
            }
            "backup restored" => Intent::RecordRestore,
            "import" => {
                let file = include_bytes!("../../alm-core/tests/legacy/rehearsal-b.json");
                let (_, plan) = alm_core::legacy::import::plan_file(file).unwrap();
                Intent::ImportLegacy(Box::new(plan))
            }
            _ => unreachable!("{kind}"),
        })
    }
}

fn submit(trial: &mut Trial, request: &str, intent: &Intent) -> Result<Outcome, AuthorityError> {
    let request = RequestId::new(request).unwrap();
    trial.authority.submit(Role::Owner, &request, intent)
}

fn owner_rows(trial: &Trial) -> ProjectionSnapshot {
    let batch = trial.authority.pull(Role::Owner, None).unwrap();
    batch.snapshot.unwrap()
}

/// All rows for the device's role, as an authority answers in `format`.
fn full_rows(trial: &mut Trial, format: u64) -> StoredRows {
    let role = trial.role();
    trial.authority.answer_in(format);
    let full = trial.authority.pull(role, None).unwrap();
    device_rows(None, &full).unwrap().unwrap()
}

/// The file and the screens' copy of it equal all rows in `format`, and the figures equal those
/// of the answer that carries the Sales list and the bills' costs.
fn assert_holds_all_rows(trial: &mut Trial, format: u64, what: &str) {
    let role = trial.role();
    let figures = full_rows(trial, NAMED_LISTS).snapshot(role).unwrap();
    let rows = full_rows(trial, format);
    let file = trial.projection.stored_rows().unwrap().unwrap();
    assert!(file == rows, "{what}: {role:?} rows");
    assert_eq!(rows.snapshot(role).unwrap(), figures, "{what}: {role:?}");
    let shown = trial.posted.stored().unwrap();
    assert_eq!(shown.snapshot, figures, "{what}: {role:?} on the screens");
    let read = trial.projection.load().unwrap().unwrap();
    assert_eq!(&read, shown, "{what}: {role:?} read again");
}

/// Pulls for `role` and returns how many requests it took.
fn follow(trial: &mut Trial, role: Role) -> usize {
    trial.reset_counts();
    if trial.role() == role {
        trial.refresh().unwrap();
    } else {
        // Opens the other role's file again.
        trial.set_owner(role == Role::Owner).unwrap();
    }
    trial.pulls()
}

fn other(role: Role) -> Role {
    match role {
        Role::Owner => Role::Manager,
        Role::Manager => Role::Owner,
    }
}

#[test]
fn a_device_that_follows_by_changes_holds_what_a_full_pull_brings() {
    let mut accepted = BTreeSet::new();
    let mut refused = BTreeMap::new();
    for seed in [0x5EED_0001, 0x00C0_FFEE, 0x0BAD_CAFE] {
        let root = Root::new(&format!("follow-{seed}"));
        let mut trial = Trial::open(&root.0, Some(day())).unwrap();
        for role in [Role::Manager, Role::Owner] {
            follow(&mut trial, role);
            assert_holds_all_rows(&mut trial, LIST_EDITS, "at first");
        }
        let mut shop = Shop {
            dice: seed,
            made: 0,
        };
        let mut step = 0;
        for round in 0..4 {
            let mut kinds = KINDS.to_vec();
            while !kinds.is_empty() {
                let kind = kinds.swap_remove(shop.below(kinds.len()));
                let now = owner_rows(&trial);
                let Some(intent) = shop.intent(kind, &now) else {
                    continue;
                };
                step += 1;
                match submit(&mut trial, &format!("follow-{step}"), &intent) {
                    Ok(_) => {
                        accepted.insert(kind);
                    }
                    Err(error) => {
                        refused.insert(kind, format!("{error:?}"));
                    }
                }
                // Some changes come together, and to a file opened again.
                let role = match shop.below(4) {
                    0 => continue,
                    1 => trial.role(),
                    _ => other(trial.role()),
                };
                let what = format!("seed {seed:#x}, step {step}, {kind}");
                assert_eq!(follow(&mut trial, role), 1, "{what}: {role:?} asked again");
                assert_holds_all_rows(&mut trial, LIST_EDITS, &what);
            }
            // The app starts again, and its server with no history of the changes.
            drop(trial);
            trial = Trial::open(&root.0, Some(day())).unwrap();
            for role in [Role::Manager, Role::Owner] {
                follow(&mut trial, role);
                let what = format!("seed {seed:#x}, started again after round {round}");
                assert_holds_all_rows(&mut trial, LIST_EDITS, &what);
            }
        }
    }
    for kind in KINDS {
        let refusal = refused.get(kind);
        assert!(
            accepted.contains(kind),
            "never accepted: {kind} {refusal:?}"
        );
    }
}

#[test]
fn a_server_without_list_edits_is_followed_and_its_update_costs_one_full_pull() {
    let root = Root::new("follow-named-lists");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    trial.projection.clear().unwrap();
    let mut shop = Shop {
        dice: 0x5EED_0002,
        made: 0,
    };
    let mut step = 0;
    let mut post = |trial: &mut Trial| {
        step += 1;
        let intent = shop.bill(&owner_rows(trial), false).unwrap();
        submit(trial, &format!("follow-{step}"), &intent).unwrap();
    };
    for role in [Role::Owner, Role::Manager] {
        trial.authority.answer_in(NAMED_LISTS);
        follow(&mut trial, role);
        assert_holds_all_rows(&mut trial, NAMED_LISTS, "at first");
        for _ in 0..3 {
            post(&mut trial);
            trial.authority.answer_in(NAMED_LISTS);
            assert_eq!(follow(&mut trial, role), 1, "{role:?}: one request");
            assert_holds_all_rows(&mut trial, NAMED_LISTS, "one more bill");
        }
        // The server is updated: its changes do not fit the rows held.
        full_rows(&mut trial, LIST_EDITS);
        post(&mut trial);
        assert_eq!(follow(&mut trial, role), 2, "{role:?}: then all rows");
        assert_holds_all_rows(&mut trial, LIST_EDITS, "after the update");
        post(&mut trial);
        assert_eq!(follow(&mut trial, role), 1, "{role:?}: then changes");
        assert_holds_all_rows(&mut trial, LIST_EDITS, "and followed again");
    }
}

#[test]
fn changes_a_device_cannot_prove_change_nothing_and_lead_to_a_full_pull() {
    type Damage = fn(&mut Value);
    let damages: [(&str, Damage); 5] = [
        ("a wrong checksum", |delta| {
            delta["lists"]["customers"]["sum"] = json!("0000000000000000");
        }),
        ("a missing row", |delta| {
            let lists = delta["lists"].as_object_mut().unwrap();
            let bills = lists
                .iter_mut()
                .find(|(path, _)| path.ends_with(".book.sales"));
            bills.unwrap().1["put"] = json!([]);
        }),
        ("a missing list", |delta| {
            delta["lists"].as_object_mut().unwrap().remove("customers");
        }),
        ("an unknown format", |delta| delta["format"] = json!(3)),
        ("a row no authority sends", |delta| {
            let lists = delta["lists"].as_object_mut().unwrap();
            let bills = lists
                .iter_mut()
                .find(|(path, _)| path.ends_with(".book.sales"));
            bills.unwrap().1["put"][0][2] = json!({"draft": "no bill"});
        }),
    ];
    let root = Root::new("follow-damaged");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let mut shop = Shop {
        dice: 0x5EED_0003,
        made: 0,
    };
    for role in [Role::Owner, Role::Manager] {
        follow(&mut trial, role);
        for (what, damage) in damages {
            let intent = shop.bill(&owner_rows(&trial), false).unwrap();
            let request = format!("follow-{role:?}-{}", shop.made);
            submit(&mut trial, &request, &intent).unwrap();
            let before = trial.projection.stored_rows().unwrap();
            let shown = trial.posted.stored().cloned();
            let (since, as_of) = trial.projection.checkpoint().unwrap().unwrap();
            let mut batch = trial
                .authority
                .pull(role, Some(PullSince::new(since, as_of)))
                .unwrap();
            let Some(PulledRows::Changes(delta)) = &mut batch.rows else {
                panic!("{what}: changes only")
            };
            damage(delta);
            let answer = trial.apply_pull_answer(role, Some(since), Ok(batch), None);
            let InitialPull::NeedsFresh { prior_checkpoint } = answer else {
                panic!("{role:?}, {what}: taken as it was")
            };
            assert_eq!(trial.projection.stored_rows().unwrap(), before, "{what}");
            assert_eq!(
                trial.projection.checkpoint().unwrap(),
                Some((since, as_of)),
                "{what}"
            );
            assert_eq!(trial.posted.stored().cloned(), shown, "{what}");
            let fresh = trial.authority.pull(role, None);
            let done = trial.apply_fresh_answer(role, fresh, Some(since), prior_checkpoint, None);
            assert!(matches!(done, PullDone::Changed), "{role:?}, {what}");
            assert_holds_all_rows(&mut trial, LIST_EDITS, what);
        }
    }
}

/// A row the file lost earlier shows in the checksum of the next change to its list; rows that
/// cannot be read are not shown at all, and the next pull brings everything.
#[test]
fn a_file_that_is_not_what_the_server_sent_is_filled_again() {
    let root = Root::new("follow-lost-row");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let mut shop = Shop {
        dice: 0x5EED_0004,
        made: 0,
    };
    for role in [Role::Owner, Role::Manager] {
        follow(&mut trial, role);
        let bills = match role {
            Role::Owner => "owner.book.sales",
            Role::Manager => "manager.book.sales",
        };
        let mut post = |trial: &mut Trial| {
            let intent = shop.bill(&owner_rows(trial), false).unwrap();
            submit(trial, &format!("follow-{}", shop.made), &intent).unwrap();
        };
        post(&mut trial);
        post(&mut trial);
        assert_eq!(follow(&mut trial, role), 1);

        let batch = trial.authority.pull(role, None).unwrap();
        let rows = trial.projection.stored_rows().unwrap().unwrap();
        let mut lost = rows.clone();
        lost.lists.get_mut(bills).unwrap().remove(0);
        trial.projection.apply_with_rows(&batch, &lost).unwrap();
        post(&mut trial);
        assert_eq!(follow(&mut trial, role), 2, "{role:?}: a lost row");
        assert_holds_all_rows(&mut trial, LIST_EDITS, "a lost row");

        let batch = trial.authority.pull(role, None).unwrap();
        let mut unread = trial.projection.stored_rows().unwrap().unwrap();
        unread.lists.get_mut(bills).unwrap()[0].1 = "[]".into();
        trial.projection.apply_with_rows(&batch, &unread).unwrap();
        trial.reload_projection().unwrap();
        assert!(trial.posted.stored().is_none(), "{role:?}: nothing shown");
        // Nothing is new at the server, and still the device asks for everything.
        assert_eq!(follow(&mut trial, role), 2, "{role:?}: a row not readable");
        assert_holds_all_rows(&mut trial, LIST_EDITS, "a row not readable");
    }
}

/// The bytes of the changes `role` gets after `intent`.
fn answer_after(trial: &mut Trial, role: Role, request: &str, intent: &Intent) -> usize {
    let held = trial.authority.pull(role, None).unwrap();
    submit(trial, request, intent).unwrap();
    let since = PullSince::new(held.checkpoint, held.as_of_ms);
    let batch = trial.authority.pull(role, Some(since)).unwrap();
    let Some(PulledRows::Changes(delta)) = batch.rows else {
        panic!("{request}: changes only")
    };
    delta.to_string().len()
}

#[test]
fn an_answer_after_one_change_does_not_grow_with_the_bills() {
    let root = Root::new("follow-size");
    let mut trial = Trial::open(&root.0, Some(day())).unwrap();
    let shop = owner_rows(&trial);
    let (customer, product) = (&shop.customers[0], &shop.products[0]);
    let post = |number: u64| {
        let line = DraftLine::new(ProductId::new(product.id), NonZeroU32::MIN);
        Intent::PostSale(SaleIntent {
            draft: ProvisionalDraft::new(DraftId::new(1_000 + number), vec![line])
                .with_customer(DraftCustomer::Selected {
                    id: DraftCustomerId::new(customer.id.clone()),
                    name: customer.name.clone(),
                })
                .with_bill_date(Some(day())),
            date: day(),
            paid: rs(0),
            prices: vec![product.sell],
            mode: PaymentMode::Cash,
        })
    };
    let payment = Intent::RecordReceipt {
        customer: customer.id.clone(),
        date: day(),
        amount: rs(100),
        online: false,
        note: String::new(),
    };
    let mut sizes = Vec::new();
    let mut number = 0;
    // The activity list, which keeps the last 200 entries, is full from the first measure on.
    for bills in [250, 500] {
        while number < bills {
            number += 1;
            submit(&mut trial, &format!("bill-{number}"), &post(number)).unwrap();
        }
        for role in [Role::Owner, Role::Manager] {
            number += 1;
            let request = format!("bill-{number}");
            sizes.push(answer_after(&mut trial, role, &request, &post(number)));
            let request = format!("payment-{number}");
            sizes.push(answer_after(&mut trial, role, &request, &payment));
        }
    }
    let (few, many) = sizes.split_at(4);
    for (few, many) in few.iter().zip(many) {
        assert!(*many < 8_192 && *many < few + 200, "{sizes:?}");
    }
}
