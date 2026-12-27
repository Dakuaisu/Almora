//! The order as the picture `waPO` sends (L6806: `poOrderHTML` through `htmlToPNG` at 760),
//! drawn as the bill's picture is and with the words of the order's page.
use crate::confirmation::bill_image::{BillImage, FontStyle, TextAlign};
use crate::confirmation::estimate::display_date;
use crate::confirmation::image_handoff::{format_amount, group_indian_digits};
use crate::confirmation::painter::{
    BLUE, CONTENT, Cell, INK, LEFT, Measure, Painter, RIGHT, RULE, TOP, baseline, line_height, run,
};

use super::supplier_html::{SupplierDocument, purchase_order_number};

/// `.pot td, .pot th`: above and below, then beside.
const PAD: (f32, f32) = (7.0, 9.0);
const CLOSING: u32 = 0x333333;

pub(super) fn order_picture(order: &SupplierDocument<'_>, measure: Measure<'_>) -> BillImage {
    use FontStyle::{Bold, Regular};
    use TextAlign::{Center, Left, Right};
    let shop = order.business;
    let mut p = Painter::new(measure);

    // The shop on the left; PURCHASE ORDER, its number and date on the right; a 3px rule.
    let title = p.title(TOP, "PURCHASE ORDER", 18);
    let mut ry = TOP + line_height(18) + 8.0;
    for runs in [
        vec![run(purchase_order_number(order.number), 13, Bold, INK)],
        vec![
            run("Date:", 13, Bold, INK),
            run(format!(" {}", display_date(order.date)), 13, Regular, INK),
        ],
    ] {
        p.aligned((LEFT, RIGHT), ry + baseline(13), Right, &runs);
        ry += line_height(13);
    }
    // A long name wraps before it reaches the title.
    let room = CONTENT - title - 12.0;
    let mut y = p.paragraph((LEFT, TOP), shop.name, room, (24, Bold, BLUE));
    // DEC-038: a shop detail that is not set leaves no empty line.
    if !shop.address.is_empty() {
        y = p.paragraph((LEFT, y + 4.0), shop.address, 340.0, (12, Regular, INK));
    }
    if !shop.mobile.is_empty() {
        let mobile = format!("Mob: {}", shop.mobile);
        y = p.paragraph((LEFT, y), &mobile, 340.0, (12, Bold, INK));
    }
    y = y.max(ry) + 12.0;
    p.fill((LEFT, y, CONTENT, 3.0), RULE);
    y += 3.0 + 13.0;

    let to = [run("To: ", 14, Regular, INK)];
    let x = LEFT + p.width(&to);
    p.runs(LEFT, y + baseline(14), &to);
    y = p.paragraph((x, y), order.supplier_name, RIGHT - x, (14, Bold, INK)) + 13.0;

    let cell = |text: String, style, align| Cell::text(text, 14, style, align);
    let none = || "—".to_owned();
    let mut total = 0;
    let mut rows = vec![vec![
        cell("#".into(), Bold, Center),
        cell("Item".into(), Bold, Left),
        cell("Pack".into(), Bold, Right),
        cell("MRP".into(), Bold, Right),
        cell("Qty (cases)".into(), Bold, Right),
    ]];
    for (index, line) in order.rows.iter().enumerate() {
        let ordered = u64::from(line.ordered.get());
        total += ordered;
        let mrp = (line.mrp).map_or_else(none, |mrp| format!("₹{}", format_amount(mrp)));
        rows.push(vec![
            cell((index + 1).to_string(), Regular, Center),
            cell(line.item.to_owned(), Regular, Left),
            cell(line.pack.clone().unwrap_or_else(none), Regular, Right),
            cell(mrp, Regular, Right),
            cell(group_indian_digits(ordered), Bold, Right),
        ]);
    }
    let total = format!("{} cases", group_indian_digits(total));
    rows.push(vec![
        cell("Total".into(), Bold, Right).over(4),
        cell(total, Bold, Right),
    ]);
    let columns = p.columns(rows.iter().map(|cells| (cells.as_slice(), 2.0 * PAD.1)));
    for (index, cells) in rows.iter().enumerate() {
        let band = index == 0 || index == rows.len() - 1;
        y += p.row(&columns, y, cells, PAD, band);
    }

    let mut closing = "Kindly supply the above items at the earliest.".to_owned();
    if !order.note.is_empty() {
        closing += &format!(" Note: {}", order.note);
    }
    y = p.paragraph((LEFT, y + 10.0), &closing, CONTENT, (12, Regular, CLOSING));
    y = p.signature(y + 26.0, shop.name, "Authorised Signatory");
    p.finish(y)
}
