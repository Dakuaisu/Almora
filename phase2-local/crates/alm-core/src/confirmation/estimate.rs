use std::time::Duration;

use super::{BalanceMode, BillPreview, ConfirmationError, ConfirmationFixture, DraftId, Role};
use crate::{BillDate, ProductId};

/// Inputs to the synthetic, read-only estimate actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EstimateRequest<'a> {
    pub role: Role,
    pub draft_id: DraftId,
    pub balance_mode: BalanceMode,
    pub display: EstimateDisplay<'a>,
}

/// Explicit synthetic display context, not persisted product metadata.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EstimateDisplay<'a> {
    pub today: BillDate,
    pub lines: &'a [EstimateLineDisplay<'a>],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EstimateLineDisplay<'a> {
    pub product: ProductId,
    pub label: &'a str,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EstimateError {
    Preview(ConfirmationError),
    InvalidLineDisplay,
}

/// Describes the legacy print trigger without running it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrintIntent {
    OnLoad,
    AfterLoad(Duration),
}

/// Serialized content and intent handed to an inert caller-supplied sink.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PopupDocument {
    pub target: &'static str,
    pub intent: PrintIntent,
    pub html: String,
}

impl ConfirmationFixture {
    pub fn print_estimate_with_business(
        &self,
        request: EstimateRequest<'_>,
        profile: &crate::synthetic_read_model::BusinessProfile,
        sink: &mut impl FnMut(PopupDocument),
    ) -> Result<(), EstimateError> {
        self.emit_estimate(request, (PrintIntent::OnLoad, Some(profile)), sink)
    }
    /// Captures an estimate for the legacy Print action, without opening a window.
    ///
    /// # Errors
    /// Rejects invalid display data or a preview error without invoking the sink.
    pub fn print_estimate(
        &self,
        request: EstimateRequest<'_>,
        sink: &mut impl FnMut(PopupDocument),
    ) -> Result<(), EstimateError> {
        self.emit_estimate(request, (PrintIntent::OnLoad, None), sink)
    }

    /// Captures an estimate for Save as PDF, without creating a file or opening a window.
    ///
    /// # Errors
    /// Rejects invalid display data or a preview error without invoking the sink.
    pub fn save_estimate_as_pdf(
        &self,
        request: EstimateRequest<'_>,
        sink: &mut impl FnMut(PopupDocument),
    ) -> Result<(), EstimateError> {
        self.emit_estimate(
            request,
            (PrintIntent::AfterLoad(Duration::from_millis(350)), None),
            sink,
        )
    }

    fn emit_estimate(
        &self,
        request: EstimateRequest<'_>,
        output: (
            PrintIntent,
            Option<&crate::synthetic_read_model::BusinessProfile>,
        ),
        sink: &mut impl FnMut(PopupDocument),
    ) -> Result<(), EstimateError> {
        let (intent, profile) = output;
        crate::permissions::require(request.role, crate::permissions::Capability::PrintEstimate)
            .map_err(|_| EstimateError::Preview(ConfirmationError::AccessDenied))?;
        let preview = self.preview_estimate(request)?;
        let target = match intent {
            PrintIntent::OnLoad => "_print",
            PrintIntent::AfterLoad(_) => "_pdf",
        };
        sink(PopupDocument {
            target,
            intent,
            html: estimate_html(&preview, request.display, profile),
        });
        Ok(())
    }

    pub(super) fn preview_estimate(
        &self,
        request: EstimateRequest<'_>,
    ) -> Result<BillPreview, EstimateError> {
        let preview = self
            .bill_preview(request.role, request.draft_id, request.balance_mode)
            .map_err(EstimateError::Preview)?;
        if preview.lines.len() != request.display.lines.len()
            || preview
                .lines
                .iter()
                .zip(request.display.lines)
                .any(|(line, display)| {
                    line.product != display.product || display.label.trim().is_empty()
                })
        {
            return Err(EstimateError::InvalidLineDisplay);
        }
        Ok(preview)
    }
}

pub(super) fn estimate_document<'a>(
    preview: &'a BillPreview,
    display: EstimateDisplay<'a>,
) -> EstimateDocument<'a> {
    let lines = preview
        .lines
        .iter()
        .zip(display.lines)
        .map(|(line, label)| EstimateRow {
            label: std::borrow::Cow::Borrowed(label.label),
            quantity: line.quantity.get(),
            price: line.price,
            amount: line.amount,
            piece: line.piece,
        })
        .collect();
    EstimateDocument {
        invoice: preview.invoice,
        date: preview.date,
        customer: &preview.customer,
        lines,
        items_quantity: preview.items_quantity,
        items_total: preview.items_total,
        loading: preview.loading,
        total: preview.total,
        paid: preview.paid,
        cancelled: preview.cancelled,
        balance_mode: preview.balance_mode,
        balance: preview.balance,
        previous_balance: preview.previous_balance,
        today: display.today,
        note: &preview.note,
    }
}

pub(super) fn estimate_html(
    preview: &BillPreview,
    display: EstimateDisplay<'_>,
    profile: Option<&crate::synthetic_read_model::BusinessProfile>,
) -> String {
    render_estimate(&estimate_document(preview, display), profile, None)
}

pub use super::estimate_view::{EstimateDocument, EstimateRow};

/// The estimate as a print document (`printInvoice`, L4436-4443): `invoiceHTML(s)` with the
/// shop's details from `profile` and the customer's and the lines' from `details` (DEC-038:
/// what is not held is left out).
pub(crate) fn render_estimate(
    preview: &EstimateDocument<'_>,
    profile: Option<&crate::synthetic_read_model::BusinessProfile>,
    details: Option<&super::BillImageDetails>,
) -> String {
    let [business, tagline, address, mobile] = profile.map_or(
        [""; 4],
        crate::synthetic_read_model::BusinessProfile::header,
    );
    let party = super::bill_image::BillImageParty {
        business,
        tagline,
        address,
        mobile,
        profile,
        customer_mobile: details.map_or("", |d| d.customer_mobile.as_str()),
        customer_address: details.map_or("", |d| d.customer_address.as_str()),
        lines: details.map_or(&[], |d| d.lines.as_slice()),
    };
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Estimate-{}-{}</title><style>.num{{text-align:center}}table{{border-collapse:collapse}}@page{{margin:0}}body{{padding:10mm}}</style></head><body style=\"margin:0\">{}</body></html>",
        preview.invoice,
        escape_text(preview.customer),
        super::invoice_html::invoice_html(
            preview,
            &party,
            details.and_then(|d| d.loading_rate),
            false
        )
    )
}

pub(super) fn display_date(date: BillDate) -> String {
    date.display()
}

pub(super) fn escape_text(value: &str) -> String {
    let mut escaped = String::new();
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            '\0' => escaped.push('\u{fffd}'),
            other => escaped.push(other),
        }
    }
    escaped
}
