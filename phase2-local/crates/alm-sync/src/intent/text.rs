//! The canonical text of intents and the hosted `post_sale` terms.
use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::{
    BillDate, DraftCustomer, DraftCustomerId, DraftId, DraftLine, Money, ProductId,
    ProvisionalDraft, Quantity,
};

use super::codec::{self, escape, unescape};
use super::{Intent, SaleIntent};

fn customer_text(customer: &DraftCustomer) -> String {
    match customer {
        DraftCustomer::Selected { id, name } => {
            format!("s:{}:{}", escape(id.value()), escape(name))
        }
        DraftCustomer::Typed(name) => format!("t:{}", escape(name)),
        DraftCustomer::Unassigned => "u".into(),
    }
}

fn parse_customer(text: &str) -> Option<DraftCustomer> {
    Some(match text.split(':').collect::<Vec<_>>().as_slice() {
        ["s", id, name] => DraftCustomer::Selected {
            id: DraftCustomerId::new(unescape(id)?),
            name: unescape(name)?,
        },
        ["t", name] => DraftCustomer::Typed(unescape(name)?),
        ["u"] => DraftCustomer::Unassigned,
        _ => return None,
    })
}

fn keep_text(keep: Option<usize>) -> String {
    keep.map_or_else(|| codec::NONE.into(), |index| index.to_string())
}

fn parse_keeps(text: &str, count: usize) -> Option<Vec<Option<usize>>> {
    let keeps: Vec<_> = text
        .split(',')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            codec::NONE => Some(None),
            index => index.parse().ok().map(Some),
        })
        .collect::<Option<_>>()?;
    (keeps.len() == count).then_some(keeps)
}

/// `editbill draft= rev= customer= billdate= paid= lines= keep=`, then ` load=`, ` crates=`
/// with ` ckeep=`, and ` mode=` when set. Lines are written as a sale's are.
fn bill_edit_text(draft: DraftId, edit: &alm_core::confirmation::BillEdit) -> String {
    let lines = edit
        .lines
        .iter()
        .map(|edited| {
            let line = edited.line;
            format!(
                "{}x{}@{}{}{}",
                line.product_id().value(),
                line.quantity(),
                edited.price.minor_units(),
                if line.unit() == alm_core::SaleUnit::Piece {
                    ":pc"
                } else {
                    ""
                },
                if line.rate().is_some() { ":typed" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let keep = edit
        .lines
        .iter()
        .map(|edited| keep_text(edited.keep))
        .collect::<Vec<_>>()
        .join(",");
    let load = match edit.loading_rate.minor_units() {
        0 => String::new(),
        rate => format!(" load={rate}"),
    };
    let crates = if edit.crates.is_empty() {
        String::new()
    } else {
        format!(
            " crates={} ckeep={}",
            edit.crates
                .iter()
                .map(|c| alm_core::encode_crate_row(&c.row))
                .collect::<Vec<_>>()
                .join("/"),
            edit.crates
                .iter()
                .map(|c| keep_text(c.keep))
                .collect::<Vec<_>>()
                .join(",")
        )
    };
    format!(
        "editbill draft={draft} rev={} customer={} billdate={} paid={} lines={lines} keep={keep}{load}{crates}{}{}",
        edit.revision,
        customer_text(&edit.customer),
        edit.date,
        edit.paid.minor_units(),
        codec::mode_text(edit.mode),
        edit.note
            .as_ref()
            .map_or_else(String::new, |note| format!(" note={}", escape(note)))
    )
}

fn parse_bill_edit<'a>(
    get: &impl Fn(&str) -> Option<&'a str>,
) -> Option<alm_core::confirmation::BillEdit> {
    use alm_core::confirmation::{EditedCrate, EditedLine};
    let mut lines = Vec::new();
    for part in get("lines")?.split(',').filter(|p| !p.is_empty()) {
        let (product, rest) = part.split_once('x')?;
        let (qty, rest) = rest.split_once('@')?;
        let mut marks = rest.split(':');
        let price = Money::from_minor_units(marks.next()?.parse().ok()?);
        let mut line = DraftLine::new(
            ProductId::new(product.parse().ok()?),
            qty.parse::<Quantity>().ok()?.positive()?,
        );
        for mark in marks {
            line = match mark {
                "pc" => line.with_unit(alm_core::SaleUnit::Piece),
                "typed" => line.with_rate(Some(price)),
                _ => return None,
            };
        }
        lines.push((line, price));
    }
    let keeps = parse_keeps(get("keep")?, lines.len())?;
    let rows = match get("crates") {
        Some(rows) => rows
            .split('/')
            .map(|row| alm_core::decode_crate_row(row).ok())
            .collect::<Option<Vec<_>>>()?,
        None => Vec::new(),
    };
    let crate_keeps = match get("ckeep") {
        Some(text) => parse_keeps(text, rows.len())?,
        None if rows.is_empty() => Vec::new(),
        None => return None,
    };
    Some(alm_core::confirmation::BillEdit {
        revision: get("rev")?.parse().ok()?,
        customer: parse_customer(get("customer")?)?,
        date: get("billdate")?.parse().ok()?,
        mode: codec::parse_mode(get("mode"))?,
        paid: Money::from_minor_units(get("paid")?.parse().ok()?),
        loading_rate: match get("load") {
            Some(text) => Money::from_minor_units(text.parse().ok()?),
            None => Money::from_minor_units(0),
        },
        lines: lines
            .into_iter()
            .zip(keeps)
            .map(|((line, price), keep)| EditedLine { keep, line, price })
            .collect(),
        crates: rows
            .into_iter()
            .zip(crate_keeps)
            .map(|(row, keep)| EditedCrate { keep, row })
            .collect(),
        note: match get("note") {
            Some(note) => Some(unescape(note)?),
            None => None,
        },
    })
}

fn amounts_text(a: &CashBookAmounts) -> String {
    [
        a.cash, a.paytm, a.phonepe, a.goods, a.misc, a.salary, a.debt,
    ]
    .iter()
    .map(|m| m.minor_units().to_string())
    .collect::<Vec<_>>()
    .join(",")
}

impl Intent {
    /// The canonical text: one line, fields in a fixed order, values escaped.
    pub fn canonical(&self) -> String {
        match self {
            Self::PostSale(sale) => {
                let draft = &sale.draft;
                let customer = match draft.customer() {
                    DraftCustomer::Selected { id, name } => {
                        format!("s:{}:{}", escape(id.value()), escape(name))
                    }
                    DraftCustomer::Typed(name) => format!("t:{}", escape(name)),
                    DraftCustomer::Unassigned => "u".into(),
                };
                let lines = draft
                    .lines()
                    .iter()
                    .zip(&sale.prices)
                    .map(|(line, price)| {
                        // DEC-039 suffixes, written only when set: `:pc` (by Piece) and
                        // `:typed` (the reviewed price is the typed rate).
                        format!(
                            "{}x{}@{}{}{}",
                            line.product_id().value(),
                            line.quantity(),
                            price.minor_units(),
                            if line.unit() == alm_core::SaleUnit::Piece {
                                ":pc"
                            } else {
                                ""
                            },
                            if line.rate().is_some() { ":typed" } else { "" }
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let load = match draft.loading_rate().minor_units() {
                    0 => String::new(),
                    rate => format!(" load={rate}"),
                };
                // Crate rows beside the lines, each as the core's crate row text, joined by `/`.
                let crates = if draft.crate_rows().is_empty() {
                    String::new()
                } else {
                    format!(
                        " crates={}",
                        draft
                            .crate_rows()
                            .iter()
                            .map(alm_core::encode_crate_row)
                            .collect::<Vec<_>>()
                            .join("/")
                    )
                };
                format!(
                    "sale draft={} customer={customer} billdate={} date={} paid={} lines={lines}{load}{crates}{}{}",
                    draft.id(),
                    draft
                        .bill_date()
                        .map_or_else(|| "-".into(), |d| d.to_string()),
                    sale.date,
                    sale.paid.minor_units(),
                    codec::mode_text(sale.mode),
                    codec::note_text(draft.note())
                )
            }
            // The Reason is written only when given, so a request from before it keeps its text.
            Self::CancelSale { draft, reason } => match reason {
                Some(reason) => format!("cancel draft={draft} reason={}", escape(reason)),
                None => format!("cancel draft={draft}"),
            },
            Self::RestoreSale { draft } => format!("restore draft={draft}"),
            Self::EditBill { draft, edit } => bill_edit_text(*draft, edit),
            Self::EditSale { draft, lines } => format!(
                "edit draft={draft} lines={}",
                lines
                    .iter()
                    .map(|(q, r)| format!("{q}@{r}"))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Self::RecordReceipt {
                customer,
                date,
                amount,
                online,
                note,
            } => format!(
                "receipt customer={} date={date} amount={} mode={}{}",
                escape(customer),
                amount.minor_units(),
                if *online { "online" } else { "cash" },
                // Absent from a request from before the note, so it keeps its text.
                if note.is_empty() {
                    String::new()
                } else {
                    format!(" note={}", escape(note))
                }
            ),
            Self::SaveCashDay {
                id,
                date,
                amounts,
                notes,
            } => format!(
                "cashday id={} date={date} amounts={}{}",
                id.map_or_else(|| "-".into(), |id| id.to_string()),
                amounts_text(amounts),
                // Absent from a request from before the notes, so it keeps its text.
                notes.as_ref().map_or_else(String::new, |n| format!(
                    " notes={}:{}",
                    escape(&n.goods),
                    escape(&n.misc)
                ))
            ),
            Self::DeleteCashDay { id } => format!("cashdel id={id}"),
            other => codec::encode(other).unwrap_or_default(),
        }
    }

    /// Reads a canonical line back; `None` for anything `canonical` would not produce.
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split(' ');
        let kind = words.next()?;
        let fields: Vec<(&str, &str)> = words.map(|w| w.split_once('=')).collect::<Option<_>>()?;
        let get = |key: &str| fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
        let num = |key: &str| get(key)?.parse::<u64>().ok();
        let draft_id = |key: &str| DraftId::parse(get(key)?).ok();
        let date = |key: &str| get(key)?.parse::<BillDate>().ok();
        let intent = match kind {
            "sale" => {
                let customer = get("customer")?;
                let customer = match customer.split(':').collect::<Vec<_>>().as_slice() {
                    ["s", id, name] => DraftCustomer::Selected {
                        id: DraftCustomerId::new(unescape(id)?),
                        name: unescape(name)?,
                    },
                    ["t", name] => DraftCustomer::Typed(unescape(name)?),
                    ["u"] => DraftCustomer::Unassigned,
                    _ => return None,
                };
                let mut lines = Vec::new();
                let mut prices = Vec::new();
                for part in get("lines")?.split(',').filter(|p| !p.is_empty()) {
                    let (product, rest) = part.split_once('x')?;
                    let (qty, rest) = rest.split_once('@')?;
                    let mut marks = rest.split(':');
                    let price = Money::from_minor_units(marks.next()?.parse().ok()?);
                    let mut line = DraftLine::new(
                        ProductId::new(product.parse().ok()?),
                        qty.parse::<Quantity>().ok()?.positive()?,
                    );
                    for mark in marks {
                        line = match mark {
                            "pc" => line.with_unit(alm_core::SaleUnit::Piece),
                            "typed" => line.with_rate(Some(price)),
                            _ => return None,
                        };
                    }
                    lines.push(line);
                    prices.push(price);
                }
                let bill_date = match get("billdate")? {
                    "-" => None,
                    text => Some(text.parse().ok()?),
                };
                let load = match get("load") {
                    Some(text) => Money::from_minor_units(text.parse().ok()?),
                    None => Money::from_minor_units(0),
                };
                let mut draft = ProvisionalDraft::new(draft_id("draft")?, lines)
                    .with_customer(customer)
                    .with_bill_date(bill_date)
                    .with_loading_rate(load)
                    .with_note(match get("note") {
                        Some(note) => unescape(note)?,
                        None => String::new(),
                    });
                if let Some(rows) = get("crates") {
                    for row in rows.split('/') {
                        draft.add_crate_row(alm_core::decode_crate_row(row).ok()?);
                    }
                }
                Self::PostSale(SaleIntent {
                    draft,
                    date: date("date")?,
                    paid: Money::from_minor_units(get("paid")?.parse().ok()?),
                    prices,
                    mode: codec::parse_mode(get("mode"))?,
                })
            }
            "cancel" => Self::CancelSale {
                draft: draft_id("draft")?,
                reason: match get("reason") {
                    Some(text) => Some(unescape(text)?),
                    None => None,
                },
            },
            "editbill" => Self::EditBill {
                draft: draft_id("draft")?,
                edit: Box::new(parse_bill_edit(&get)?),
            },
            "restore" => Self::RestoreSale {
                draft: draft_id("draft")?,
            },
            "edit" => Self::EditSale {
                draft: draft_id("draft")?,
                lines: get("lines")?
                    .split(',')
                    .map(|part| {
                        let (q, r) = part.split_once('@')?;
                        Some((q.parse().ok()?, r.parse().ok()?))
                    })
                    .collect::<Option<_>>()?,
            },
            "receipt" => Self::RecordReceipt {
                customer: unescape(get("customer")?)?,
                date: date("date")?,
                amount: Money::from_minor_units(get("amount")?.parse().ok()?),
                online: match get("mode")? {
                    "online" => true,
                    "cash" => false,
                    _ => return None,
                },
                note: match get("note") {
                    Some(note) => unescape(note)?,
                    None => String::new(),
                },
            },
            "cashday" => {
                let values: Vec<Money> = get("amounts")?
                    .split(',')
                    .map(|v| v.parse().ok().map(Money::from_minor_units))
                    .collect::<Option<_>>()?;
                let [cash, paytm, phonepe, goods, misc, salary, debt] = values.as_slice() else {
                    return None;
                };
                Self::SaveCashDay {
                    id: match get("id")? {
                        "-" => None,
                        id => Some(id.parse().ok()?),
                    },
                    date: date("date")?,
                    amounts: CashBookAmounts {
                        cash: *cash,
                        paytm: *paytm,
                        phonepe: *phonepe,
                        goods: *goods,
                        misc: *misc,
                        salary: *salary,
                        debt: *debt,
                    },
                    notes: match get("notes") {
                        Some(notes) => {
                            let (goods, misc) = notes.split_once(':')?;
                            Some(alm_core::confirmation::manual_cashbook::CashDayNotes {
                                goods: unescape(goods)?,
                                misc: unescape(misc)?,
                            })
                        }
                        None => None,
                    },
                }
            }
            "cashdel" => Self::DeleteCashDay { id: num("id")? },
            other => codec::parse(other, fields)?,
        };
        (intent.canonical() == text).then_some(intent)
    }

    /// The `post_sale` terms JSON of the hosted schema: `{"draft_id", "lines": [{"product_id",
    /// "quantity", "unit_price_minor"}]}`; `None` for other intents.
    pub fn supabase_terms(&self) -> Option<String> {
        let Self::PostSale(sale) = self else {
            return None;
        };
        let lines = sale
            .draft
            .lines()
            .iter()
            .zip(&sale.prices)
            .map(|(line, price)| {
                format!(
                    r#"{{"product_id": {}, "quantity": {}, "unit_price_minor": {}{}{}}}"#,
                    line.product_id().value(),
                    line.quantity().to_json(),
                    price.minor_units(),
                    if line.unit() == alm_core::SaleUnit::Piece {
                        r#", "piece": true"#
                    } else {
                        ""
                    },
                    if line.rate().is_some() {
                        r#", "typed": true"#
                    } else {
                        ""
                    }
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let load = match sale.draft.loading_rate().minor_units() {
            0 => String::new(),
            rate => format!(r#", "loading_minor": {rate}"#),
        };
        let mode = match crate::wire::payment_mode(sale.mode) {
            Some(mode) => format!(r#", "payment_mode": "{mode}""#),
            None => String::new(),
        };
        Some(format!(
            r#"{{"draft_id": "{}", "lines": [{lines}]{load}{mode}}}"#,
            sale.draft.id()
        ))
    }
}
