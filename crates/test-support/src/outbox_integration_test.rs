use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use crate::server::{ServerSuite, TestServer};
use contracts::organization::{
    CreateOrganizationPayload, CreateOrganizationResponse, InviteUserPayload, InviteUserResponse,
};
use cqrs::{Defect, Event};
use database::rows::EventOutboxRow;
use platform_infra::events::to_envelope;
use pretty_assertions::assert_eq;
use serde::{Deserialize, Serialize};
use unit_of_work::{DeliveryOutcome, deliver_once};

const SUITE: ServerSuite = ServerSuite::new(&[
    "platform.event_outbox",
    "platform.event_deliveries",
    "organization.invitations",
    "organization.memberships",
    "organization.organization_roles",
    "organization.organizations",
    "wallet.wallets",
    "platform.roles",
    "user.users",
])
.seeding_callers();

const MEMBER_SUITE: ServerSuite = SUITE.as_member();

const ORG: &str = "11111111-1111-1111-1111-111111111111";

async fn seed_org(server: &TestServer) {
    server
        .database
        .exec(
            &format!(
                r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
                   VALUES ('{ORG}', 'Acme', now(), now(), null)"#
            ),
            &[],
        )
        .await
        .unwrap();
}

async fn invite(server: &TestServer) -> InviteUserResponse {
    server
        .client
        .endpoint("organization", "inviteUser")
        .path("orgId", ORG)
        .payload(&InviteUserPayload {
            email: "alice@example.com".to_owned(),
        })
        .send()
        .await
        .unwrap()
}

async fn outbox_rows(server: &TestServer) -> Vec<EventOutboxRow> {
    server
        .database
        .rows(
            "SELECT * FROM platform.event_outbox ORDER BY occurred_at",
            &[],
        )
        .await
        .unwrap()
}

async fn delivery_count(server: &TestServer) -> u64 {
    server
        .database
        .exec("SELECT 1 FROM platform.event_deliveries", &[])
        .await
        .unwrap()
}

async fn redeliver(server: &TestServer, row: EventOutboxRow) -> DeliveryOutcome {
    let runtime = &server.application.runtime;
    deliver_once(
        runtime.event_bus(),
        runtime.unit_of_work(),
        &*runtime.delivery_ledger(),
        &to_envelope(row),
    )
    .await
}

#[tokio::test]
async fn commits_an_invitations_outbox_row_and_sends_one_email_however_often_it_is_delivered() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    invite(&server).await;
    let rows = outbox_rows(&server).await;
    for _ in 0..2 {
        assert!(matches!(
            redeliver(&server, rows[0].clone()).await,
            DeliveryOutcome::AlreadyDelivered
        ));
    }

    assert_eq!(
        server
            .sent_mail()
            .iter()
            .map(|mail| mail.to.as_str())
            .collect::<Vec<_>>(),
        ["alice@example.com"]
    );
    assert_eq!(
        outbox_rows(&server)
            .await
            .iter()
            .map(|row| (
                row.tag.as_str(),
                row.handler.as_str(),
                row.attempts,
                row.relayed_at.is_some()
            ))
            .collect::<Vec<_>>(),
        [(
            "InvitationIssued",
            "organization.sendInvitationEmail",
            1,
            true
        )]
    );
    assert_eq!(delivery_count(&server).await, 1);
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "OutboxSweeperProbe")]
struct OutboxSweeperProbe {
    id: String,
}

impl Event for OutboxSweeperProbe {
    const TAG: &'static str = "OutboxSweeperProbe";
}

#[tokio::test]
async fn leaves_a_failed_deliverys_row_for_the_sweeper_which_delivers_it_once_the_consumer_recovers()
 {
    let server = SUITE.start().await;
    let runtime = &server.application.runtime;
    let (failing, handled) = (
        Arc::new(AtomicBool::new(true)),
        Arc::new(AtomicUsize::new(0)),
    );
    let (consumer_failing, consumer_handled) = (Arc::clone(&failing), Arc::clone(&handled));
    runtime
        .event_bus()
        .subscribe_after_commit("test.outboxSweeperProbe", move |_: OutboxSweeperProbe| {
            let (failing, handled) = (
                consumer_failing.load(Ordering::SeqCst),
                Arc::clone(&consumer_handled),
            );
            async move {
                if failing {
                    return Err(Defect::msg("consumer down"));
                }
                handled.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        })
        .unwrap();
    let bus = runtime.event_bus().clone();
    runtime
        .unit_of_work()
        .run(async move {
            bus.dispatch(vec![OutboxSweeperProbe { id: "a".to_owned() }.into()])
                .await
        })
        .await
        .unwrap();

    let failed = outbox_rows(&server).await;
    assert_eq!(
        failed
            .iter()
            .map(|row| (row.attempts, row.relayed_at.is_some()))
            .collect::<Vec<_>>(),
        [(1, false)]
    );
    assert_eq!(handled.load(Ordering::SeqCst), 0);

    failing.store(false, Ordering::SeqCst);
    assert_eq!(runtime.sweep_outbox(Duration::ZERO).await.unwrap(), 1);

    let swept = outbox_rows(&server).await;
    assert_eq!(
        swept
            .iter()
            .map(|row| (row.attempts, row.relayed_at.is_some()))
            .collect::<Vec<_>>(),
        [(2, true)]
    );
    assert_eq!(handled.load(Ordering::SeqCst), 1);
    assert_eq!(runtime.sweep_outbox(Duration::ZERO).await.unwrap(), 0);
}

#[tokio::test]
async fn touches_neither_outbox_table_for_a_command_whose_events_no_after_commit_subscription_answers()
 {
    let server = MEMBER_SUITE.start().await;

    let created: Result<CreateOrganizationResponse, _> = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await;

    assert!(created.is_ok());
    assert_eq!(outbox_rows(&server).await.len(), 0);
    assert_eq!(delivery_count(&server).await, 0);
}

#[tokio::test]
async fn writes_exactly_one_outbox_row_for_a_command_that_does_publish_one() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let response = invite(&server).await;

    let rows = outbox_rows(&server).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].payload["invitationId"],
        serde_json::to_value(response.invitation_id).unwrap()
    );
}
