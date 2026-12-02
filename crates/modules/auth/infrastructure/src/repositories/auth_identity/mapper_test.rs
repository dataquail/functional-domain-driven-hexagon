use auth_domain::auth_identity::root::AuthIdentityRoot;
use database::rows::AuthIdentityRow;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use super::mapper::to_domain;

#[test]
fn a_row_maps_to_the_identity_it_links() {
    let row = AuthIdentityRow {
        subject: "identity-sub-1".to_owned(),
        user_id: Uuid::from_u128(1),
        provider: "better-auth".to_owned(),
        created_at: OffsetDateTime::UNIX_EPOCH,
    };

    assert_eq!(
        to_domain(row),
        AuthIdentityRoot {
            subject: "identity-sub-1".to_owned(),
            user_id: UserId::new(Uuid::from_u128(1)),
            provider: "better-auth".to_owned(),
        }
    );
}
