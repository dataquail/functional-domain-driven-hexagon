use contracts::cli_todos::{CliCreateTodoPayload, CliTodo};
use contracts::ids::OrganizationId;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};

const TABLES: &[&str] = &[
    "todos.todos",
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

/// Every request as the member caller, who creates the organization it then belongs to.
const SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

async fn create_org(server: &TestServer) -> OrganizationId {
    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();
    created.id
}

async fn create_todo(server: &TestServer, org_id: OrganizationId) -> CliTodo {
    server
        .client
        .endpoint("cliTodos", "create")
        .path("orgId", org_id)
        .payload(&CliCreateTodoPayload {
            title: "Buy milk".to_owned(),
        })
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn creates_a_todo_via_the_cli_surface_and_returns_the_cli_todo_shape() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;

    let todo = create_todo(&server, org_id).await;

    assert_eq!((todo.title.as_str(), todo.completed), ("Buy milk", false));
    assert!(!todo.id.into_uuid().is_nil());
}
