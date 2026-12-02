use database::rows::PlatformRoleRow;
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use role_domain::roles::role_value_object::RoleValueObject::SuperAdmin;
use role_domain::roles::root::RolesRoot;
use uuid::Uuid;

use super::mapper::to_domain;

const USER: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

fn row(role: &str) -> PlatformRoleRow {
    PlatformRoleRow {
        user_id: USER,
        role: role.to_owned(),
        granted_at: time::OffsetDateTime::UNIX_EPOCH,
    }
}

#[test]
fn zero_rows_reconstitute_nothing() {
    assert_eq!(to_domain(&[]), None);
}

#[test]
fn skips_a_role_name_the_domain_does_not_know() {
    assert_eq!(
        to_domain(&[row("super_admin"), row("legacy_role")]),
        Some(RolesRoot {
            user_id: UserId::new(USER),
            roles: vec![SuperAdmin],
        })
    );
}
