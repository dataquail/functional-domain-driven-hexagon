use contracts::cli_todos::{CliCreateTodoPayload, CliTodo, ListSuccess};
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

async fn list(server: &TestServer, org_id: OrganizationId) -> ListSuccess {
    server
        .client
        .endpoint("cliTodos", "list")
        .path("orgId", org_id)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn lists_the_orgs_todos_via_the_cli_surface() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;
    assert_eq!(list(&server, org_id).await.len(), 0);

    let created = create_todo(&server, org_id).await;

    let ids: Vec<_> = list(&server, org_id)
        .await
        .into_iter()
        .map(|todo| todo.id)
        .collect();
    assert_eq!(ids, vec![created.id]);
}
