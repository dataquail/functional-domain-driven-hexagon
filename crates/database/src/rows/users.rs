use time::OffsetDateTime;
use uuid::Uuid;

/// The address columns move together: a JIT-provisioned user has none of them.
#[derive(Clone, Debug, PartialEq)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub country: Option<String>,
    pub street: Option<String>,
    pub postal_code: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

crate::impl_from_row!(UserRow {
    id,
    email,
    country,
    street,
    postal_code,
    created_at,
    updated_at,
});
