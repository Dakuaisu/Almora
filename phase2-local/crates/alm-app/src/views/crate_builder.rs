//! "Build a Crate" / "Edit Crate" over New Bill and Edit Bill, and "New Crate" / "Edit Crate" over
//! Crates (HTML `openCrateBuilder` L10115-10352).
use std::fmt::Write as _;

use crate::bill_entry::crate_builder::{BuilderView, CrateBuilder, Template};
use crate::gst_print::{esc, fmt_rupees};

use super::widgets::search_popup;

/// The screen's own command for the dialog's buttons, and the one that closes it.
fn commands(builder: &CrateBuilder) -> (&'static str, &'static str) {
    if builder.template.is_some() {
        ("crate_submit", "crate_close")
    } else if builder.edit {
        ("sale_edit_crate_builder", "sale_edit_crate_close")
    } else {
        ("bill_crate_builder", "bill_crate_builder_close")
    }
}

/// The dialog's body alone (`#crate-builder`), for the live suggestion and a loaded template. As
/// the HTML's boxes stand in no form, Enter does nothing.
pub fn crate_builder_body(view: &BuilderView<'_>) -> String {
    let b = view.builder;
    let (submit, close) = commands(b);
    let mut html = format!(
        r#"<div id="crate-builder"><form data-action="{submit}" data-payload="terms" data-live="bill_crate_live" data-target="crate-builder"><button type="submit" disabled hidden aria-hidden="true" tabindex="-1"></button>"#
    );
    if !view.templates.is_empty() {
        html += r#"<div class="field"><label for="crate-template">Saved Templates</label><select id="crate-template" class="inp" name="template"><option value="">— Load a saved crate —</option>"#;
        for (id, name) in view.templates {
            let _ = write!(html, r#"<option value="{id}">{}</option>"#, esc(name));
        }
        html += "</select></div>";
    }
    let _ = write!(
        html,
        r#"<div class="field"><label for="crate-name">Crate Name</label><input id="crate-name" class="inp" name="name" value="{}" autocomplete="off"></div><div class="sectit">Contents</div>"#,
        esc(&b.name)
    );
    for (i, row) in b.rows.iter().enumerate() {
        let list = format!("crate-build-list-{i}");
        let subject = format!("Crate item {}", i + 1);
        let _ = write!(
            html,
            r#"<div style="display:grid;grid-template-columns:2fr .95fr .7fr auto;gap:7px;margin-bottom:6px;align-items:center"><div class="autobox"><input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="{list}" id="crate-build-item-{i}" name="product_q_{i}" data-search="bill_crate_item_search" autocomplete="off" placeholder="Item…" aria-label="{subject}" value="{}"><input type="hidden" name="product_{i}" value="{}">{}</div><select id="crate-build-unit-{i}" class="inp" name="unit_{i}" aria-label="Unit for crate item {n}" style="padding:9px 4px">"#,
            esc(&row.item),
            esc(&row.product),
            search_popup(&list, &subject),
            n = i + 1
        );
        for (value, label) in [("Piece", "Piece"), ("Case", "Case")] {
            let selected = if row.unit == value { " selected" } else { "" };
            let _ = write!(
                html,
                r#"<option value="{value}"{selected}>{label}</option>"#
            );
        }
        let _ = write!(
            html,
            r#"</select><input id="crate-build-qty-{i}" class="inp num" name="qty_{i}" inputmode="numeric" value="{}" aria-label="Quantity for crate item {n}"><button class="x" type="submit" name="intent" value="remove:{i}" aria-label="Remove crate item {n}" formnovalidate>×</button></div>"#,
            esc(&row.qty),
            n = i + 1
        );
    }
    // A saved crate is a template already.
    let (reusable, save) = if b.template.is_some() {
        (String::new(), "Save Crate")
    } else {
        (
            format!(
                r#"<label style="display:flex;gap:7px;align-items:center;margin-top:12px;font-weight:500;color:var(--txt)"><input type="checkbox" name="save_template" value="1"{}> Save as a reusable crate template</label>"#,
                if b.save_template { " checked" } else { "" }
            ),
            "Add to Bill",
        )
    };
    let _ = write!(
        html,
        r#"<button class="btn sm" type="submit" name="intent" value="add" style="margin-top:6px">＋ Add Item</button><div style="margin-top:12px"><label for="crate-price">Crate Price ₹ (per crate)</label><input id="crate-price" class="inp num" name="price" inputmode="decimal" value="{}" placeholder="0"><div class="help">Suggested price (sum of contents): ₹{}</div><div class="help">Pieces sell near MRP, Cases at your sell rate. Edit the price if you give a deal.</div></div>{reusable}<div class="row" style="justify-content:flex-end;gap:10px;margin-top:12px"><button class="btn" type="button" data-drop data-action="{close}">Cancel</button><button class="btn primary" data-once type="submit" name="intent" value="save">{save}</button></div></form></div>"#,
        esc(&b.price),
        fmt_rupees(view.suggested),
    );
    html
}

pub fn crate_builder(view: &BuilderView<'_>) -> String {
    let builder = view.builder;
    let title = match builder.template {
        Some(Template::New) => "New Crate",
        None if builder.row.is_none() => "Build a Crate",
        Some(Template::Saved(_)) | None => "Edit Crate",
    };
    super::guarded_modal(
        "📦",
        title,
        commands(builder).1,
        true,
        &crate_builder_body(view),
        "crate_builder",
    )
}
