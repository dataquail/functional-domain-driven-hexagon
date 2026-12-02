use contracts::http_errors::Forbidden;
use contracts::ids::OrganizationId;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use contracts::todos::{CreateSuccess, CreateTodoPayload, GetSuccess};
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

async fn list(server: &TestServer, org_id: OrganizationId) -> GetSuccess {
    server
        .client
        .endpoint("todos", "get")
        .path("orgId", org_id)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn lists_only_the_orgs_todos_created_at_desc() {
    let server = SUITE.start().await;
    let org_id = create_org(&server, "Acme").await;
    assert_eq!(list(&server, org_id).await.len(), 0);

    for title in ["first", "second", "third"] {
        let _: CreateSuccess = server
            .client
            .endpoint("todos", "create")
            .path("orgId", org_id)
            .payload(&CreateTodoPayload {
                title: title.to_owned(),
            })
            .send()
            .await
            .unwrap();
    }

    let titles: Vec<String> = list(&server, org_id)
        .await
        .into_iter()
        .map(|todo| todo.title)
        .collect();
    assert_eq!(titles, vec!["third", "second", "first"]);
}

/// Seeded directly, so the member caller is not a member of it.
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

    let error = server
        .client
        .endpoint("todos", "get")
        .path("orgId", org_id)
        .send::<GetSuccess>()
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
