//! Shared synthetic opening state for the sealed shop-day rehearsal.
use std::num::NonZeroU32;

use alm_core::confirmation::owner_billing::{
    BillingDirectory, DirectoryCustomer, DirectoryProduct,
};
use alm_core::confirmation::{
    ConfirmationFixture, CrateTemplate, CrateTemplateId, ProductTerms, PurchaseDraft, PurchaseLine,
    PurchaseOrderId, PurchaseProduct, PurchaseSupplier,
};
use alm_core::{BillDate, CrateComponent, DraftCustomerId, Money, ProductId, Role, SaleUnit};

pub const PRODUCT: ProductId = ProductId::new(1);
pub const CUSTOMER: &str = "shop-day-customer";
pub const NAME: &str = "Synthetic Day Customer";
pub const ITEM: &str = "Synthetic Product";
pub const SUPPLIER: &str = "Synthetic Supplier";
pub const SELL: Money = Money::from_minor_units(1200);
pub const LOADING: Money = Money::from_minor_units(149);
const OPENING_COST: Money = Money::from_minor_units(600);

pub const fn clock() -> u64 {
    1_746_014_400_000
}

pub fn day() -> Option<BillDate> {
    alm_core::projection::shop_today(clock())
}

pub struct Opening {
    pub shop: ConfirmationFixture,
    pub directory: BillingDirectory,
    pub order: PurchaseOrderId,
    pub loose: CrateTemplateId,
}

/// Constructs only opening state, before any of the rehearsal transactions.
///
/// # Errors
/// Returns the failing seed step if the core rejects the opening terms.
pub fn opening() -> Result<Opening, String> {
    const OWNER: Role = Role::Owner;
    let pack = NonZeroU32::new(2).ok_or("opening pack")?;
    let mut shop = ConfirmationFixture::with_ordered_lots(PRODUCT, &[(1, OPENING_COST)], SELL)
        .map_err(|e| format!("opening lot: {e:?}"))?;
    shop.set_checkout_product(
        PRODUCT,
        ProductTerms {
            pack,
            piece_price: Money::from_minor_units(500),
            case_price: SELL,
        },
    )
    .map_err(|e| format!("opening pack: {e:?}"))?;
    let mut entry = shop
        .open_product_entry(OWNER, PRODUCT)
        .map_err(|e| format!("opening product: {e:?}"))?;
    entry.item = ITEM.into();
    shop.save_product_entry(OWNER, &entry)
        .map_err(|e| format!("opening product: {e:?}"))?;
    shop.register_purchase_product(PurchaseProduct {
        id: PRODUCT,
        item: ITEM.into(),
        buy_rate: OPENING_COST,
    })
    .map_err(|e| format!("purchasing product: {e:?}"))?;
    shop.register_customer(OWNER, &DraftCustomerId::new(CUSTOMER.into()))
        .map_err(|e| format!("opening customer: {e:?}"))?;
    shop.set_bill_loading(OWNER, LOADING)
        .map_err(|e| format!("opening loading: {e:?}"))?;
    let order = shop
        .save_purchase_order(
            OWNER,
            &PurchaseDraft {
                supplier: Some(PurchaseSupplier {
                    id: None,
                    name: SUPPLIER.into(),
                }),
                date: Some(day().ok_or("opening date")?),
                note: String::new(),
                items: vec![PurchaseLine {
                    item: ITEM.into(),
                    product_id: Some(PRODUCT),
                    ordered: NonZeroU32::new(3).ok_or("opening purchase quantity")?,
                    rate: Money::from_minor_units(800),
                }],
            },
        )
        .map_err(|e| format!("opening purchase order: {e:?}"))?;
    let loose = shop
        .save_crate_template(
            OWNER,
            CrateTemplate {
                name: "One Loose".into(),
                price: Money::from_minor_units(500),
                components: vec![CrateComponent::new(
                    PRODUCT,
                    NonZeroU32::MIN,
                    SaleUnit::Piece,
                )],
            },
        )
        .map_err(|e| format!("opening crate: {e:?}"))?;
    let directory = BillingDirectory {
        customers: vec![DirectoryCustomer {
            id: CUSTOMER.into(),
            name: NAME.into(),
            mobile: String::new(),
            addr1: String::new(),
            addr2: String::new(),
            gstin: String::new(),
        }],
        products: vec![DirectoryProduct {
            id: PRODUCT,
            name: ITEM,
            provisional_rate: SELL,
            gst_basis_points: 0,
            pack_size: "",
            uom: "Packet",
            packet_quantity: pack.get(),
            mrp: None,
        }],
    };
    Ok(Opening {
        shop,
        directory,
        order,
        loose,
    })
}
