//! Crates: ALM_Business_Manager.html L7953–8044 (VIEWS.crates). Contents text and today's value
//! come from `crate_template_list`; the builder over it is `crate_builder.rs`.
use std::fmt::Write as _;

use alm_core::Role;
use alm_core::confirmation::{ConfirmationFixture, CrateTemplateError};

use super::{confirm_dialog, denied, money_r};
use crate::gst_print::esc;

/// `deleting`: the saved crate Delete is asking about.
pub fn crates_screen(
    fixture: &ConfirmationFixture,
    role: Role,
    deleting: Option<u64>,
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
    html += r#"<div class="tbl-wrap" style="max-height:60vh"><table><thead><tr><th>Name</th><th>Contents</th><th class="num">Items</th><th class="num">Price ₹</th><th class="num">Contents value</th><th class="num">Actions</th></tr></thead><tbody>"#;
    if rows.is_empty() {
        html += r#"<tr><td colspan="6"><div class="empty">📦<br>No crates yet — press New Crate above to build your first mixed crate</div></td></tr>"#;
    }
    for row in &rows {
        let id = row.id.value();
        // DEC-034: deleting a template stays the Owner's.
        let delete = if role == Role::Owner {
            format!(
                r#" <button class="btn sm danger" type="button" data-action="crate_delete_open" data-id="{id}" aria-label="Delete {}">✕</button>"#,
                esc(&row.template.name)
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
            row.value
                .as_ref()
                .map_or_else(|_| "—".to_owned(), |value| money_r(*value)),
        );
    }
    html += "</tbody></table></div>";
    if let Some(row) = rows.iter().find(|row| Some(row.id.value()) == deleting) {
        html += &confirm_dialog(
            &format!("Delete crate '{}'?", row.template.name),
            "Only removes the template — old bills that used it are not affected.",
            "crate_close",
            &format!(r#"data-action="crate_delete" data-id="{}""#, row.id.value()),
        );
    }
    Ok(html)
}
