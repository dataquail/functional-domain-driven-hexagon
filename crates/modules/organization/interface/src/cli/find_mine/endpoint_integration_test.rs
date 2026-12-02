use contracts::cli_organization::ListMineSuccess;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;

const SUITE: ServerSuite = ServerSuite::new(&[
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
])
.as_member()
.seeding_callers();

#[tokio::test]
async fn lists_the_callers_organizations_via_the_cli_surface() {
    let server = SUITE.start().await;
    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();

    let organizations: ListMineSuccess = server
        .client
        .endpoint("cliOrganization", "listMine")
        .send()
        .await
        .unwrap();

    assert_eq!(
        organizations
            .iter()
            .map(|organization| organization.id)
            .collect::<Vec<_>>(),
        vec![created.id]
    );
    let first = organizations.first().unwrap();
    assert_eq!(first.name, "Acme");
    assert!(first.is_admin);
}
