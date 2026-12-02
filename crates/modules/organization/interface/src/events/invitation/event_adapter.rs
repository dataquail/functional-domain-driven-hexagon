use cqrs::{Dispatcher, DuplicateSubscriptionName, EventBus, EventResult, Failure, Group, InGroup};
use kernel::ddd::InvitationId;
use organization_application::commands::send_invitation_email::command::SendInvitationEmailCommand;
use organization_domain::invitation::events::{InvitationIssued, InvitationReissued};

/// Durable delivery addresses outbox rows by this name, so renaming it strands envelopes in flight.
pub const SEND_INVITATION_EMAIL_SUBSCRIPTION: &str = "organization.sendInvitationEmail";

/// After commit, so the accept link is mailed only for an invitation a rollback cannot take away,
/// and a mail outage leaves the envelope for the sweeper instead of failing the invite. Issue and
/// re-issue both mint a fresh token, so both reach the invitee.
pub fn subscribe_invitation_event_adapter<G: Group>(
    event_bus: &EventBus,
    commands: &Dispatcher<G>,
) -> Result<(), DuplicateSubscriptionName>
where
    SendInvitationEmailCommand: InGroup<G>,
{
    let on_issued = commands.clone();
    event_bus.subscribe_after_commit(
        SEND_INVITATION_EMAIL_SUBSCRIPTION,
        move |event: InvitationIssued| {
            send_invitation_email(on_issued.clone(), event.invitation_id)
        },
    )?;
    let on_reissued = commands.clone();
    event_bus.subscribe_after_commit(
        SEND_INVITATION_EMAIL_SUBSCRIPTION,
        move |event: InvitationReissued| {
            send_invitation_email(on_reissued.clone(), event.invitation_id)
        },
    )
}

/// The request was answered before this runs, so a declared failure has no caller left to
/// inform: it becomes a defect, which the flush isolates and reports.
async fn send_invitation_email<G: Group>(
    commands: Dispatcher<G>,
    invitation_id: InvitationId,
) -> EventResult
where
    SendInvitationEmailCommand: InGroup<G>,
{
    commands
        .execute(SendInvitationEmailCommand { invitation_id })
        .await
        .map_err(Failure::or_die)
}
