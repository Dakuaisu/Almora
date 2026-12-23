use super::{BalanceMode, PreviousBalance};
use crate::{BillDate, Money};

pub struct EstimateRow<'a> {
    pub label: std::borrow::Cow<'a, str>,
    pub quantity: u32,
    pub price: Money,
    pub amount: Money,
    /// A Piece line (DEC-039): the quantity counts pieces (`fmtN(li.qty) + "pc"`).
    pub piece: bool,
}

impl EstimateRow<'_> {
    /// The quantity as the bill shows it: pieces carry `pc`.
    pub fn quantity_text(&self) -> String {
        if self.piece {
            format!("{}pc", self.quantity)
        } else {
            self.quantity.to_string()
        }
    }
}

pub struct EstimateDocument<'a> {
    pub invoice: u64,
    pub date: BillDate,
    pub customer: &'a str,
    pub lines: Vec<EstimateRow<'a>>,
    pub items_quantity: u32,
    pub items_total: Money,
    pub loading: Money,
    pub total: Money,
    pub paid: Money,
    pub cancelled: bool,
    pub balance_mode: BalanceMode,
    pub balance: Money,
    pub previous_balance: Option<PreviousBalance>,
    pub today: BillDate,
}
