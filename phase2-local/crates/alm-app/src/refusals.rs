//! What a refusal says on screen: the HTML's toast wording where it has one, plain words
//! otherwise; never a Rust type name or debug output. The refusal is read from its debug text
//! (the innermost known variant wins), so every core, sync and store error maps here.

use alm_core::confirmation::{ConfirmationError, ConfirmationFixture, PurchaseError};

/// The HTML's toast for a bill or form row without an item or quantity (`saveBill`).
pub(crate) const NO_ITEM: &str = "Add at least one item with quantity";
/// A bill's quantity that is no number, zero, or has a fourth decimal (DEC-044).
pub(crate) const BAD_QUANTITY: &str = "Quantity must be a number, with up to three decimals, and not zero. A return is below zero, such as -2.";
/// The same for what a crate holds, which is never below zero.
pub(crate) const BAD_CONTENTS: &str = "Quantity must be above zero, with up to three decimals.";
/// The HTML's toasts for a bill without a customer or a date (`saveBill`).
pub(crate) const NO_CUSTOMER: &str = "Choose a customer (or 'Local - Neighbor')";
pub(crate) const NO_BILL_DATE: &str = "Pick the bill date";
/// The HTML's toast for a missing or invalid amount; also what a refused amount reads as.
pub(crate) const ENTER_AMOUNT: &str = "Enter amount";
pub(crate) const PAYMENT_MODE: &str = "Choose the Payment Mode: Cash, Online or Credit.";
/// DEC-034: what a Manager reads for an Owner-only action.
pub(crate) const OWNER_ONLY: &str = alm_core::permissions::OWNER_ONLY;
pub(crate) const ENTER_LOOSE: &str = "Enter loose pieces (0 if none).";
pub(crate) const INVALID_LOOSE: &str = "Loose pieces must be a whole number.";
const FALLBACK: &str = "That didn't work — check the entries and try again.";

fn wording(token: &str) -> Option<&'static str> {
    Some(match token {
        "MissingBillableItems" | "MissingItems" | "NoUsableRows" | "TooManyLines" => NO_ITEM,
        "Empty" => "Add at least one item to the crate",
        "EmptyCart" => "Cart is empty — press ➕ on the items you want to order",
        "MissingCustomerName" | "MissingCustomer" | "PickCustomer" | "Customer" => {
            "Pick a customer"
        }
        "MissingBillDate" | "Date" => NO_BILL_DATE,
        "MissingDate" | "MissingSaleDate" | "DateOutOfRange" => "Pick the date",
        "InvalidGstin" => "GSTIN must be exactly 15 characters",
        "InvalidEway" => "E-Way Bill number must be 12 digits",
        "ItemNameRequired" => "Enter item name",
        "MissingSupplier" => "Enter supplier",
        "InvalidCount" | "InvalidFridgeCount" => "Enter the counted quantity",
        "MissingLoosePieces" => ENTER_LOOSE,
        "InvalidLoosePieces" => INVALID_LOOSE,
        "InvalidPacketQuantity" => alm_core::confirmation::PACKET_QUANTITY_INVALID,
        "PackChangeWithStock" => alm_core::confirmation::PACKET_QUANTITY_WITH_STOCK,
        "InvalidMrp" => alm_core::confirmation::MRP_INVALID,
        "PieceRateRequired" => alm_core::confirmation::PIECE_RATE_REQUIRED,
        "SplitsPiece" => {
            "A quantity here would split a piece: enter one that comes to whole pieces."
        }
        "PartPiece" => "Pieces must be a whole number.",
        "InvalidCases" | "QuantityOutOfRange" => "Enter quantity (cases)",
        "InvalidReceipt" => RECEIVE,
        "InvalidAmount" | "Invalid" | "InvalidPrice" => ENTER_AMOUNT,
        "LoadingCharge" => "Enter the loading charge in rupees per packet.",
        "OrderNotFound" => "PO not found",
        "OrderNotPending" => "This purchase order is already closed.",
        "StaleOrderNote" => "This purchase order changed — open it again.",
        "AccessDenied" | "Denied" => OWNER_ONLY,
        "StaleReview" => {
            "Prices, stock or the bill changed since this was reviewed — review it again."
        }
        "DraftAlreadyPosted" | "AlreadyPosted" => "This bill is already posted.",
        "RequestConflict" | "Conflict" | "ProductIdInUse" => {
            "Another change got there first — open it again and retry."
        }
        "DraftNotFound" | "NotFound" | "RowNotFound" | "SaleNotFound" | "ProductNotFound"
        | "SupplierNotFound" => "Not found — it may have been deleted.",
        "UnknownProduct" => "Select a connected product.",
        "InvalidDraft" | "UnsupportedCrateRow" => {
            "This bill can't be priced as entered — check its items and crates."
        }
        "ProductInUse" => "This product is on posted bills.",
        "Cancelled" => "This bill is cancelled.",
        "Deleted" => "This bill was deleted.",
        "Overflow" | "AmountOverflow" | "ReceiptOverflow" | "VersionOverflow" => {
            "The amount is too large."
        }
        "UnsupportedRounding" | "InvalidMetadata" | "MissingTax" | "Calculation" => {
            "This amount can't be split into exact GST."
        }
        "UnsupportedSalesRecord"
        | "UnsupportedRecord"
        | "InvalidLineDisplay"
        | "UnknownFrozenCost" => "This bill can't be shown here.",
        "NoSavedDraft" | "ActiveDraftMismatch" | "DurableStoreRequired" => {
            "Save the bill as a draft first."
        }
        "NoReview" => "Review the sale before confirming.",
        "WalkInNotPaidInFull" => alm_core::confirmation::WALK_IN_PAID_IN_FULL,
        "WalkInWithCrates" => alm_core::confirmation::WALK_IN_ITEMS_ONLY,
        "WalkInOnCredit" => alm_core::confirmation::WALK_IN_CASH_OR_ONLINE,
        "ReviewLimit" => "Too many reviews are open — confirm or clear one first.",
        "Unavailable" => "Sync failed — check URL & internet",
        "SignedOut" => "Signed out — sign in again.",
        "Refused" => "Sign-in refused — check the email and password.",
        "InvalidArchive" | "NotJson" | "InvalidSnapshot" | "InvalidOutput" => "Invalid backup file",
        "Io"
        | "Storage"
        | "Sqlite"
        | "Corrupt"
        | "Json"
        | "System"
        | "InvalidPath"
        | "InvalidAccountScope"
        | "AccountStoreMismatch" => "Could not save — use folder/cloud backup!",
        "NoProducts" => "This backup holds no products.",
        "NotQuarantined" | "AlreadyResolved" | "AlreadyImported" => {
            "This record was already handled."
        }
        "NoReason" => "Enter a reason.",
        "Unresolved" => "Resolve the held records first.",
        "Missing" | "DigestMismatch" => "The legacy file changed or is missing — choose it again.",
        _ => return None,
    })
}

const PIECES: &str = "The crate's pieces don't make whole packets.";
const RECEIVE: &str = "Enter at least one quantity to receive";

/// New Bill's pricing refusal; a crate amount refused means pieces that don't make packets.
pub(crate) fn pricing(
    shop: &ConfirmationFixture,
    error: &alm_core::confirmation::owner_billing::NewBillPricingError,
) -> String {
    use alm_core::confirmation::owner_billing::NewBillPricingError;
    match error {
        NewBillPricingError::Crates(error) => crate_pricing(shop, error),
        other => user_message(&format!("{other:?}")),
    }
}

/// A crate row's pricing refusal (the crate post on New Bill).
pub(crate) fn crate_pricing(shop: &ConfirmationFixture, error: &ConfirmationError) -> String {
    match error {
        ConfirmationError::InvalidAmount => PIECES.to_owned(),
        other => bill(shop, *other),
    }
}

/// A bill's refusal; one for a quantity that splits a piece names its product (DEC-044).
pub(crate) fn bill(shop: &ConfirmationFixture, error: ConfirmationError) -> String {
    shop.quantity_refusal(error)
        .unwrap_or_else(|| user_message(&format!("{error:?}")))
}

/// A purchase order's refusal in its own words, as [`bill`] for a quantity that splits a piece.
pub(crate) fn purchase(shop: &ConfirmationFixture, error: PurchaseError) -> String {
    let split = match error {
        PurchaseError::Quantity(error) => shop.quantity_refusal(error),
        _ => None,
    };
    split.unwrap_or_else(|| error.to_string())
}

/// SQL and REST refusals carry the authority's reason text (`invalid_terms: whole packs`).
fn reason(text: &str) -> Option<&'static str> {
    let text = text.to_ascii_lowercase();
    Some(if text.contains("enter loose pieces (0 if none)") {
        ENTER_LOOSE
    } else if text.contains("loose pieces must be a whole number") {
        INVALID_LOOSE
    } else if text.contains("whole packs") {
        PIECES
    } else if text.contains("invalid receipt") {
        RECEIVE
    } else if text.contains("pcs/packet can only change") {
        alm_core::confirmation::PACKET_QUANTITY_WITH_STOCK
    } else if text.contains("pcs/packet must be a whole number") {
        alm_core::confirmation::PACKET_QUANTITY_INVALID
    } else if text.contains("enter a rate for the piece line") {
        alm_core::confirmation::PIECE_RATE_REQUIRED
    } else if text.contains("mrp must be an amount") {
        alm_core::confirmation::MRP_INVALID
    } else if text.contains("walk-in bill: enter the full")
        // An authority from before DEC-040 words it as a cash bill.
        || text.contains("walk-in cash bill")
    {
        alm_core::confirmation::WALK_IN_PAID_IN_FULL
    } else if text.contains("paid in cash or online") {
        alm_core::confirmation::WALK_IN_CASH_OR_ONLINE
    } else if text.contains("payment mode") {
        PAYMENT_MODE
    } else if text.contains("holds items only") {
        alm_core::confirmation::WALK_IN_ITEMS_ONLY
    } else if text.contains("customer") {
        "Pick a customer"
    } else if text.contains("order date") {
        "Pick the order date"
    } else if text.contains("date") {
        NO_BILL_DATE
    } else if text.contains("stale") {
        "Prices, stock or the bill changed since this was reviewed — review it again."
    } else if text.contains("posted") {
        "This bill is already posted."
    } else {
        return None;
    })
}

/// The sentences that name a customer (Delete's balance, L7273-7276; a second customer of the
/// name, L7297) or a product (DEC-044): as written, whatever the name holds, and before any rule
/// on a word such as "customer" or "date".
fn named_sentence(text: &str) -> Option<String> {
    let rest = text
        .split_once("invalid_terms: ")
        .map_or(text, |(_, rest)| rest)
        .trim();
    (rest.ends_with("— settle it first (Receive Payment or a bill), then delete")
        || rest.ends_with("already exists — add a surname or area to tell them apart")
        || rest.ends_with("would split a piece. Enter one that comes to whole pieces.")
        || (rest.starts_with("Pieces of ") && rest.ends_with(" must be a whole number."))
        // What a server says of a backup it did not take names bills, items and customers.
        || rest.ends_with(alm_core::confirmation::filled::NOTHING_CHANGED))
    .then(|| rest.to_owned())
}

/// The authority's own sentence for a person (`invalid_terms: Enter supplier`); a lower-case
/// token ("line") is not one.
fn authority_sentence(text: &str) -> Option<String> {
    let rest = text.split_once("invalid_terms: ")?.1.trim();
    (rest.contains(' ')
        && rest.starts_with(|c: char| c.is_ascii_uppercase())
        && !rest.contains(['{', '}']))
    .then(|| rest.to_owned())
}

/// The on-screen words for a refusal given its debug text.
pub(crate) fn user_message(debug: &str) -> String {
    let mut found = None;
    let mut word = String::new();
    let mut quoted: Option<String> = None;
    let mut escaped = false;
    for ch in debug.chars().chain(std::iter::once(' ')) {
        if let Some(text) = quoted.as_mut() {
            if escaped {
                escaped = false;
                text.push(ch);
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                let text = quoted.take().unwrap_or_default();
                // An authority code with its bare token ("ALM05 invalid_terms") is no words.
                let code = text.starts_with("ALM") && text.split_whitespace().count() == 2;
                if let Some(sentence) = named_sentence(&text) {
                    found = Some(sentence);
                } else if let Some(message) = wording(&text).or_else(|| reason(&text)) {
                    found = Some(message.to_owned());
                } else if let Some(sentence) = authority_sentence(&text) {
                    found = Some(sentence);
                } else if text.contains(' ') && !text.contains(['{', '}', ':']) && !code {
                    found = Some(text);
                }
            } else {
                text.push(ch);
            }
            continue;
        }
        if ch == '"' {
            quoted = Some(String::new());
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
            continue;
        }
        if let Some(message) = wording(&word) {
            found = Some(message.to_owned());
        }
        word.clear();
    }
    found.unwrap_or_else(|| FALLBACK.to_owned())
}

#[cfg(test)]
mod tests;
