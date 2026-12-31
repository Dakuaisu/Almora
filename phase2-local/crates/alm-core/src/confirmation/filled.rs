//! A whole shop made again from the rows of a full backup, for an authority that holds nothing
//! after its own data was lost. The rows are checked, not trusted: a figure that follows from
//! others is worked out again, so a file that does not agree with itself shows when the rows the
//! authority would send are compared with the ones it was given. The SQL authority applies the
//! same rules (`alm_private.fill_from_backup_api`).
use std::collections::BTreeSet;

use serde_json::Value;

use super::ConfirmationFixture;
use super::manual_cashbook::ManualCashBook;
use super::owner_billing::{BillingDirectory, DirectoryCustomer, DirectoryProduct, customer_added};
use crate::legacy::import::LegacyImports;
use crate::projection::book::{ActivityRow, OwnerBook};
use crate::projection::rows::decode_rows;
use crate::projection::{ProjectionSnapshot, ShopDetails};
use crate::{Money, ProductId, Role};

mod checks;
mod compare;
mod figures;
pub use compare::{ShopTotals, difference};

/// Every refusal of a fill ends so: nothing of the file was kept.
pub const NOTHING_CHANGED: &str = "Nothing was changed.";

/// How far a fill puts the revision above the file's checkpoint and the authority's own: a device
/// may have pulled for long after the file was made.
pub const REVISION_STEP: u64 = 1_000_000;

/// No authority comes near this revision; a file that names a higher one is no shop's.
pub const HIGHEST_CHECKPOINT: u64 = 1_000_000_000_000_000;

/// Why an authority does not take the rows of a file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FillError {
    /// It already holds these records.
    Holds(&'static str),
    /// The rows are not those of a whole shop.
    Unreadable,
    /// The bill's lines do not come to its total, its cost or what it took from stock.
    Bill(u64),
    /// The product's stock is not what its lots hold less what is short.
    Stock(String),
    /// A next number that is already used.
    Number(&'static str),
    /// A record that others name is not there ("a customer").
    Unknown(&'static str),
    /// Where the rows the authority would send are not the file's.
    Differs(String),
}

impl FillError {
    /// What the person reads.
    pub fn words(&self) -> String {
        let what = match self {
            Self::Holds(what) => format!(
                "This server already holds {what}: only an empty server can be filled from a backup."
            ),
            Self::Unreadable => "The file does not hold the rows of a whole shop.".to_owned(),
            Self::Bill(invoice) => format!("Bill #{invoice} in the file does not add up."),
            Self::Stock(item) => {
                format!("The stock of {item} in the file is not what its lots hold.")
            }
            Self::Number(what) => format!("The file's next {what} number is already used."),
            Self::Unknown(what) => format!("The file names {what} it does not hold."),
            Self::Differs(place) => {
                format!("The server's rows would not be the file's at {place}.")
            }
        };
        format!("{what} {NOTHING_CHANGED}")
    }
}

/// The records `book` holds, by the first kind there is; `None` for a shop with none. The shop's
/// details, its settings and the log of saving them are no records: restoring a backup's settings
/// puts them on an empty server.
pub fn records_in(book: &OwnerBook) -> Option<&'static str> {
    [
        ("bills", !book.sales.is_empty()),
        ("payments", !book.receipts.is_empty()),
        // A shop starts with one product without a name or stock.
        (
            "products",
            book.products
                .iter()
                .any(|p| p.details.is_some() || p.piece_qty != 0),
        ),
        ("customers", !book.customers.is_empty()),
        ("purchase orders", !book.purchasing.orders.is_empty()),
        ("suppliers", !book.purchasing.suppliers.is_empty()),
        ("Cash Book days", !book.cash_days.is_empty()),
        (
            "GST invoices",
            !book.gst_bills.is_empty() || !book.gst_deleted.is_empty(),
        ),
        ("crates", !book.crates.templates.is_empty()),
        ("godown items", !book.godown.is_empty()),
        ("old-app imports", !book.legacy.manifests.is_empty()),
        (
            "records in its activity log",
            book.activity
                .iter()
                .any(|row| !matches!(row.kind.as_str(), "restore" | "shop-details")),
        ),
    ]
    .into_iter()
    .find_map(|(what, held)| held.then_some(what))
}

/// An authority's whole state as the rows of a file give it.
pub struct FilledShop {
    pub fixture: ConfirmationFixture,
    pub cashbook: ManualCashBook,
    pub directory: BillingDirectory,
    pub shop: ShopDetails,
    pub activity: Vec<ActivityRow>,
    pub legacy: LegacyImports,
}

impl FilledShop {
    /// The shop in an Owner's rows, checked against itself.
    ///
    /// # Errors
    /// See [`FillError`]; the caller compares what it would send with [`difference`].
    pub fn from_rows(rows: &Value) -> Result<Self, FillError> {
        if !rows["owner"]["book"].is_object() {
            return Err(FillError::Unreadable);
        }
        let mut snapshot = decode_rows(rows, Role::Owner).map_err(|_| FillError::Unreadable)?;
        let mut book = snapshot.owner.take().ok_or(FillError::Unreadable)?.book;
        for product in &mut book.products {
            let margin = (product.sell.minor_units())
                .checked_sub(product.buy.minor_units())
                .ok_or(FillError::Unreadable)?;
            product.margin = Money::from_minor_units(margin);
        }
        checks::check_records(&book, &snapshot)?;
        checks::check_stock(&book)?;
        let (mut fixture, cashbook) =
            ConfirmationFixture::from_owner_book(&book).map_err(|_| FillError::Unreadable)?;
        fixture.work_out_bills(&book)?;
        fixture.work_out_balances(&book)?;
        fixture.next_customer = next_customer(&book)?;
        let shop = snapshot.shop.clone().unwrap_or_default();
        fixture.bill_loading = Money::from_minor_units(shop.profile.loading_charge_minor);
        if fixture.bill_loading.minor_units() < 0 {
            return Err(FillError::Unreadable);
        }
        Ok(Self {
            fixture,
            cashbook,
            directory: directory(&book, &snapshot),
            shop,
            activity: book.activity,
            legacy: book.legacy,
        })
    }
}

/// The customers a bill, a payment or the list names, each with the name it is known by there.
fn named(book: &OwnerBook) -> impl Iterator<Item = (&str, &str)> {
    use crate::projection::book::BookCustomerRef;
    let bills = book.sales.iter().filter_map(|sale| match &sale.customer {
        BookCustomerRef::Selected { id, name } => Some((id.as_str(), name.as_str())),
        BookCustomerRef::Typed(_) | BookCustomerRef::Unassigned => None,
    });
    let payments = book.receipts.iter().filter_map(|receipt| {
        let (name, _) = receipt.selected.as_ref()?;
        Some((receipt.customer.as_str(), name.as_str()))
    });
    bills.chain(payments)
}

/// Above every customer number in the file; one deleted without a trace cannot be known.
fn next_customer(book: &OwnerBook) -> Result<u64, FillError> {
    book.customers
        .iter()
        .map(|customer| customer.id.as_str())
        .chain(named(book).map(|(id, _)| id))
        .map(customer_added)
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(FillError::Number("customer"))
}

/// The customers on file, then each deleted one by the name its payments show, else its bills.
fn directory(book: &OwnerBook, snapshot: &ProjectionSnapshot) -> BillingDirectory {
    let mut customers: Vec<_> = snapshot
        .customers
        .iter()
        .map(|c| DirectoryCustomer {
            id: c.id.clone(),
            name: c.name.clone(),
            mobile: c.mobile.clone(),
            addr1: c.addr1.clone(),
            addr2: c.addr2.clone(),
            gstin: c.gstin.clone(),
        })
        .collect();
    let mut known: BTreeSet<&str> = snapshot.customers.iter().map(|c| c.id.as_str()).collect();
    let paid = (book.receipts.iter().zip(&snapshot.receipts))
        .map(|(receipt, shown)| (receipt.customer.as_str(), shown.customer.as_str()));
    for (id, name) in paid.chain(named(book)) {
        if known.insert(id) {
            customers.push(DirectoryCustomer {
                id: id.to_owned(),
                name: name.to_owned(),
                ..DirectoryCustomer::default()
            });
        }
    }
    // Only a product billed at another rate than its own has an entry.
    let products = snapshot
        .catalog
        .iter()
        .filter(|row| (book.products.iter()).any(|p| p.id == row.id && p.sell != row.rate))
        .map(|row| DirectoryProduct {
            id: ProductId::new(row.id),
            name: "",
            provisional_rate: row.rate,
            gst_basis_points: super::gst_defaults::defaults(&row.name).0,
            pack_size: "",
            uom: "",
            packet_quantity: 1,
            mrp: None,
        })
        .collect();
    BillingDirectory {
        customers,
        products,
    }
}

#[cfg(test)]
mod tests;
