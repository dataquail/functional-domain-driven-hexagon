use database::rows::UserRow;
use kernel::ddd::UserId;
use platform_infra::database::ColumnMap;
use user_domain::user::root::UserRoot;
use user_domain::user::value_objects::address_value_object::{AddressValueObject, InvalidAddress};

pub const COLUMNS: &ColumnMap = &[("id", "id"), ("email", "email")];

/// The three address columns move together: a row has a full address or none.
pub fn to_domain(row: UserRow) -> Result<UserRoot, InvalidAddress> {
    let address = match (row.country, row.street, row.postal_code) {
        (Some(country), Some(street), Some(postal_code)) => {
            Some(AddressValueObject::new(country, street, postal_code)?)
        }
        _ => None,
    };
    Ok(UserRoot {
        id: UserId::new(row.id),
        email: row.email,
        address,
        created_at: row.created_at,
        updated_at: row.updated_at,
    })
}

pub fn to_persistence(user: &UserRoot) -> UserRow {
    let column = |field: fn(&AddressValueObject) -> &str| {
        user.address
            .as_ref()
            .map(|address| field(address).to_owned())
    };
    UserRow {
        id: user.id.into_uuid(),
        email: user.email.clone(),
        country: column(AddressValueObject::country),
        street: column(AddressValueObject::street),
        postal_code: column(AddressValueObject::postal_code),
        created_at: user.created_at,
        updated_at: user.updated_at,
    }
}
