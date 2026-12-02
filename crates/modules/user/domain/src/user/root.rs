use kernel::ddd::UserId;
use time::OffsetDateTime;

use super::value_objects::address_value_object::AddressValueObject;

/// `address` is `None` for a user provisioned on first sign-in, who is known only by email until
/// `update_address` fills it in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRoot {
    pub id: UserId,
    pub email: String,
    pub address: Option<AddressValueObject>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}
