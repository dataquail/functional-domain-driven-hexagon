use contracts::http_errors::Forbidden;
use contracts::ids::{OrganizationId, TodoId};
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use contracts::todos::{CreateSuccess, CreateTodoPayload, GetSuccess, TodoNotFoundError};
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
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

/// Seeded directly: the caller cannot create a todo in an organization it does not belong to,
/// and the resolver must find a real todo so the denial comes from the policy, not from NotFound.
async fn seed_foreign_todo(server: &TestServer) -> (Uuid, Uuid) {
    let org_id = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);
    let todo_id = Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333);
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), null)"#,
            &[&org_id],
        )
        .await
        .unwrap();
    server
        .database
        .exec(
            "INSERT INTO todos.todos (id, organization_id, title, completed, created_at, updated_at)
             VALUES ($1, $2, 'Someone else''s todo', false, now(), now())",
            &[&todo_id, &org_id],
        )
        .await
        .unwrap();
    (org_id, todo_id)
}

async fn create_todo(server: &TestServer, org_id: OrganizationId) -> TodoId {
    let created: CreateSuccess = server
        .client
        .endpoint("todos", "create")
        .path("orgId", org_id)
        .payload(&CreateTodoPayload {
            title: "Buy milk".to_owned(),
        })
        .send()
        .await
        .unwrap();
    created.id
}

async fn list(server: &TestServer, org_id: OrganizationId) -> GetSuccess {
    server
        .client
        .endpoint("todos", "get")
        .path("orgId", org_id)
        .send()
        .await
        .unwrap()
}

async fn delete(
    server: &TestServer,
    org_id: impl ToString,
    id: impl ToString,
) -> Result<(), ErrorResponse> {
    server
        .client
        .endpoint("todos", "delete")
        .path("orgId", org_id)
        .path("id", id)
        .send_empty()
        .await
}

#[tokio::test]
async fn removes_the_todo() {
    let server = SUITE.start().await;
    let org_id = create_org(&server, "Acme").await;
    let todo_id = create_todo(&server, org_id).await;

    delete(&server, org_id, todo_id).await.unwrap();

    assert_eq!(list(&server, org_id).await.len(), 0);
}

#[tokio::test]
async fn returns_404_todo_not_found_error_for_an_unknown_id() {
    let server = SUITE.start().await;
    let org_id = create_org(&server, "Acme").await;

    let error = delete(&server, org_id, Uuid::nil()).await.unwrap_err();

    assert!(error.decode::<TodoNotFoundError>().is_some());
}

#[tokio::test]
async fn returns_404_when_deleting_via_a_different_orgs_path_tenant_isolation() {
    let server = SUITE.start().await;
    let org_a = create_org(&server, "Acme").await;
    let org_b = create_org(&server, "Beta").await;
    let todo_id = create_todo(&server, org_a).await;

    let error = delete(&server, org_b, todo_id).await.unwrap_err();

    assert!(error.decode::<TodoNotFoundError>().is_some());
    assert_eq!(list(&server, org_a).await.len(), 1);
}

#[tokio::test]
async fn returns_403_forbidden_for_a_caller_who_isnt_a_member_of_the_todos_org() {
    let server = SUITE.start().await;
    let (org_id, todo_id) = seed_foreign_todo(&server).await;

    let error = delete(&server, org_id, todo_id).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
