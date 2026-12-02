use contracts::organization::{
    CreateOrganizationPayload, CreateOrganizationResponse, FindMineSuccess,
};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};

/// The caller's own organizations, so the caller must be able to own one: a member.
const SUITE: ServerSuite = ServerSuite::new(&[
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
])
.as_member()
.seeding_callers();

async fn create(server: &TestServer, name: &str) -> CreateOrganizationResponse {
    server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: name.to_owned(),
        })
        .send()
        .await
        .unwrap()
}

async fn find_mine(server: &TestServer) -> FindMineSuccess {
    server
        .client
        .endpoint("organization", "findMine")
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn returns_the_callers_organizations_most_recently_created_first() {
    let server = SUITE.start().await;
    create(&server, "Acme").await;
    create(&server, "Beta").await;

    let organizations = find_mine(&server).await;

    assert_eq!(
        organizations
            .iter()
            .map(|organization| organization.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Beta", "Acme"]
    );
    assert_eq!(
        organizations
            .iter()
            .map(|organization| organization.is_admin)
            .collect::<Vec<_>>(),
        vec![true, true]
    );
}

#[tokio::test]
async fn returns_empty_when_the_caller_has_no_memberships() {
    let server = SUITE.start().await;

    assert_eq!(find_mine(&server).await, vec![]);
}

#[tokio::test]
async fn hides_soft_deleted_orgs() {
    let server = SUITE.start().await;
    create(&server, "Acme").await;
    let beta = create(&server, "Beta").await;
    server
        .database
        .exec(
            r#"UPDATE "organization".organizations SET deleted_at = now() WHERE id = $1"#,
            &[&beta.id.into_uuid()],
        )
        .await
        .unwrap();

    let organizations = find_mine(&server).await;

    assert_eq!(
        organizations
            .iter()
            .map(|organization| organization.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Acme"]
    );
}
