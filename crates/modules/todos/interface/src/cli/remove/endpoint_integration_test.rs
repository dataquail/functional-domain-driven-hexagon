use contracts::cli_todos::{CliCreateTodoPayload, CliTodo, CliTodoNotFoundError, ListSuccess};
use contracts::ids::OrganizationId;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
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
async fn removes_a_todo_so_it_drops_out_of_the_listing() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;
    let created = create_todo(&server, org_id).await;

    server
        .client
        .endpoint("cliTodos", "remove")
        .path("orgId", org_id)
        .path("id", created.id)
        .send_empty()
        .await
        .unwrap();

    let remaining: ListSuccess = server
        .client
        .endpoint("cliTodos", "list")
        .path("orgId", org_id)
        .send()
        .await
        .unwrap();
    assert_eq!(remaining.len(), 0);
}

#[tokio::test]
async fn fails_cli_todo_not_found_error_for_an_unknown_todo() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;

    let error = server
        .client
        .endpoint("cliTodos", "remove")
        .path("orgId", org_id)
        .path("id", Uuid::nil())
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<CliTodoNotFoundError>().is_some());
}
