use std::sync::{Arc, Mutex, PoisonError};

use cqrs::{AnyEvent, Defect, Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::{InvitationId, OrganizationId};
use organization_application::commands::send_invitation_email::command::SendInvitationEmailCommand;
use organization_domain::invitation::events::{InvitationIssued, InvitationReissued};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::event_adapter::subscribe_invitation_event_adapter;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

cqrs::command_group! {
    struct MailingCommands;
    struct MailingHandlers {
        send_invitation_email: SendInvitationEmailCommand,
    }
}

type Sent = Arc<Mutex<Vec<SendInvitationEmailCommand>>>;

struct Harness {
    unit_of_work: PassThroughUnitOfWork,
    event_bus: cqrs::EventBus,
    commands: Sent,
}

fn harness() -> Harness {
    let unit_of_work = PassThroughUnitOfWork::new();
    let event_bus = unit_of_work.event_bus();
    let commands: Sent = Arc::default();
    let recorded = Arc::clone(&commands);
    let dispatcher = Dispatcher::<MailingCommands>::new(
        handlers_of(MailingHandlers {
            send_invitation_email: handler(move |command: SendInvitationEmailCommand| {
                recorded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(command);
                async { Ok(()) }
            }),
        }),
        DispatcherOptions::new(),
    );
    subscribe_invitation_event_adapter(&event_bus, &dispatcher).unwrap();
    Harness {
        unit_of_work,
        event_bus,
        commands,
    }
}

fn sent(commands: &Sent) -> Vec<SendInvitationEmailCommand> {
    commands
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn expected() -> Vec<SendInvitationEmailCommand> {
    vec![SendInvitationEmailCommand {
        invitation_id: INVITATION,
    }]
}

async fn publish(harness: &Harness, event: AnyEvent) {
    let event_bus = harness.event_bus.clone();
    harness
        .unit_of_work
        .run(async move { event_bus.dispatch(vec![event]).await })
        .await
        .unwrap();
}

#[tokio::test]
async fn dispatches_send_invitation_email_command_for_a_newly_issued_invitation() {
    let harness = harness();

    publish(
        &harness,
        AnyEvent::new(InvitationIssued {
            invitation_id: INVITATION,
            organization_id: ORGANIZATION,
            invitee_email: "a@example.com".to_owned(),
        }),
    )
    .await;

    assert_eq!(sent(&harness.commands), expected());
}

#[tokio::test]
async fn dispatches_it_for_a_re_issued_invitation_too() {
    let harness = harness();

    publish(
        &harness,
        AnyEvent::new(InvitationReissued {
            invitation_id: INVITATION,
            organization_id: ORGANIZATION,
            invitee_email: "a@example.com".to_owned(),
        }),
    )
    .await;

    assert_eq!(sent(&harness.commands), expected());
}

#[tokio::test]
async fn does_not_dispatch_until_the_publishers_unit_of_work_has_completed() {
    let harness = harness();
    let event_bus = harness.event_bus.clone();
    let commands = &harness.commands;

    harness
        .unit_of_work
        .run(async move {
            event_bus
                .dispatch(vec![AnyEvent::new(InvitationIssued {
                    invitation_id: INVITATION,
                    organization_id: ORGANIZATION,
                    invitee_email: "a@example.com".to_owned(),
                })])
                .await?;
            assert_eq!(sent(commands), Vec::new());
            Ok::<(), Defect>(())
        })
        .await
        .unwrap();

    assert_eq!(sent(&harness.commands), expected());
}
