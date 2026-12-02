use database::rows::UserRow;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use super::mapper::{to_domain, to_persistence};

fn row(country: Option<&str>) -> UserRow {
    UserRow {
        id: Uuid::from_u128(1),
        email: "alice@example.com".to_owned(),
        country: country.map(str::to_owned),
        street: Some("123 Main St".to_owned()),
        postal_code: Some("12345".to_owned()),
        created_at: OffsetDateTime::UNIX_EPOCH,
        updated_at: OffsetDateTime::UNIX_EPOCH,
    }
}

#[test]
fn a_row_with_every_address_column_round_trips() {
    let user = to_domain(row(Some("USA"))).unwrap();

    assert_eq!(to_persistence(&user), row(Some("USA")));
}

#[test]
fn a_row_missing_any_address_column_has_no_address() {
    assert_eq!(to_domain(row(None)).unwrap().address, None);
}
