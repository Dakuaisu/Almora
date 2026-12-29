//! New Bill customer and item suggestions, and the customer a bill's customer box names.
use std::num::NonZeroU64;

use alm_core::confirmation::WALK_IN;
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::{DraftCustomer, DraftCustomerId, Money, ProductId};

use crate::quantity_display::stock_label;
use crate::{Trial, views};

pub(crate) use crate::views::WALK_IN_CHOICE;

impl Trial {
    fn listed_customers(&self) -> Vec<(String, String)> {
        match self.manager_customers() {
            Some(names) => names
                .iter()
                .map(|c| (c.id.clone(), c.name.clone()))
                .collect(),
            None => self
                .directory
                .customers(self.drafting())
                .map(|c| (c.id, c.name))
                .collect(),
        }
    }

    /// A listed customer's `(id, name)`, as this role's pickers list them.
    pub(crate) fn listed_customer(&self, id: &str) -> Option<(String, String)> {
        self.listed_customers()
            .into_iter()
            .find(|(listed, _)| listed == id)
    }

    /// The draft with its customer's current name, when that customer was renamed since the
    /// draft was made (`syncCustomerName`, L776); `None` when nothing changed.
    pub(crate) fn renamed_draft(
        &self,
        draft: &alm_core::ProvisionalDraft,
    ) -> Option<alm_core::ProvisionalDraft> {
        let DraftCustomer::Selected { id, name } = draft.customer() else {
            return None;
        };
        let (_, current) = self.listed_customer(id.value())?;
        (current != *name).then(|| {
            draft.clone().with_customer(DraftCustomer::Selected {
                id: id.clone(),
                name: current,
            })
        })
    }

    /// The open bill takes its customer's current name, by id, when opened, drawn, saved or
    /// sent; a saved draft is written again with it and stays saved. `true`: it was renamed.
    pub(crate) fn follow_rename(&mut self) -> Result<bool, String> {
        let Some(renamed) = self
            .current
            .as_ref()
            .and_then(|(draft, _)| self.renamed_draft(draft))
        else {
            return Ok(false);
        };
        let saved = self.current.as_ref().is_some_and(|(_, saved)| *saved);
        if saved {
            self.drafts
                .save_draft(renamed.clone())
                .map_err(crate::text)?;
        }
        self.current = Some((renamed, saved));
        Ok(true)
    }

    /// The id's customer while its own name is typed (`None`: no name sent), else the one listed
    /// customer of the typed name, or on New Bill the walk-in. A name two customers share names
    /// no one, where the HTML's `custByName` (L1032) takes the first.
    pub(crate) fn box_customer(
        &self,
        id: &str,
        typed: Option<&str>,
        walk_in: bool,
    ) -> Option<DraftCustomer> {
        let listed = self.listed_customers();
        let selected = |(id, name): &(String, String)| DraftCustomer::Selected {
            id: DraftCustomerId::new(id.clone()),
            name: name.clone(),
        };
        let own = listed.iter().find(|(listed, _)| listed == id);
        let walk_in_choice = walk_in && id == WALK_IN_CHOICE;
        let Some(typed) = typed.map(str::trim) else {
            return own
                .map(selected)
                .or_else(|| walk_in_choice.then(|| DraftCustomer::Typed(WALK_IN.into())));
        };
        if let Some(own) = own.filter(|(_, name)| name.trim() == typed) {
            return Some(selected(own));
        }
        let namesakes: Vec<_> = listed
            .iter()
            .filter(|(_, name)| name.trim() == typed)
            .collect();
        if walk_in && typed == WALK_IN && (walk_in_choice || namesakes.is_empty()) {
            return Some(DraftCustomer::Typed(WALK_IN.into()));
        }
        match namesakes.as_slice() {
            [one] => Some(selected(one)),
            _ => None,
        }
    }

    /// Current customer balance for the New Bill picker (`Owner` ledger or `Manager` book),
    /// precomputed once per book rebuild.
    pub(crate) fn customer_balance_for_picker(&self, id: &str) -> Money {
        self.posted.customer_balance(id)
    }

    pub(crate) fn bill_customer_search(&self, q: &str) -> String {
        let found: Vec<(String, String, String)> = match self.manager_customers() {
            // Names-only fallback when a Manager has not pulled its book.
            Some(names) => BillingDirectory::search_customer_names(names, q)
                .into_iter()
                .map(|c| (c.id.clone(), c.name.clone(), String::new()))
                .collect(),
            None => self
                .directory
                .search_customers(self.drafting(), q)
                .into_iter()
                .map(|c| {
                    let closing = self.customer_balance_for_picker(&c.id);
                    // `bm[c.id] > 0`, whole rupees (L3490).
                    let sub = if closing.rounded_rupees() > 0 {
                        format!("due {}", views::money_r(closing))
                    } else {
                        c.mobile
                    };
                    (c.id, c.name, sub)
                })
                .collect(),
        };
        let query = q.trim().to_lowercase();
        let walk_in = alm_core::confirmation::WALK_IN;
        let mut found = found;
        if walk_in.to_lowercase().contains(&query) {
            found.insert(0, (WALK_IN_CHOICE.into(), walk_in.into(), "walk-in".into()));
            found.truncate(40);
        }
        let labels: Vec<String> = found
            .iter()
            .map(|(id, name, _)| {
                if id == WALK_IN_CHOICE {
                    format!("🚶 {name} (Cash)")
                } else {
                    name.clone()
                }
            })
            .collect();
        let options: Vec<_> = found
            .iter()
            .map(|(id, name, _)| [("customer", id.as_str()), ("customer_q", name.as_str())])
            .collect();
        views::search_options(
            &found
                .iter()
                .zip(&options)
                .zip(&labels)
                .map(|(((_, _, sub), fill), label)| views::SearchOption {
                    fill,
                    label,
                    sub,
                    submit: Some("select"),
                })
                .collect::<Vec<_>>(),
        )
    }

    pub(crate) fn bill_item_search(&self, q: &str) -> String {
        self.bill_item_options(q, ["product", "product_q"])
    }

    /// The items a bill may sell, for New Bill and Edit Bill: a pick fills the named product and
    /// name fields.
    pub(crate) fn bill_item_options(&self, q: &str, [product, name]: [&str; 2]) -> String {
        let found = match self.manager_catalog() {
            Some(catalog) => BillingDirectory::search_catalog(catalog, q),
            None => self.directory.search_products(self.drafting(), q),
        };
        let texts: Vec<(String, String)> = found
            .iter()
            .map(|(id, _)| (id.to_string(), self.item_note(*id)))
            .collect();
        let fills: Vec<_> = found
            .iter()
            .zip(&texts)
            .map(|((_, item), (id, _))| [(product, id.as_str()), (name, *item)])
            .collect();
        views::search_options(
            &found
                .iter()
                .zip(&texts)
                .zip(&fills)
                .map(|(((_, item), (_, sub)), fill)| views::SearchOption {
                    fill,
                    label: item,
                    sub,
                    // The HTML's pick fills the line at once; here it adds the line.
                    submit: Some("add"),
                })
                .collect::<Vec<_>>(),
        )
    }

    /// "company · stock 12" (L3669); stock may be below zero (DEC-041), and a Manager sees it
    /// (DEC-034).
    fn item_note(&self, id: ProductId) -> String {
        let row = (self.screen_rows(self.held_stored()).stock.iter())
            .find(|row| row.product == id.value());
        // A Manager's device without its book holds whole packets only.
        let stock = (self.posted.product_stock_quantity(self.role(), id))
            .map(|stock| stock_label(stock.pieces, stock.pack.into()))
            .or_else(|| row.map(|row| stock_label(row.on_hand, NonZeroU64::MIN)));
        let company = row.map_or("", |row| row.brand.as_str());
        stock.map_or_else(
            || company.to_owned(),
            |stock| format!("{company} · stock {stock}"),
        )
    }
}
