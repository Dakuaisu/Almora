//! New Bill customer and item suggestions.
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::{DraftCustomerId, Money, Role};

use crate::{Trial, views};

pub(crate) use crate::views::WALK_IN_CHOICE;

impl Trial {
    /// Current customer balance for the New Bill picker (`Owner` ledger or `Manager` book).
    pub(crate) fn customer_balance_for_picker(&self, id: &str) -> Money {
        match self.role() {
            Role::Owner => self
                .posted
                .customer_ledger(Role::Owner, &DraftCustomerId::new(id.to_owned()))
                .map_or(Money::from_minor_units(0), |ledger| ledger.closing),
            Role::Manager => self
                .posted
                .lists
                .customers
                .iter()
                .find(|row| row.id == id)
                .map_or(Money::from_minor_units(0), |row| row.balance),
        }
    }

    pub(crate) fn bill_customer_search(&self, q: &str) -> String {
        let found: Vec<(String, String, String)> = match self.manager_customers() {
            // Names-only fallback when a Manager has not pulled its book.
            Some(names) => BillingDirectory::search_customer_names(&names, q)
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
        let catalog = self.manager_catalog();
        let found = match &catalog {
            Some(catalog) => BillingDirectory::search_catalog(catalog, q),
            None => self.directory.search_products(self.drafting(), q),
        };
        let ids: Vec<String> = found.iter().map(|(id, _)| id.to_string()).collect();
        let fills: Vec<_> = found
            .iter()
            .zip(&ids)
            .map(|((_, name), id)| [("product", id.as_str()), ("product_q", *name)])
            .collect();
        views::search_options(
            &found
                .iter()
                .zip(&fills)
                .map(|((_, name), fill)| views::SearchOption {
                    fill,
                    label: name,
                    sub: "",
                    // The HTML's pick fills the line at once; here it adds the line.
                    submit: Some("add"),
                })
                .collect::<Vec<_>>(),
        )
    }
}
