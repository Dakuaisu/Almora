//! New Bill's blank item rows (ALM_Business_Manager.html L3553-3592, L3602-3609, L3644-3648): a
//! fresh bill has one, "＋ Add Item" adds one, a picked item or a crate takes the place of one.
//! They are no part of the draft, so a saved bill has none.
use alm_core::{ProductId, Quantity};

use super::{Line, quantity};
use crate::ipc::IpcId;
use crate::ipc::State;
use crate::{AppState, Trial, views, with};

/// A row without an item, and what is typed in it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct BlankRow {
    /// Never given to a second row, so what is typed in one cannot turn up in another.
    pub(crate) number: u64,
    pub(crate) item: String,
    /// The item picked while the quantity could not be read; blank otherwise.
    pub(crate) product: String,
    pub(crate) quantity: String,
    /// Drawn once more: the page keeps it only if something was typed in it meanwhile.
    pub(crate) leaving: bool,
}

impl BlankRow {
    fn typed(&self) -> bool {
        !self.item.trim().is_empty() || !self.quantity.trim().is_empty()
    }
}

#[derive(Default)]
pub(crate) struct BlankRows {
    rows: Vec<BlankRow>,
    last: u64,
    /// The row whose item box takes the focus on the next draw only.
    focus: Option<u64>,
}

impl BlankRows {
    pub(crate) fn rows(&self) -> &[BlankRow] {
        &self.rows
    }

    pub(crate) fn typed(&self) -> bool {
        self.rows.iter().any(BlankRow::typed)
    }

    pub(crate) fn take_focus(&mut self) -> Option<u64> {
        self.focus.take()
    }

    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.focus = None;
    }

    fn add(&mut self) -> u64 {
        self.last += 1;
        self.rows.push(BlankRow {
            number: self.last,
            ..BlankRow::default()
        });
        self.last
    }

    /// A bill without lines keeps a row to type in (`delRow`, L3646).
    pub(crate) fn at_least_one(&mut self) {
        if self.rows.iter().all(|row| row.leaving) {
            self.add();
        }
    }

    /// The bill was saved: the rows nothing was typed in go.
    pub(crate) fn let_go(&mut self) {
        for row in self.rows.iter_mut().filter(|row| !row.typed()) {
            row.leaving = true;
        }
    }

    /// A crate takes the place of an empty last row (`addCrateFlow`, L3605).
    pub(crate) fn give_place(&mut self) {
        if let Some(row) = self.rows.last_mut().filter(|row| !row.typed()) {
            row.leaving = true;
        }
    }

    pub(crate) fn drawn(&mut self) {
        self.rows.retain(|row| !row.leaving);
    }

    fn remove(&mut self, number: u64) {
        self.rows.retain(|row| row.number != number);
    }

    /// Keeps what is typed in a row, also in one let go while it was typed.
    fn keep(&mut self, line: &Line) -> Result<(), String> {
        let number = line.number().ok_or("Unknown line.")?;
        if number == 0 || number > self.last {
            return Err("Unknown line.".into());
        }
        let at = self.rows.partition_point(|row| row.number < number);
        if self.rows.get(at).is_none_or(|row| row.number != number) {
            self.rows.insert(at, BlankRow::default());
        }
        self.rows[at] = BlankRow {
            number,
            item: line.product_q.clone(),
            product: line.product.trim().to_owned(),
            quantity: line.quantity.clone(),
            leaving: false,
        };
        Ok(())
    }
}

impl Trial {
    /// "＋ Add Item": the lower button's row takes the focus (L3572-3588).
    pub(crate) fn bill_row_add(&mut self, focus: bool) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        self.bill_rows_fill()?;
        let number = self.bill_rows.add();
        self.bill_rows.focus = focus.then_some(number);
        Ok(())
    }

    pub(crate) fn bill_row_remove(&mut self, number: u64) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        self.bill_rows.remove(number);
        Ok(())
    }

    /// The picked item and a quantity of it that comes to whole pieces.
    fn whole_pick(&self, line: &Line) -> Result<(ProductId, Quantity), String> {
        let (product, quantity) = line.picked()?;
        self.check_line(alm_core::DraftLine::new(product, quantity))
            .map_err(|words| line.wrong_quantity(&words))?;
        Ok((product, quantity))
    }

    /// The picked item becomes a line of the bill in the row's place (`fillItem`).
    pub(crate) fn bill_row_pick(&mut self, line: &Line) -> Result<(), String> {
        let (product, quantity) = self.whole_pick(line)?;
        self.bill_add(product, quantity)?;
        if let Some(number) = line.number() {
            self.bill_rows.remove(number);
        }
        Ok(())
    }

    /// A row whose item was picked before its quantity could be read is a line once it can.
    pub(crate) fn bill_rows_fill(&mut self) -> Result<(), String> {
        let picked: Vec<Line> = self
            .bill_rows
            .rows
            .iter()
            .filter(|row| !row.product.is_empty())
            .map(Line::of)
            .collect();
        for line in &picked {
            self.bill_row_pick(line)?;
            self.bill_focus_line = None;
        }
        Ok(())
    }

    /// What is typed in a blank row, held for the next time the bill is drawn. The reply draws
    /// only the bill's tag, so the row is left alone.
    pub(crate) fn bill_row_typed(&mut self, line: &Line) -> Result<String, String> {
        self.require(alm_core::permissions::Capability::NewBill)?;
        self.bill_rows.keep(line)?;
        if !line.quantity.trim().is_empty() {
            quantity(&line.quantity).map_err(|message| line.wrong_quantity(&message))?;
            if !line.product.trim().is_empty() {
                self.whole_pick(line)?;
            }
        }
        let saved = self.current.as_ref().is_some_and(|(_, saved)| *saved);
        Ok(views::bill_status(saved).to_owned())
    }
}

#[tauri::command(async)]
pub fn bill_row_add(state: State<'_, AppState>, q: Option<String>) -> Result<String, String> {
    with(&state, "bill", |trial| {
        trial.bill_row_add(q.as_deref() == Some("focus"))
    })
}

#[tauri::command(async)]
pub fn bill_row_remove(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    with(&state, "bill", |trial| trial.bill_row_remove(id.value()))
}

#[tauri::command(async)]
pub fn bill_row_typed(state: State<'_, AppState>, line: Line) -> Result<String, String> {
    crate::with_html(&state, |trial| trial.bill_row_typed(&line))
}
