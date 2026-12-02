use super::address_value_object::AddressValueObject;

#[test]
fn accepts_valid_lengths() {
    assert!(AddressValueObject::new("USA", "123 Main St", "12345").is_ok());
}

#[test]
fn rejects_country_shorter_than_2_chars() {
    assert!(AddressValueObject::new("X", "123 Main St", "12345").is_err());
}

#[test]
fn rejects_country_longer_than_50_chars() {
    assert!(AddressValueObject::new("X".repeat(51), "123 Main St", "12345").is_err());
}

#[test]
fn rejects_street_shorter_than_2_chars() {
    assert!(AddressValueObject::new("USA", "X", "12345").is_err());
}

#[test]
fn rejects_postal_code_longer_than_10_chars() {
    assert!(AddressValueObject::new("USA", "123 Main St", "12345678901").is_err());
}

#[test]
fn refuses_to_decode_an_address_outside_its_bounds() {
    let decoded = serde_json::from_str::<AddressValueObject>(
        r#"{"country":"X","street":"123 Main St","postalCode":"12345"}"#,
    );
    assert!(decoded.is_err());
}
