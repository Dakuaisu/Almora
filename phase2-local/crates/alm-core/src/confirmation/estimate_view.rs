use super::{BalanceMode, PreviousBalance};
use crate::{BillDate, Money, Quantity};

pub struct EstimateRow<'a> {
    pub label: std::borrow::Cow<'a, str>,
    pub quantity: Quantity,
    pub price: Money,
    pub amount: Money,
    /// A Piece line (DEC-039): the quantity counts pieces (`fmtN(li.qty) + "pc"`).
    pub piece: bool,
}

impl EstimateRow<'_> {
    /// The quantity as entered (DEC-044), where `fmtN` would round it; pieces carry `pc`.
    pub fn quantity_text(&self) -> String {
        let shown = self.quantity.grouped();
        if self.piece {
            format!("{shown}pc")
        } else {
            shown
        }
    }
}

pub struct EstimateDocument<'a> {
    pub invoice: u64,
    pub date: BillDate,
    pub customer: &'a str,
    pub lines: Vec<EstimateRow<'a>>,
    pub items_quantity: Quantity,
    pub items_total: Money,
    pub loading: Money,
    pub total: Money,
    pub paid: Money,
    pub cancelled: bool,
    pub balance_mode: BalanceMode,
    pub balance: Money,
    pub previous_balance: Option<PreviousBalance>,
    pub today: BillDate,
    /// "Note (optional)" (L4314); blank without one.
    pub note: &'a str,
}
