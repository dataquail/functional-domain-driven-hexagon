use pretty_assertions::assert_eq;

use super::role_value_object::RoleValueObject;

#[test]
fn parses_the_roles_it_recognizes_and_nothing_else() {
    assert_eq!(
        RoleValueObject::parse("super_admin"),
        Some(RoleValueObject::SuperAdmin)
    );
    assert_eq!(RoleValueObject::parse("admin"), None);
}

#[test]
fn encodes_as_the_bare_role_name() {
    assert_eq!(
        serde_json::to_string(&RoleValueObject::SuperAdmin).unwrap(),
        r#""super_admin""#
    );
}
