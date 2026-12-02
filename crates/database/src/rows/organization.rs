use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct OrganizationRow {
    pub id: Uuid,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub deleted_at: Option<OffsetDateTime>,
}

crate::impl_from_row!(OrganizationRow {
    id,
    name,
    created_at,
    updated_at,
    deleted_at
});

#[derive(Clone, Debug, PartialEq)]
pub struct MembershipRow {
    pub user_id: Uuid,
    pub organization_id: Uuid,
    pub created_at: OffsetDateTime,
}

crate::impl_from_row!(MembershipRow {
    user_id,
    organization_id,
    created_at
});

#[derive(Clone, Debug, PartialEq)]
pub struct InvitationRow {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub invitee_email: String,
    pub token: String,
    pub expires_at: OffsetDateTime,
    pub accepted_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}

crate::impl_from_row!(InvitationRow {
    id,
    organization_id,
    invitee_email,
    token,
    expires_at,
    accepted_at,
    revoked_at,
    created_at,
});

#[derive(Clone, Debug, PartialEq)]
pub struct OrganizationRoleRow {
    pub organization_id: Uuid,
    pub user_id: Uuid,
    pub role: String,
    pub issued_by: Uuid,
    pub created_at: OffsetDateTime,
}

crate::impl_from_row!(OrganizationRoleRow {
    organization_id,
    user_id,
    role,
    issued_by,
    created_at
});
