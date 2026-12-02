use contracts::http_errors::Forbidden;
use contracts::ids::OrganizationId;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use contracts::todos::{CreateSuccess, CreateTodoPayload};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

const TABLES: &[&str] = &[
    "todos.todos",
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

/// Every request as the member caller, who creates the organizations it then belongs to.
const SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

async fn create_org(server: &TestServer, name: &str) -> OrganizationId {
    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: name.to_owned(),
        })
        .send()
        .await
        .unwrap();
    created.id
}

async fn create(
    server: &TestServer,
    org_id: impl ToString,
) -> Result<CreateSuccess, test_support::client::ErrorResponse> {
    server
        .client
        .endpoint("todos", "create")
        .path("orgId", org_id)
        .payload(&CreateTodoPayload {
            title: "Buy milk".to_owned(),
        })
        .send()
        .await
}

#[tokio::test]
async fn creates_a_todo_in_the_org_and_returns_the_persisted_shape() {
    let server = SUITE.start().await;
    let org_id: OrganizationId = create_org(&server, "Acme").await;

    let todo = create(&server, org_id).await.unwrap();

    assert_eq!((todo.title.as_str(), todo.completed), ("Buy milk", false));
    let stored = server
        .database
        .exec(
            "SELECT 1 FROM todos.todos WHERE id = $1 AND organization_id = $2",
            &[&todo.id.into_uuid(), &org_id.into_uuid()],
        )
        .await
        .unwrap();
    assert_eq!(stored, 1);
}

#[tokio::test]
async fn returns_403_forbidden_for_a_caller_who_isnt_a_member_of_the_org() {
    let server = SUITE.start().await;
    let org_id = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), null)"#,
            &[&org_id],
        )
        .await
        .unwrap();

    let error = create(&server, org_id).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
