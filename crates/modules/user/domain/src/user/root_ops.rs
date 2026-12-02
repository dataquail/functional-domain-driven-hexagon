use kernel::ddd::UserId;
use time::OffsetDateTime;

use super::events::{UserAddressUpdated, UserCreated, UserDeleted};
use super::root::UserRoot;
use super::value_objects::address_value_object::{AddressValueObject, InvalidAddress};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<E> {
    pub user: UserRoot,
    pub events: Vec<E>,
}

pub struct CreateInput {
    pub id: UserId,
    pub email: String,
    pub address: Option<AddressValueObject>,
    pub now: OffsetDateTime,
}

pub fn create(input: CreateInput) -> Outcome<UserCreated> {
    let user = UserRoot {
        id: input.id,
        email: input.email,
        address: input.address,
        created_at: input.now,
        updated_at: input.now,
    };
    let event = UserCreated {
        user_id: user.id,
        email: user.email.clone(),
        address: user.address.clone(),
    };
    Outcome {
        user,
        events: vec![event],
    }
}

pub fn mark_deleted(user: &UserRoot) -> Outcome<UserDeleted> {
    Outcome {
        user: user.clone(),
        events: vec![UserDeleted { user_id: user.id }],
    }
}

#[derive(Default)]
pub struct UpdateAddressInput {
    pub country: Option<String>,
    pub street: Option<String>,
    pub postal_code: Option<String>,
}

/// Merges the given fields over the current address (an absent address reads as empty fields).
pub fn update_address(
    user: &UserRoot,
    input: UpdateAddressInput,
    now: OffsetDateTime,
) -> Result<Outcome<UserAddressUpdated>, InvalidAddress> {
    let current = |field: fn(&AddressValueObject) -> &str| {
        user.address
            .as_ref()
            .map(|address| field(address).to_owned())
            .unwrap_or_default()
    };
    let address = AddressValueObject::new(
        input
            .country
            .unwrap_or_else(|| current(AddressValueObject::country)),
        input
            .street
            .unwrap_or_else(|| current(AddressValueObject::street)),
        input
            .postal_code
            .unwrap_or_else(|| current(AddressValueObject::postal_code)),
    )?;
    let event = UserAddressUpdated {
        user_id: user.id,
        country: address.country().to_owned(),
        street: address.street().to_owned(),
        postal_code: address.postal_code().to_owned(),
    };
    Ok(Outcome {
        user: UserRoot {
            id: user.id,
            email: user.email.clone(),
            address: Some(address),
            created_at: user.created_at,
            updated_at: now,
        },
        events: vec![event],
    })
}
