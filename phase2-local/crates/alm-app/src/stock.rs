use crate::ipc::State;
use alm_core::ProductId;

use crate::{AppState, ipc::IpcId, refusal, with};

#[derive(serde::Deserialize)]
pub struct Filter {
    q: String,
    #[serde(default)]
    low: String,
}

#[tauri::command(async)]
pub fn stock_filter(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    with(&state, "stock", |trial| {
        trial.require(alm_core::permissions::Capability::Stock)?;
        trial.stock.query = terms.q;
        if terms.low == "toggle" {
            trial.stock.low_only = !trial.stock.low_only;
        }
        Ok(())
    })
}

/// The search as it is typed: the list alone, still low or out only when that is on.
#[tauri::command(async)]
pub fn stock_filter_live(state: State<'_, AppState>, terms: Filter) -> Result<String, String> {
    crate::with_html(&state, |trial| {
        let role = trial.require(alm_core::permissions::Capability::Stock)?;
        trial.stock.query = terms.q;
        let rows = trial.screen_rows(trial.held_stored());
        let counts = trial.posted.stock_counts(role).map_err(refusal)?;
        crate::views::stock_list(rows, &trial.posted, role, &trial.stock, &counts).map_err(refusal)
    })
}

#[derive(serde::Deserialize)]
pub struct Count {
    pub product: String,
    pub on_hand: String,
    pub on_hand_pieces: String,
    pub pack: String,
    pub counted: String,
    #[serde(default)]
    pub loose: String,
    #[serde(default)]
    pub fridge: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub note: String,
}

impl crate::Trial {
    /// The Stock "physical count" form: sent with the on-hand quantity it showed. Stock and
    /// the counted figure may be below zero, as the HTML's (DEC-041).
    pub(crate) fn stock_count(&mut self, count: &Count) -> Result<(), String> {
        self.require(alm_core::permissions::Capability::CountStock)?;
        let whole = |text: &str| text.trim().parse::<u32>();
        let signed = |text: &str| text.trim().parse::<i64>();
        let product = count
            .product
            .parse::<u64>()
            .map_err(|_| "Unknown product.".to_owned())?;
        let on_hand = signed(&count.on_hand).map_err(|_| "Unknown stock.".to_owned())?;
        let unknown = |_| "Unknown stock.".to_owned();
        let on_hand_pieces = (!count.on_hand_pieces.trim().is_empty())
            .then(|| signed(&count.on_hand_pieces))
            .transpose()
            .map_err(unknown)?;
        let pack = (!count.pack.trim().is_empty())
            .then(|| whole(&count.pack))
            .transpose()
            .map_err(unknown)?;
        self.refresh()?;
        let role = self.require(alm_core::permissions::Capability::CountStock)?;
        let current = self
            .posted
            .open_physical_count(role, ProductId::new(product))
            .map_err(refusal)?;
        let stale = on_hand_pieces.is_some_and(|n| n != current.on_hand_pieces)
            || pack.is_some_and(|n| n != current.pack)
            || (on_hand_pieces.is_none() && pack.is_none() && current.on_hand != on_hand);
        let shown_pack = pack.unwrap_or(current.pack);
        let early_error = |message: &str| {
            if stale {
                crate::device::refused(&alm_sync::AuthorityError::StaleReview)
            } else {
                message.to_owned()
            }
        };
        if count.counted.trim().is_empty() {
            return Err(early_error("Enter the counted quantity"));
        }
        let counted = signed(&count.counted)
            .map_err(|_| early_error("Enter the actual count in whole packets."))?;
        let loose = match count.loose.trim() {
            "" => None,
            text => {
                if !text.bytes().all(|byte| byte.is_ascii_digit()) {
                    return Err(early_error(crate::refusals::INVALID_LOOSE));
                }
                Some(whole(text).map_err(|_| early_error(crate::refusals::INVALID_LOOSE))?)
            }
        };
        if shown_pack > 1 && counted != on_hand && loose.is_none() {
            return Err(early_error(crate::refusals::ENTER_LOOSE));
        }
        let fridge = if count.fridge.trim().is_empty() {
            None
        } else {
            Some(
                whole(&count.fridge)
                    .map_err(|_| early_error("Fridge count must be whole packets."))?,
            )
        };
        let reason = (!count.reason.is_empty()).then(|| count.reason.clone());
        let note = (!count.note.trim().is_empty()).then(|| count.note.trim().to_owned());
        let date = self.today()?;
        let intent = alm_sync::Intent::CountStock {
            product,
            counted,
            fridge,
            date,
            reason,
            note,
            on_hand,
            loose,
            on_hand_pieces,
            pack,
        };
        // The stock may have moved by this very count, saved by the first press.
        if stale && !self.unanswered(&intent)? {
            return Err(early_error(""));
        }
        self.send(&intent)?;
        self.stock.adjust = None;
        self.message = "Stock adjusted ✓".into();
        Ok(())
    }
}

#[tauri::command(async)]
pub fn stock_count(state: State<'_, AppState>, terms: Count) -> Result<String, String> {
    with(&state, "stock", |trial| trial.stock_count(&terms))
}

#[tauri::command(async)]
pub fn stock_adjust(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = ProductId::new(id.value());
    with(&state, "stock", |trial| {
        let role = trial.require(alm_core::permissions::Capability::CountStock)?;
        trial
            .posted
            .open_physical_count(role, id)
            .map_err(refusal)?;
        trial.stock.adjust = Some(id);
        Ok(())
    })
}

#[tauri::command(async)]
pub fn stock_adjust_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "stock", |trial| {
        trial.stock.adjust = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn stock_lots_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "stock", |trial| {
        trial.stock.lots = None;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn stock_lots(state: State<'_, AppState>, id: IpcId) -> Result<String, String> {
    let id = ProductId::new(id.value());
    with(&state, "stock", |trial| {
        let role = trial.require(alm_core::permissions::Capability::StockLots)?;
        trial.posted.open_stock_lots(role, id).map_err(refusal)?;
        trial.stock.lots = Some(id);
        Ok(())
    })
}

/// "🧾 Adjust Log" (HTML `showAdjustLog`): the Owner's count history.
#[tauri::command(async)]
pub fn stock_log(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "stock", |trial| {
        trial.require(alm_core::permissions::Capability::StockLots)?;
        trial.stock.log = true;
        Ok(())
    })
}

#[tauri::command(async)]
pub fn stock_log_close(state: State<'_, AppState>) -> Result<String, String> {
    with(&state, "stock", |trial| {
        trial.stock.log = false;
        Ok(())
    })
}
