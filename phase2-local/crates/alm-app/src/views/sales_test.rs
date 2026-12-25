use alm_core::projection::{ProjectedSale, ProjectionSnapshot};
use alm_core::{BillDate, DraftId, Money, Role};

use super::{Filter, sales_screen};

#[test]
fn manager_sales_formats_whole_packet_reports_without_profit() {
    let today = BillDate::new(2025, 4, 30).unwrap();
    let projected = ProjectionSnapshot {
        sales: vec![ProjectedSale {
            draft_id: DraftId::new(1),
            invoice: 1,
            date: today,
            customer: "Synthetic customer".into(),
            items: vec!["Synthetic item".into()],
            lines: 1,
            packets: 12_345,
            total: Money::from_minor_units(100),
            paid: Money::from_minor_units(100),
            mode: alm_core::confirmation::PaymentMode::Cash,
            cancelled: false,
            cancel_reason: None,
            balance: Money::from_minor_units(0),
        }],
        ..ProjectionSnapshot::default()
    };

    let html = sales_screen(&projected, Role::Manager, &Filter::default(), today).unwrap();

    assert_eq!(html.matches("12,345 pkt").count(), 2, "{html}");
    assert!(!html.contains("Est. Profit"), "{html}");
}
