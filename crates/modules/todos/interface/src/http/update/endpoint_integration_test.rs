use contracts::http_errors::Forbidden;
use contracts::ids::{OrganizationId, TodoId};
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use contracts::todos::{
    CreateSuccess, CreateTodoPayload, TodoNotFoundError, UpdateSuccess, UpdateTodoPayload,
};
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

async fn update(
    server: &TestServer,
    org_id: impl ToString,
    id: impl ToString,
    title: &str,
    completed: bool,
) -> Result<UpdateSuccess, ErrorResponse> {
    server
        .client
        .endpoint("todos", "update")
        .path("orgId", org_id)
        .path("id", id)
        .payload(&UpdateTodoPayload {
            title: title.to_owned(),
            completed,
        })
        .send()
        .await
}

#[tokio::test]
async fn updates_title_and_completed() {
    let server = SUITE.start().await;
    let org_id = create_org(&server, "Acme").await;
    let todo_id = create_todo(&server, org_id).await;

    let updated = update(&server, org_id, todo_id, "Buy oat milk", true)
        .await
        .unwrap();

    assert_eq!(
        (updated.title.as_str(), updated.completed),
        ("Buy oat milk", true)
    );
}

#[tokio::test]
async fn returns_404_todo_not_found_error_for_an_unknown_id() {
    let server = SUITE.start().await;
    let org_id = create_org(&server, "Acme").await;

    let error = update(&server, org_id, Uuid::nil(), "x", false)
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<TodoNotFoundError>(),
        Some(TodoNotFoundError {
            message: format!("Todo with id {} not found", Uuid::nil()),
        })
    );
}

/// The repository and the resolver are scoped by (orgId, id), so a todo created in one
/// organization cannot be reached through another's path, even by a member of both.
#[tokio::test]
async fn returns_404_when_updating_via_a_different_orgs_path_tenant_isolation() {
    let server = SUITE.start().await;
    let org_a = create_org(&server, "Acme").await;
    let org_b = create_org(&server, "Beta").await;
    let todo_id = create_todo(&server, org_a).await;

    let error = update(&server, org_b, todo_id, "hijack", true)
        .await
        .unwrap_err();

    assert!(error.decode::<TodoNotFoundError>().is_some());
}

#[tokio::test]
async fn returns_403_forbidden_for_a_caller_who_isnt_a_member_of_the_todos_org() {
    let server = SUITE.start().await;
    let (org_id, todo_id) = seed_foreign_todo(&server).await;

    let error = update(&server, org_id, todo_id, "Hijacked", false)
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
