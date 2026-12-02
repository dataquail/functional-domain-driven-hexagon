use pretty_assertions::assert_eq;

use super::organization_role_value_object::OrganizationRoleValueObject;

#[test]
fn admin_parses_and_prints_as_its_wire_name() {
    assert_eq!(
        OrganizationRoleValueObject::parse("admin"),
        Some(OrganizationRoleValueObject::Admin)
    );
    assert_eq!(OrganizationRoleValueObject::Admin.as_str(), "admin");
    assert_eq!(
        serde_json::to_value(OrganizationRoleValueObject::Admin).unwrap(),
        serde_json::json!("admin")
    );
}

#[test]
fn a_name_outside_the_set_is_refused() {
    assert_eq!(OrganizationRoleValueObject::parse("owner"), None);
    assert!(
        serde_json::from_value::<OrganizationRoleValueObject>(serde_json::json!("owner")).is_err()
    );
}
