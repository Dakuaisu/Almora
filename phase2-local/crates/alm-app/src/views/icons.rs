//! Stroke icons copied from ALM_Business_Manager.html L2035–2037 (ICONS) and L2140–2161 (navIcon).

pub fn nav(id: &str) -> String {
    let path = match id {
        "counter" => {
            r#"<path d="M2.4 5.6h11.2l-.9 8a1 1 0 0 1-1 .9H4.3a1 1 0 0 1-1-.9l-.9-8Z"/><path d="M5.6 7.4V4.3a2.4 2.4 0 0 1 4.8 0v3.1"/>"#
        }
        "dashboard" => {
            r#"<rect x="2" y="2" width="5.2" height="5.2" rx="1"/><rect x="8.8" y="2" width="5.2" height="5.2" rx="1"/><rect x="2" y="8.8" width="5.2" height="5.2" rx="1"/><rect x="8.8" y="8.8" width="5.2" height="5.2" rx="1"/>"#
        }
        "bill" => {
            r#"<path d="M4 1.8h5.2L12 4.5V14l-1.4-1-1.3 1-1.3-1-1.3 1L4 13.8V1.8z"/><path d="M6 6h4M6 8.6h4"/>"#
        }
        "review" => {
            r#"<rect x="3.2" y="2.4" width="9.6" height="11.6" rx="1.2"/><path d="M6 2.4v1.6h4V2.4"/><path d="M5.6 8.6l1.6 1.6 3.2-3.4"/>"#
        }
        "sales" => r#"<path d="M2 12.5l3.6-4 2.5 2.2 4.3-4.7"/><path d="M10 6h2.8v2.8"/>"#,
        "gstsales" => {
            r#"<path d="M4 1.8h6.2L12 3.6V14l-1.3-.9-1.3.9-1.3-.9-1.3.9-1.5-1V1.8z"/><path d="M6 5.6h4M6 8.2h4M6 10.6h2.4"/>"#
        }
        "purchases" => {
            r#"<path d="M8 1.8l5.5 2.8L8 7.4 2.5 4.6 8 1.8z"/><path d="M2.5 4.6v6.3L8 13.8l5.5-2.9V4.6"/><path d="M8 7.6v6"/>"#
        }
        "expenses" => {
            r#"<path d="M4 2h6.5a1 1 0 011 1v11l-2-1.2-1.7 1.2-1.7-1.2L4 14V2z"/><path d="M6 5.2h4M6 7.8h4"/>"#
        }
        "customers" => {
            r#"<circle cx="6" cy="6" r="2.2"/><path d="M2.4 13c0-2.1 1.7-3.3 3.6-3.3S9.6 10.9 9.6 13"/><path d="M10.6 6.3a2 2 0 010 3.4M11.4 13c0-1.6-.7-2.7-1.7-3.2"/>"#
        }
        "products" => {
            r#"<path d="M6.2 1.8h3.6v1.8l1 1.6V14a1 1 0 01-1 1H6.2a1 1 0 01-1-1V5.2l1-1.6V1.8z"/><path d="M5.4 8.2h5.2"/>"#
        }
        "crates" => {
            r#"<rect x="2.2" y="5.4" width="11.6" height="8.6" rx="1"/><path d="M2.2 8.6h11.6M5.4 5.4V3.6a1 1 0 011-1h3.2a1 1 0 011 1v1.8M5.2 11.4h5.6"/>"#
        }
        "suppliers" => {
            r#"<path d="M1.8 4.2h6.8v6.6H1.8z"/><path d="M8.6 6.6h2.6l2 2v2.2H8.6z"/><circle cx="5" cy="12.4" r="1.3"/><circle cx="11.4" cy="12.4" r="1.3"/>"#
        }
        "stock" => {
            r#"<path d="M8 1.8l5.6 2.8L8 7.4 2.4 4.6 8 1.8z"/><path d="M2.4 8l5.6 2.8L13.6 8"/><path d="M2.4 11.2L8 14l5.6-2.8"/>"#
        }
        "godown" => r#"<path d="M2 6.6l6-4 6 4V14H2V6.6z"/><path d="M5 14V8.8h6V14"/>"#,
        "reorder" => r#"<path d="M13.4 8a5.4 5.4 0 11-1.5-3.7"/><path d="M13.6 3.4v3.1h-3.1"/>"#,
        "order" => {
            r#"<rect x="3.2" y="2.6" width="9.6" height="11.6" rx="1.2"/><path d="M6 2.4v1.8h4V2.4"/><path d="M6 7.2h4M6 9.8h2.6"/>"#
        }
        "ratelist" => {
            r#"<path d="M7.4 2H3v4.4l6.6 6.6 4.4-4.4L7.4 2z"/><circle cx="5.2" cy="4.2" r=".9"/>"#
        }
        "reports" => {
            r#"<path d="M2 2v12h12"/><rect x="4.4" y="8" width="2" height="4" rx=".3"/><rect x="7.8" y="5.4" width="2" height="6.6" rx=".3"/><rect x="11.2" y="7" width="2" height="5" rx=".3"/>"#
        }
        "settings" => {
            r#"<circle cx="8" cy="8" r="1.9"/><path d="M8 1.6v1.7M8 12.7v1.7M1.6 8h1.7M12.7 8h1.7M3.6 3.6l1.2 1.2M11.2 11.2l1.2 1.2M12.4 3.6L11.2 4.8M4.8 11.2l-1.2 1.2"/>"#
        }
        _ => r#"<circle cx="8" cy="8" r="2"/>"#,
    };
    format!(
        r#"<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#
    )
}

pub fn icon(name: &str, size: u8) -> String {
    let path = match name {
        "cash" => {
            r#"<rect x="1.7" y="4" width="12.6" height="8" rx="1.4"/><circle cx="8" cy="8" r="1.9"/><path d="M4.3 6.3v3.4M11.7 6.3v3.4"/>"#
        }
        "alert" => r#"<path d="M8 2.5 2 13.2h12L8 2.5Z"/><path d="M8 6.6v3.1M8 11.4v.05"/>"#,
        "check" => r#"<path d="M3.2 8.4 6.5 11.7 12.9 5.2"/>"#,
        "bill" => {
            r#"<path d="M4 1.9h5.1L12 4.6V14l-1.4-1-1.3 1-1.3-1-1.3 1L4 13.9V1.9Z"/><path d="M6 6.1h4M6 8.7h4"/>"#
        }
        "save" => {
            r#"<path d="M3.2 2.5h6.6L13.5 6.2v7.3a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-10a1 1 0 0 1 1-1Z"/><path d="M5.2 2.5v3.6h4.6V2.5"/><path d="M5.2 14.5v-4.3h5.6v4.3"/>"#
        }
        "phone" => {
            r#"<rect x="5" y="1.9" width="6" height="12.2" rx="1.2"/><path d="M7.2 12.6h1.6"/>"#
        }
        _ => "",
    };
    format!(
        r#"<svg viewBox="0 0 16 16" width="{size}" height="{size}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#
    )
}
