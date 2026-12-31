//! Every shop the conformance suite makes, taken out as the rows of a full backup and given to an
//! authority that holds nothing: it takes them, sends the same rows, and answers the next command
//! as the original does.
#![forbid(unsafe_code)]

mod conformance;
mod scratch_retry {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../alm-store/tests/common/scratch_retry.rs"
    ));
}

use alm_core::confirmation::ConfirmationFixture;
use alm_core::confirmation::demo_fixture::{directory, fixture, seed_purchasing};
use alm_core::confirmation::filled::difference;
use alm_core::confirmation::owner_billing::BillingDirectory;
use alm_core::projection::ProjectionBatch;
use alm_core::{Money, ProductId, Role};
use alm_sync::{
    AuthorityError, Intent, LocalAuthority, Lookup, Outcome, PullSince, RequestId, SalesAuthority,
};
use conformance::filled::{
    checked_fill, empty_shop, fill_with, fills_only_an_empty_authority, goes_on_as_the_original,
    keeps_its_own_details, owner_rows, refuses_a_file_that_was_changed,
};

fn callers(mut authority: LocalAuthority) -> LocalAuthority {
    authority.set_role_caller(Role::Owner, "conf-device", "conf-owner");
    authority.set_role_caller(Role::Manager, "conf-device", "conf-manager");
    authority.with_clock(|| 1_700_000_000_000)
}

fn empty() -> Option<LocalAuthority> {
    Some(callers(empty_shop()))
}

fn seeded() -> Option<LocalAuthority> {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    Some(callers(LocalAuthority::new(shop, directory())))
}

/// An authority that has every new command run a second time, on a shop filled from its rows, and
/// the invoices it gave a GST number to.
struct Twice(LocalAuthority, Vec<String>);

impl Twice {
    /// The shop of the original's rows. A GST number held for an invoice that is not saved is in
    /// no row, so it is asked for again, as the invoice's form does on Save.
    fn filled(&self) -> LocalAuthority {
        let mut filled = empty().unwrap();
        checked_fill(&mut filled, "twice", &owner_rows(&self.0));
        for bill in &self.1 {
            filled.allocate_gst_number(Role::Owner, bill).unwrap();
        }
        filled
    }
}

impl SalesAuthority for Twice {
    fn submit(
        &mut self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Outcome, AuthorityError> {
        let known = self.0.status(Role::Owner, request)?.is_some();
        let filled = (!known).then(|| self.filled());
        let outcome = self.0.submit(role, request, intent);
        if let Some(mut filled) = filled {
            let again = filled.submit(role, request, intent);
            assert_eq!(again, outcome, "a filled authority on {intent:?}");
            assert_eq!(
                difference(&owner_rows(&self.0), &owner_rows(&filled)),
                None,
                "a filled authority after {intent:?}"
            );
        }
        outcome
    }

    fn status(&self, role: Role, request: &RequestId) -> Result<Option<Outcome>, AuthorityError> {
        self.0.status(role, request)
    }

    fn lookup(
        &self,
        role: Role,
        request: &RequestId,
        intent: &Intent,
    ) -> Result<Lookup, AuthorityError> {
        self.0.lookup(role, request, intent)
    }

    fn allocate_gst_number(&mut self, role: Role, bill_id: &str) -> Result<u64, AuthorityError> {
        let number = self.0.allocate_gst_number(role, bill_id)?;
        self.1.push(bill_id.to_owned());
        Ok(number)
    }

    fn pull(
        &self,
        role: Role,
        since: Option<PullSince>,
    ) -> Result<ProjectionBatch, AuthorityError> {
        self.0.pull(role, since)
    }
}

fn twice() -> Option<Twice> {
    seeded().map(|shop| Twice(shop, Vec::new()))
}

conformance_tests!(twice());
legacy_conformance_tests!(twice());

#[test]
fn a_filled_authority_goes_on_as_the_original() {
    goes_on_as_the_original(seeded, empty);
}

#[test]
fn only_an_empty_authority_is_filled_and_once() {
    let rows = owner_rows(&seeded().unwrap());
    fills_only_an_empty_authority(&mut empty().unwrap(), &rows);
}

#[test]
fn a_file_that_was_changed_is_refused_with_the_fault_named() {
    refuses_a_file_that_was_changed(seeded, empty);
}

#[test]
fn a_file_without_the_shops_details_leaves_the_authority_its_own() {
    keeps_its_own_details(&mut empty().unwrap(), &owner_rows(&seeded().unwrap()));
}

#[test]
fn a_file_is_taken_as_the_server_wrote_it() {
    // SQL names no customer list of a Manager in an Owner's rows; the core writes an empty one.
    let mut rows = owner_rows(&seeded().unwrap());
    assert!(
        rows.as_object_mut()
            .unwrap()
            .remove("customer_names")
            .is_some()
    );
    let request = RequestId::new("filled-sql-rows").unwrap();
    let filled = (empty().unwrap()).submit(Role::Owner, &request, &fill_with(&rows, 1));
    assert_eq!(filled, Ok(Outcome::Done));
}

#[test]
fn a_filled_authority_is_the_same_after_a_restart() {
    let dir = scratch_retry::create(&std::env::temp_dir(), "alm-filled-journal-").unwrap();
    let open = || {
        let shop = ConfirmationFixture::new(ProductId::new(0), 0, Money::from_minor_units(0));
        let journal = dir.join("journal.txt");
        LocalAuthority::open(&journal, shop.unwrap(), BillingDirectory::default()).unwrap()
    };
    let mut authority = open();
    checked_fill(&mut authority, "journal", &owner_rows(&seeded().unwrap()));
    let kept = conformance::state(&authority);
    let again = open();
    assert_eq!(conformance::state(&again), kept);
    let request = RequestId::new("filled-waiting").unwrap();
    assert_eq!(
        again.lookup(Role::Owner, &request, &Intent::DeleteGstBill { id: 1 }),
        Ok(Lookup::Filled),
        "it still knows that it was filled"
    );
    std::fs::remove_dir_all(dir).unwrap();
}
