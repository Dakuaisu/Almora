//! Canonical, immutable confirmation intents and outcomes. The text form is what the outbox
//! stores before sending and what the authority compares on a retry: equal text, equal intent.
mod codec;
mod outcome;
#[cfg(test)]
mod tests;
mod text;

use alm_core::confirmation::PaymentMode;
use alm_core::confirmation::manual_cashbook::CashBookAmounts;
use alm_core::synthetic_read_model::BusinessProfile;
use alm_core::{BillDate, DraftId, Money, ProvisionalDraft, Quantity};

/// A reviewed sale: the saved draft, the confirmed date and payment, and the unit price of
/// every line as reviewed. The authority rejects it as stale if any price changed. A line sold
/// by Piece or at a typed rate (DEC-039) carries that in the draft; a typed rate posts as it
/// is, the reviewed price of every other line must still be current.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SaleIntent {
    pub draft: ProvisionalDraft,
    pub date: BillDate,
    pub paid: Money,
    pub prices: Vec<Money>,
    /// The bill's Payment Mode (DEC-040); a request from before it is a cash bill.
    pub mode: PaymentMode,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Intent {
    PostSale(SaleIntent),
    /// A crate sold from a saved template, with the template as reviewed.
    SellCrate(CrateSale),
    CancelSale {
        draft: DraftId,
        /// The Reason typed when cancelling; `None` for none, and for every earlier request.
        reason: Option<String>,
    },
    RestoreSale {
        draft: DraftId,
    },
    /// `(quantity, rate in paise)` per existing line: the edit queued before whole-bill edits.
    EditSale {
        draft: DraftId,
        lines: Vec<(u32, i64)>,
    },
    /// The whole bill as Edit Bill saves it, made from the bill at `edit.revision`.
    EditBill {
        draft: DraftId,
        edit: Box<alm_core::confirmation::BillEdit>,
    },
    RecordReceipt {
        customer: String,
        date: BillDate,
        amount: Money,
        online: bool,
        /// Receive Payment's "Note (optional)"; blank in requests from before it.
        note: String,
    },
    /// Saves a Cash Book day (`id` edits an existing row).
    SaveCashDay {
        id: Option<u64>,
        date: BillDate,
        amounts: CashBookAmounts,
        /// Goods Purchase and Misc Expense notes; `None` (a request from before them) leaves
        /// them as they are.
        notes: Option<alm_core::confirmation::manual_cashbook::CashDayNotes>,
    },
    DeleteCashDay {
        id: u64,
    },
    /// Products add or edit (`new` for add) with the reviewed buy and sell of an edit.
    SaveProduct(ProductTerms),
    DeleteProduct {
        id: u64,
    },
    /// Suppliers' Add Supplier; Mobile and Note / Area are empty in requests from before them.
    AddSupplier {
        name: String,
        mobile: String,
        note: String,
    },
    /// Suppliers' Edit Supplier: a new name renames its orders and quotes too.
    EditSupplier {
        id: u64,
        name: String,
        mobile: String,
        note: String,
    },
    /// Suppliers' Delete: its orders and quotes stay.
    DeleteSupplier {
        id: u64,
    },
    /// One product row of supplier quotes: `(supplier index, rate or clear)`.
    SetSupplierPrices {
        product: u64,
        rates: Vec<(u64, Option<Money>)>,
    },
    SavePurchaseOrder(PurchaseOrderTerms),
    /// The PO form saved over order `po`, which must still be Pending with `edits` changes.
    EditPurchaseOrder {
        po: u64,
        edits: u64,
        terms: PurchaseOrderTerms,
    },
    /// Deletes order `po`, `edits` changes into it when the question was asked.
    DeletePurchaseOrder {
        po: u64,
        edits: u64,
    },
    /// `(quantity, rate)` per PO line, with each line's remaining quantity as reviewed.
    ReceivePurchaseOrder {
        po: u64,
        date: Option<BillDate>,
        today: BillDate,
        lines: Vec<(Quantity, Money)>,
        remaining: Vec<Quantity>,
    },
    /// Receives quantities only (DEC-034: a Manager's receiving): each line at the order's own
    /// rate, with each line's remaining quantity as reviewed.
    ReceiveGoods {
        po: u64,
        date: Option<BillDate>,
        today: BillDate,
        lines: Vec<Quantity>,
        remaining: Vec<Quantity>,
    },
    /// "Close remaining", with each line's remaining quantity as reviewed.
    ClosePurchaseOrder {
        po: u64,
        remaining: Vec<Quantity>,
    },
    SaveCrate(CrateTerms),
    DeleteCrate {
        id: u64,
    },
    /// The Settings default reorder level, used when a product is saved with a blank level.
    SetReorderDefault {
        level: u32,
    },
    /// The shop's New Bill loading charge per packet, which a Manager's drafts start with.
    SetLoadingDefault {
        rate: Money,
    },
    /// The Settings Business Profile form, whole, or the profile of a restored backup.
    SaveShopDetails(ShopDetailsTerms),
    /// The device restored a backup file: the authority logs the HTML's `restore` entry.
    RecordRestore,
    /// Gives an authority that holds no records the shop of a full backup, after the server's own
    /// data was lost.
    FillFromBackup(Box<ShopFill>),
    /// Imports a legacy backup file as the core mapped it (`legacy::import::plan`): the
    /// authority places each record by its legacy ID and records a manifest and quarantine.
    ImportLegacy(Box<alm_core::legacy::import::ImportPlan>),
    /// The Owner's decision on one quarantined legacy record (import as corrected, or keep it
    /// excluded), with a reason. Never sent automatically.
    ResolveLegacyQuarantine(Box<alm_core::legacy::resolve::QuarantineDecision>),
    SaveOpening {
        customer: String,
        amount: Option<Money>,
        date: Option<BillDate>,
    },
    /// Adds a customer (no ID) or changes a customer's mobile and address (DEC-034), and, the
    /// Owner's (DEC-042), its name, GSTIN and opening balance, each only when the form changed it.
    SaveCustomer(alm_core::confirmation::owner_billing::CustomerContact),
    /// The Customers form's Delete (DEC-042): refused while a balance remains.
    DeleteCustomer {
        id: String,
    },
    /// A manual godown row as typed (cases are validated by the authority).
    SaveGodown {
        item: String,
        cases: String,
        note: String,
    },
    /// Takes a row off the manual godown list by its name.
    DeleteGodown {
        item: String,
    },
    /// A physical count against the on-hand quantity the form showed. Whole packets and
    /// pieces are signed: stock may be below zero (DEC-041).
    CountStock {
        product: u64,
        counted: i64,
        fridge: Option<u32>,
        date: BillDate,
        reason: Option<String>,
        note: Option<String>,
        on_hand: i64,
        loose: Option<u32>,
        on_hand_pieces: Option<i64>,
        pack: Option<u32>,
    },
    /// A standalone GST bill record (`GstBill::to_record_text`), numbered by the authority.
    SaveGstBill {
        bill: String,
    },
    SaveReviewedGstBill {
        bill: String,
        previous: Option<u64>,
    },
    CancelGstBill {
        id: u64,
    },
    DeleteGstBill {
        id: u64,
    },
    /// Moves a bill or deletion marker from the device GST tables into the authority.
    ImportGstBill {
        bill: Option<String>,
        deleted: Option<u64>,
    },
}

impl Intent {
    /// The DEC-034 matrix row this intent needs ([`alm_core::permissions::MATRIX`]).
    pub const fn capability(&self) -> alm_core::permissions::Capability {
        use alm_core::permissions::Capability as C;
        match self {
            Self::PostSale(_) => C::PostSale,
            Self::SellCrate(_) => C::SellCrate,
            Self::CancelSale { .. } => C::CancelSale,
            Self::RestoreSale { .. } => C::RestoreSale,
            Self::EditSale { .. } | Self::EditBill { .. } => C::EditSale,
            Self::RecordReceipt { .. } => C::RecordReceipt,
            Self::SaveCashDay { id: None, .. } => C::CloseCashDay,
            Self::SaveCashDay { id: Some(_), .. } => C::EditCashDay,
            Self::DeleteCashDay { .. } => C::DeleteCashDay,
            Self::SaveProduct(_) => C::SaveProduct,
            Self::DeleteProduct { .. } => C::DeleteProduct,
            Self::AddSupplier { .. } => C::AddSupplier,
            Self::EditSupplier { .. } => C::EditSupplier,
            Self::DeleteSupplier { .. } => C::DeleteSupplier,
            Self::SetSupplierPrices { .. } => C::SetSupplierPrices,
            Self::SavePurchaseOrder(_) | Self::EditPurchaseOrder { .. } => C::SavePurchaseOrder,
            Self::DeletePurchaseOrder { .. } => C::DeletePurchaseOrder,
            Self::ReceivePurchaseOrder { .. } => C::ReceiveGoodsAtRates,
            Self::ReceiveGoods { .. } => C::ReceiveGoods,
            Self::ClosePurchaseOrder { .. } => C::ClosePurchaseOrder,
            Self::SaveCrate(_) => C::SaveCrate,
            Self::DeleteCrate { .. } => C::DeleteCrate,
            Self::SetReorderDefault { .. } => C::SetReorderDefault,
            Self::SetLoadingDefault { .. } => C::SetLoadingDefault,
            Self::SaveShopDetails(_) => C::SaveShopDetails,
            Self::RecordRestore => C::RecordRestore,
            Self::FillFromBackup(_) => C::FillFromBackup,
            Self::ImportLegacy(_) => C::ImportLegacy,
            Self::ResolveLegacyQuarantine(_) => C::ResolveLegacyQuarantine,
            Self::SaveOpening { .. } => C::SaveOpening,
            Self::SaveCustomer(c)
                if c.was.is_some() || c.gstin.is_some() || c.opening.is_some() =>
            {
                C::EditCustomer
            }
            Self::SaveCustomer(_) => C::SaveCustomer,
            Self::DeleteCustomer { .. } => C::DeleteCustomer,
            Self::SaveGodown { .. } => C::SaveGodown,
            Self::DeleteGodown { .. } => C::DeleteGodown,
            Self::CountStock { .. } => C::CountStock,
            Self::SaveGstBill { .. } | Self::SaveReviewedGstBill { .. } => C::SaveGstBill,
            Self::CancelGstBill { .. } | Self::DeleteGstBill { .. } => C::SetGstBillState,
            Self::ImportGstBill { .. } => C::ImportGstBill,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProductTerms {
    pub id: u64,
    pub new: bool,
    pub item: String,
    pub brand: String,
    pub buy: Money,
    pub sell: Money,
    pub reorder: Option<u32>,
    /// For an edit: the buy and sell rates the form was opened with.
    pub reviewed: Option<(Money, Money)>,
    /// Pcs/Packet; `None` (a request from before the field) leaves the pack as it is.
    pub pack: Option<std::num::NonZeroU32>,
    /// Pack Size, Unit and MRP (DEC-039); `None` (a request from before them) leaves them.
    pub label: Option<alm_core::confirmation::ProductLabel>,
    /// GST %, Cess % and HSN / SAC, each `None` for automatic; `None` (a request from before
    /// them) leaves them.
    pub tax: Option<alm_core::confirmation::ProductTaxOverrides>,
    /// Avg Cost and Opening Stock Cost (Owner only, DEC-034); `None` (a request from before
    /// them) leaves both.
    pub costs: Option<alm_core::confirmation::ProductCosts>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseLineTerms {
    pub item: String,
    pub product: Option<u64>,
    pub ordered: Quantity,
    pub rate: Money,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PurchaseOrderTerms {
    /// `(saved supplier index, name)`.
    pub supplier: Option<(Option<u64>, String)>,
    pub date: Option<BillDate>,
    pub note: String,
    pub lines: Vec<PurchaseLineTerms>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrateTerms {
    pub id: Option<u64>,
    pub name: String,
    pub price: Money,
    /// `(product, quantity, piece)`.
    pub components: Vec<(u64, Quantity, bool)>,
}

/// The shop's details as saved: every field of the form, and the version they were made from,
/// which must still be the authority's.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShopDetailsTerms {
    pub version: u64,
    pub name: String,
    pub tagline: String,
    /// The proprietor's name; printed nowhere, so never sent to a Manager.
    pub owner: String,
    pub mobile: String,
    pub address: String,
    pub gstin: String,
    pub fssai: String,
    pub show_fssai: bool,
    pub show_gstin: bool,
    pub loading: Money,
    pub reorder: u32,
}

impl ShopDetailsTerms {
    /// `profile`, made from the version it names, with the default reorder level.
    pub fn new(profile: &BusinessProfile, reorder: u32) -> Self {
        let (show_fssai, show_gstin) = profile.shows();
        Self {
            version: profile.version,
            name: profile.name.clone(),
            tagline: profile.tagline.clone(),
            owner: profile.owner.clone(),
            mobile: profile.mobile.clone(),
            address: profile.address.clone(),
            gstin: profile.gstin.clone(),
            fssai: profile.fssai.clone(),
            show_fssai,
            show_gstin,
            loading: profile.loading_charge(),
            reorder,
        }
    }

    pub(crate) fn profile(&self) -> BusinessProfile {
        BusinessProfile {
            name: self.name.clone(),
            tagline: self.tagline.clone(),
            owner: self.owner.clone(),
            mobile: self.mobile.clone(),
            address: self.address.clone(),
            loading_charge_minor: self.loading.minor_units(),
            fssai: self.fssai.clone(),
            gstin: self.gstin.clone(),
            show_fssai: Some(self.show_fssai),
            show_gstin: Some(self.show_gstin),
            version: self.version,
            ..BusinessProfile::default()
        }
    }
}

/// The shop of a full backup: an Owner's rows as the lost server sent them, as JSON text, and the
/// checkpoint they were sent at.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShopFill {
    pub checkpoint: u64,
    pub rows: String,
}

impl ShopFill {
    /// What the stored text of its intent starts with.
    pub const KIND: &str = "backupfill";

    pub fn new(held: &alm_core::synthetic_read_model::HeldBook) -> Self {
        Self {
            checkpoint: held.checkpoint,
            rows: held.rows.to_string(),
        }
    }

    /// The SHA-256 of the rows, which stands for them where the authority keeps the request.
    pub fn digest(&self) -> String {
        alm_core::legacy::sha256_hex(self.rows.as_bytes())
    }
}

/// A crate sale: `quantity` crates of saved template `template` for a directory customer, with
/// the template's rate and components (`(product, quantity, piece)`) as the Owner reviewed them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrateSale {
    pub draft: DraftId,
    pub template: u64,
    pub quantity: Quantity,
    /// `(directory ID, name)`.
    pub customer: (String, String),
    pub date: BillDate,
    pub paid: Money,
    pub rate: Money,
    pub components: Vec<(u64, Quantity, bool)>,
    /// The bill's Payment Mode (DEC-040); a request from before it is a cash bill.
    pub mode: PaymentMode,
    /// The bill's note; blank in a request from before it.
    pub note: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SaleReceipt {
    pub draft: DraftId,
    pub invoice: u64,
    /// The bill's whole packets, below zero when more came back than went out.
    pub quantity: i64,
    pub total: Money,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Sale(SaleReceipt),
    Done,
    GstNumber(u64),
    /// The authority's identity for a created record (supplier, PO, crate template).
    Created(u64),
}

/// What the authority holds for a request, checked against the intent the device stored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lookup {
    /// It committed with this intent: the stored outcome.
    Committed(Outcome),
    /// Nothing was committed under the request: retrying it with the same ID is safe.
    NotCommitted,
    /// Nothing is known of it on an authority filled from a backup, which holds no request from
    /// before: what it asked for may be among the records already.
    Filled,
    /// The request ID was used for another intent.
    OtherIntent,
}
