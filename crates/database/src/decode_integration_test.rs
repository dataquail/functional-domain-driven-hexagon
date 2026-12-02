use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::rows::{
    ApiTokenRow, AuthIdentityRow, DeviceGrantRow, EventOutboxRow, InvitationRow, MembershipRow,
    OrganizationRoleRow, OrganizationRow, PlatformRoleRow, SessionRow, SubscriptionRow, TodoRow,
    UserRow, WalletRow, WebhookEventRow,
};
use crate::testing::{test_database, truncate};
use crate::{Database, FromRow, jsonb};

const USER: Uuid = Uuid::from_u128(0xeeee_0000_0000_0000_0000_0000_0000_0001);
const ORGANIZATION: Uuid = Uuid::from_u128(0xeeee_0000_0000_0000_0000_0000_0000_0002);
const ID: Uuid = Uuid::from_u128(0xeeee_0000_0000_0000_0000_0000_0000_0003);

async fn seeded() -> Database {
    let database = test_database().await;
    truncate(
        &database,
        &[
            "user.users",
            "organization.organizations",
            "billing.webhook_events",
            "platform.event_outbox",
        ],
    )
    .await;

    let later = OffsetDateTime::now_utc() + time::Duration::hours(1);
    let statements: [(&str, &[&dyn crate::SqlParam]); 14] = [
        (
            r#"INSERT INTO "user".users (id, email) VALUES ($1, 'u@example.com')"#,
            &[&USER],
        ),
        (
            "INSERT INTO organization.organizations (id, name) VALUES ($1, 'Acme')",
            &[&ORGANIZATION],
        ),
        (
            "INSERT INTO organization.memberships (user_id, organization_id) VALUES ($1, $2)",
            &[&USER, &ORGANIZATION],
        ),
        (
            "INSERT INTO organization.invitations (id, organization_id, invitee_email, token, expires_at) VALUES ($1, $2, 'i@example.com', 'tok', $3)",
            &[&ID, &ORGANIZATION, &later],
        ),
        (
            "INSERT INTO organization.organization_roles (organization_id, user_id, role, issued_by) VALUES ($1, $2, 'admin', $2)",
            &[&ORGANIZATION, &USER],
        ),
        (
            "INSERT INTO auth.auth_identities (subject, user_id) VALUES ('sub', $1)",
            &[&USER],
        ),
        (
            "INSERT INTO auth.sessions (id, user_id, subject, expires_at, absolute_expires_at) VALUES ($1, $2, 'sub', $3, $3)",
            &[&ID, &USER, &later],
        ),
        (
            "INSERT INTO auth.api_tokens (id, user_id, token_hash, prefix, label, expires_at) VALUES ($1, $2, 'hash', 'pat_1', 'cli', $3)",
            &[&ID, &USER, &later],
        ),
        (
            "INSERT INTO auth.device_grants (id, device_code_hash, user_code, expires_at) VALUES ($1, 'dch', 'ABCD-1234', $2)",
            &[&ID, &later],
        ),
        (
            "INSERT INTO platform.roles (user_id, role) VALUES ($1, 'super_admin')",
            &[&USER],
        ),
        (
            "INSERT INTO todos.todos (id, title, organization_id) VALUES ($1, 'Write', $2)",
            &[&ID, &ORGANIZATION],
        ),
        (
            "INSERT INTO wallet.wallets (id, organization_id, balance) VALUES ($1, $2, 9007199254740993)",
            &[&ID, &ORGANIZATION],
        ),
        (
            "INSERT INTO billing.subscriptions (id, organization_id, stripe_customer_id, stripe_subscription_id, status) VALUES ($1, $2, 'cus', 'sub', 'active')",
            &[&ID, &ORGANIZATION],
        ),
        (
            "INSERT INTO billing.webhook_events (stripe_event_id) VALUES ('evt')",
            &[],
        ),
    ];

    for (sql, params) in statements {
        database.exec(sql, params).await.unwrap();
    }

    let payload = jsonb(&serde_json::json!({ "marker": "x" })).unwrap();
    database
        .exec(
            "INSERT INTO platform.event_outbox (event_id, handler, tag, payload, occurred_at) VALUES ($1, 'h', 'Tag', $2, now())",
            &[&ID, &payload],
        )
        .await
        .unwrap();

    database
}

async fn one<R: FromRow>(database: &Database, table: &str) -> R {
    database
        .row(&format!("SELECT * FROM {}", crate::identifier(table)), &[])
        .await
        .unwrap()
}

#[tokio::test]
async fn decodes_every_shared_row_schema_from_its_table() {
    let database = seeded().await;

    let user: UserRow = one(&database, "user.users").await;
    assert_eq!((user.id, user.country), (USER, None));

    let organization: OrganizationRow = one(&database, "organization.organizations").await;
    assert_eq!(organization.deleted_at, None);
    let _: MembershipRow = one(&database, "organization.memberships").await;
    let invitation: InvitationRow = one(&database, "organization.invitations").await;
    assert_eq!(invitation.accepted_at, None);
    let _: OrganizationRoleRow = one(&database, "organization.organization_roles").await;

    let identity: AuthIdentityRow = one(&database, "auth.auth_identities").await;
    assert_eq!(identity.provider, "better-auth");
    let _: SessionRow = one(&database, "auth.sessions").await;
    let token: ApiTokenRow = one(&database, "auth.api_tokens").await;
    assert!(token.expires_at.is_some());
    let grant: DeviceGrantRow = one(&database, "auth.device_grants").await;
    assert_eq!((grant.status.as_str(), grant.user_id), ("pending", None));

    let _: PlatformRoleRow = one(&database, "platform.roles").await;
    let outbox: EventOutboxRow = one(&database, "platform.event_outbox").await;
    assert_eq!(
        (outbox.attempts, outbox.payload["marker"].as_str()),
        (0, Some("x"))
    );

    let todo: TodoRow = one(&database, "todos.todos").await;
    assert!(!todo.completed);
    let wallet: WalletRow = one(&database, "wallet.wallets").await;
    assert_eq!(wallet.balance, 9_007_199_254_740_993);

    let _: SubscriptionRow = one(&database, "billing.subscriptions").await;
    let _: WebhookEventRow = one(&database, "billing.webhook_events").await;
}

#[tokio::test]
async fn a_row_that_does_not_decode_is_a_defect_not_a_typed_failure() {
    let database = seeded().await;

    let failure = database
        .rows::<UserRow>("SELECT id FROM organization.organizations", &[])
        .await
        .unwrap_err();

    assert!(failure.is_defect(), "got {failure:?}");
    assert!(failure.to_string().contains("UserRow"));
}
