use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct TodoRow {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub title: String,
    pub completed: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

crate::impl_from_row!(TodoRow {
    id,
    organization_id,
    title,
    completed,
    created_at,
    updated_at
});
