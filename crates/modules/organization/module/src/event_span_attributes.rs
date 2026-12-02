use cqrs::EventSpanAttributes;
use organization_domain::invitation::events::{
    InvitationAccepted, InvitationIssued, InvitationReissued, InvitationRevoked,
};
use organization_domain::membership::events::{MembershipCreated, MembershipRevoked};
use organization_domain::organization::events::{
    OrganizationCreated, OrganizationRestored, OrganizationSoftDeleted,
};
use organization_domain::organization_roles::events::{
    OrganizationRoleGranted, OrganizationRoleRevoked,
};

pub fn organization_event_span_attributes() -> EventSpanAttributes {
    EventSpanAttributes::new()
        .with(|event: &OrganizationCreated| {
            vec![("organization.id", event.organization_id.to_string().into())]
        })
        .with(|event: &OrganizationSoftDeleted| {
            vec![("organization.id", event.organization_id.to_string().into())]
        })
        .with(|event: &OrganizationRestored| {
            vec![("organization.id", event.organization_id.to_string().into())]
        })
        .with(|event: &MembershipCreated| {
            vec![
                ("user.id", event.user_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &MembershipRevoked| {
            vec![
                ("user.id", event.user_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &InvitationIssued| {
            vec![
                ("invitation.id", event.invitation_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &InvitationAccepted| {
            vec![
                ("invitation.id", event.invitation_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
                ("user.id", event.user_id.to_string().into()),
            ]
        })
        .with(|event: &InvitationRevoked| {
            vec![
                ("invitation.id", event.invitation_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &InvitationReissued| {
            vec![
                ("invitation.id", event.invitation_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
            ]
        })
        .with(|event: &OrganizationRoleGranted| {
            vec![
                ("user.id", event.user_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
                ("organization.role", event.role.as_str().to_owned().into()),
                ("issued.by.user.id", event.issued_by.to_string().into()),
            ]
        })
        .with(|event: &OrganizationRoleRevoked| {
            vec![
                ("user.id", event.user_id.to_string().into()),
                ("organization.id", event.organization_id.to_string().into()),
                ("organization.role", event.role.as_str().to_owned().into()),
            ]
        })
}
