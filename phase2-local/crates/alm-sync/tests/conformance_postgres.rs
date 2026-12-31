//! Opt-in: the conformance suite against the migrated local schema through the dev Postgres
//! authority. Set `ALM_PG_URL` to a disposable database with both migrations applied (and,
//! on plain Postgres, `supabase/tests/plain_postgres/bootstrap.sql`); without it every test
//! returns early.
#![forbid(unsafe_code)]

mod conformance;
mod pg_authority;

use alm_core::confirmation::demo_fixture::{directory, fixture, seed_purchasing};
use alm_sync::LocalAuthority;
use pg_authority::PgAuthority;

/// Seeded with the same shop as the local authority's.
fn postgres() -> Option<PgAuthority> {
    let mut shop = fixture().unwrap();
    seed_purchasing(&mut shop).unwrap();
    PgAuthority::connect(&LocalAuthority::new(shop, directory()))
}

conformance_tests!(postgres(), ignore = "requires local ALM_PG_URL");
legacy_conformance_tests!(postgres(), ignore = "requires local ALM_PG_URL");

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn a_filled_authority_goes_on_as_the_original() {
    conformance::filled::goes_on_as_the_original(postgres, PgAuthority::connect_empty);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn only_an_empty_authority_is_filled_and_once() {
    let Some(seeded) = postgres() else { return };
    let rows = conformance::filled::owner_rows(&seeded);
    drop(seeded);
    let mut empty = PgAuthority::connect_empty().expect("the disposable database");
    conformance::filled::fills_only_an_empty_authority(&mut empty, &rows);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn a_file_that_was_changed_is_refused_with_the_fault_named() {
    conformance::filled::refuses_a_file_that_was_changed(postgres, PgAuthority::connect_empty);
}

#[test]
#[ignore = "requires local ALM_PG_URL"]
fn a_file_without_the_shops_details_leaves_the_authority_its_own() {
    let Some(seeded) = postgres() else { return };
    let rows = conformance::filled::owner_rows(&seeded);
    drop(seeded);
    let mut empty = PgAuthority::connect_empty().expect("the disposable database");
    conformance::filled::keeps_its_own_details(&mut empty, &rows);
}
