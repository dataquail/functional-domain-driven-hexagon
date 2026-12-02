use contracts::cli_todos::{CliCreateTodoPayload, CliTodo, CliTodoNotFoundError, CompleteSuccess};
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
async fn marks_a_todo_done_without_resupplying_its_title() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;
    let created = create_todo(&server, org_id).await;

    let completed: CompleteSuccess = server
        .client
        .endpoint("cliTodos", "complete")
        .path("orgId", org_id)
        .path("id", created.id)
        .send()
        .await
        .unwrap();

    assert_eq!(
        (completed.completed, completed.title.as_str()),
        (true, "Buy milk")
    );
}

#[tokio::test]
async fn fails_cli_todo_not_found_error_for_an_unknown_todo() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;

    let error = server
        .client
        .endpoint("cliTodos", "complete")
        .path("orgId", org_id)
        .path("id", Uuid::nil())
        .send::<CompleteSuccess>()
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<CliTodoNotFoundError>(),
        Some(CliTodoNotFoundError {
            message: format!("Todo with id {} not found", Uuid::nil()),
        })
    );
}
