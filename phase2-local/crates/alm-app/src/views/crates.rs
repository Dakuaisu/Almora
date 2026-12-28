//! Crates: ALM_Business_Manager.html L7953–8044 (VIEWS.crates) and the template builder
//! (openCrateBuilder, template mode, inline). Contents text and today's value come from
//! `crate_template_list`; components from `crate_component_from_text`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, CrateTemplateError};

use super::widgets::search_popup;
use super::{denied, money_r};
use crate::gst_print::esc;

#[derive(Clone, Debug, Default)]
pub struct CrateForm {
    pub id: Option<u64>,
    pub name: String,
    pub price: String,
    /// (product ID, quantity, unit) as typed.
    pub rows: Vec<(String, String, String)>,
}

pub fn crates_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    form: Option<&CrateForm>,
    products: &[alm_core::projection::ProjectedProductTerms],
) -> Result<String, CrateTemplateError> {
    let rows = match fixture.crate_template_list(role) {
        Ok(rows) => rows,
        Err(CrateTemplateError::AccessDenied) => return Ok(denied("Crates")),
        Err(error) => return Err(error),
    };
    let mut html = String::from(if role == Role::Owner {
        r#"<div class="help" style="margin-bottom:12px">Build once, bill fast: in New Bill press ‘Add Crate’ and load a template. A crate sells as ONE line at its price; stock still reduces item-by-item, and profit is costed from the contents.</div>"#
    } else {
        r#"<div class="help" style="margin-bottom:12px">Build once, bill fast: in New Bill press ‘Add Crate’ and load a template. A crate sells as ONE line at its price; stock still reduces item-by-item.</div>"#
    });
    if let Some(form) = form {
        html += &builder(fixture, role, form, products);
    }
    html += r#"<div class="tbl-wrap" style="max-height:60vh"><table><thead><tr><th>Name</th><th>Contents</th><th class="num">Items</th><th class="num">Price ₹</th><th class="num">Contents value</th><th class="num">Actions</th></tr></thead><tbody>"#;
    if rows.is_empty() {
        html += r#"<tr><td colspan="6"><div class="empty">📦<br>No crate templates yet</div></td></tr>"#;
    }
    for row in rows {
        let id = row.id.value();
        // DEC-034: deleting a template stays the Owner's.
        let delete = if role == Role::Owner {
            format!(
                r#" <details style="display:inline-block"><summary class="btn sm danger">✕</summary><button class="btn sm danger" data-once data-action="crate_delete" data-id="{id}">Delete template</button></details>"#
            )
        } else {
            String::new()
        };
        let _ = write!(
            html,
            r#"<tr><td><b>{}</b></td><td class="muted">{}</td><td class="num">{}</td><td class="num">{}</td><td class="num" title="Sum of contents at today's rates">{}</td><td class="num"><button class="btn sm" data-action="crate_edit" data-id="{id}">✎ Edit</button>{delete}</td></tr>"#,
            esc(&row.template.name),
            esc(&row.contents),
            row.template.components.len(),
            money_r(row.template.price),
            row.value.map_or_else(|_| "—".to_owned(), money_r),
        );
    }
    Ok(html + "</tbody></table></div>")
}

/// The component picker lists every product in the catalog, as the HTML's autocomplete over
/// `DB.products` does (a product added on Products can be a component at once).
fn builder(
    fixture: &ConfirmationFixture,
    role: Role,
    form: &CrateForm,
    listed: &[alm_core::projection::ProjectedProductTerms],
) -> String {
    // A Manager picks from its products' names (DEC-034); the Owner's list carries costs.
    let products: Vec<(String, String)> = match role {
        Role::Owner => fixture
            .product_list(role, "", None)
            .map(|list| {
                list.rows
                    .into_iter()
                    .map(|row| (row.product.value().to_string(), row.item))
                    .collect()
            })
            .unwrap_or_default(),
        Role::Manager => listed
            .iter()
            .map(|p| (p.id.to_string(), p.item.clone()))
            .collect(),
    };
    let mut html = format!(
        r#"<div class="card" style="margin-bottom:14px" data-busy><h3>📦 Crate template</h3><form data-action="crate_submit" data-payload="terms"><div class="f2"><div><label>Crate name <input class="inp" name="name" value="{}"></label></div><div><label>Crate price ₹ <input class="inp num" name="price" inputmode="decimal" value="{}"></label></div></div>"#,
        esc(&form.name),
        esc(&form.price)
    );
    for (i, (product, qty, unit)) in form.rows.iter().enumerate() {
        let item_name = products
            .iter()
            .find(|(id, _)| id == product)
            .map_or("", |(_, name)| name.as_str());
        let list_id = format!("crate-item-list-{i}");
        let subject = format!("Component {}", i + 1);
        let _ = write!(
            html,
            r#"<div class="row" style="gap:8px;margin-top:6px"><div class="autobox" style="flex:1"><input class="inp" role="combobox" aria-autocomplete="list" aria-expanded="false" aria-controls="{list_id}" id="crate-item-{i}" name="product_q_{i}" data-search="crate_item_search" autocomplete="off" placeholder="Item…" aria-label="{subject}" value="{}"><input type="hidden" name="product_{i}" value="{}">{}</div><input class="inp num" name="qty_{i}" inputmode="numeric" aria-label="Component quantity {n}" value="{}" style="width:80px"><select class="inp" name="unit_{i}" aria-label="Component unit {n}">"#,
            esc(item_name),
            esc(product),
            search_popup(&list_id, &subject),
            esc(qty),
            n = i + 1
        );
        for option in ["Case", "Piece"] {
            let selected = if option == unit { " selected" } else { "" };
            let _ = write!(html, r#"<option{selected}>{option}</option>"#);
        }
        html += "</select></div>";
    }
    html + r#"<div class="row" style="justify-content:flex-end;margin-top:10px"><button class="btn" type="submit" name="intent" value="add">＋ Component</button><button class="btn" type="button" data-action="crate_close">Cancel</button><button class="btn primary" data-once type="submit" name="intent" value="save">Save crate</button></div></form></div>"#
}
