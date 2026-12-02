use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::events::{UserAddressUpdated, UserCreated, UserDeleted};
use super::root::UserRoot;
use super::root_ops::{CreateInput, UpdateAddressInput, create, mark_deleted, update_address};
use super::value_objects::address_value_object::AddressValueObject;

const ID: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 0:00 UTC);

fn address() -> AddressValueObject {
    AddressValueObject::new("USA", "123 Main St", "12345").unwrap()
}

fn input(email: &str, address: Option<AddressValueObject>) -> CreateInput {
    CreateInput {
        id: ID,
        email: email.to_owned(),
        address,
        now: NOW,
    }
}

fn seed_user() -> UserRoot {
    create(input("alice@example.com", Some(address()))).user
}

fn canada() -> UpdateAddressInput {
    UpdateAddressInput {
        country: Some("Canada".to_owned()),
        ..UpdateAddressInput::default()
    }
}

#[test]
fn create_sets_id_email_and_address_from_input() {
    let user = seed_user();

    assert_eq!(user.id, ID);
    assert_eq!(user.email, "alice@example.com");
    assert_eq!(user.address, Some(address()));
}

#[test]
fn create_creates_an_address_less_user_when_address_is_none() {
    let outcome = create(input("jit@example.com", None));

    assert_eq!(outcome.user.address, None);
    assert_eq!(outcome.events[0].address, None);
}

#[test]
fn create_sets_created_at_and_updated_at_to_the_provided_time() {
    let user = seed_user();

    assert_eq!((user.created_at, user.updated_at), (NOW, NOW));
}

#[test]
fn create_emits_a_single_user_created_event_with_user_id_email_address() {
    let outcome = create(input("alice@example.com", Some(address())));

    assert_eq!(
        outcome.events,
        vec![UserCreated {
            user_id: ID,
            email: "alice@example.com".to_owned(),
            address: Some(address()),
        }]
    );
}

#[test]
fn mark_deleted_leaves_user_state_unchanged() {
    let original = seed_user();

    assert_eq!(mark_deleted(&original).user, original);
}

#[test]
fn mark_deleted_emits_a_single_user_deleted_event() {
    assert_eq!(
        mark_deleted(&seed_user()).events,
        vec![UserDeleted { user_id: ID }]
    );
}

#[test]
fn update_address_replaces_all_address_fields_when_all_provided() {
    let outcome = update_address(
        &seed_user(),
        UpdateAddressInput {
            country: Some("Canada".to_owned()),
            street: Some("456 Maple Ave".to_owned()),
            postal_code: Some("K1A0B1".to_owned()),
        },
        LATER,
    )
    .unwrap();

    assert_eq!(
        outcome.user.address,
        Some(AddressValueObject::new("Canada", "456 Maple Ave", "K1A0B1").unwrap())
    );
}

#[test]
fn update_address_merges_partial_updates_with_the_existing_address() {
    let outcome = update_address(&seed_user(), canada(), LATER).unwrap();

    assert_eq!(
        outcome.user.address,
        Some(AddressValueObject::new("Canada", "123 Main St", "12345").unwrap())
    );
}

#[test]
fn update_address_updates_updated_at_but_preserves_created_at() {
    let outcome = update_address(&seed_user(), canada(), LATER).unwrap();

    assert_eq!(
        (outcome.user.created_at, outcome.user.updated_at),
        (NOW, LATER)
    );
}

#[test]
fn update_address_emits_user_address_updated_with_the_merged_address_fields() {
    let outcome = update_address(&seed_user(), canada(), LATER).unwrap();

    assert_eq!(
        outcome.events,
        vec![UserAddressUpdated {
            user_id: ID,
            country: "Canada".to_owned(),
            street: "123 Main St".to_owned(),
            postal_code: "12345".to_owned(),
        }]
    );
}
