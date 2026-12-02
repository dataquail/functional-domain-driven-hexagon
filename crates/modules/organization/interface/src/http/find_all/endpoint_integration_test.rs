use contracts::http_errors::Forbidden;
use contracts::organization_admin::{
    FindAllOrganizationsParams, IncludeDeleted, PaginatedOrganizations,
};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};

/// Listing every organization is super-admin-only.
const SUITE: ServerSuite = ServerSuite::new(&[
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
])
.seeding_callers();

const MEMBER_SUITE: ServerSuite =
    ServerSuite::new(&["organization.organizations", "platform.roles"]).as_member();

/// Super-admins can't create organizations: "Acme" is active, "Beta" tombstoned.
async fn seed_orgs(server: &TestServer) {
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ('11111111-1111-1111-1111-111111111111', 'Acme', now(), now(), null),
                      ('22222222-2222-2222-2222-222222222222', 'Beta', now(), now(), now())"#,
            &[],
        )
        .await
        .unwrap();
}

fn first_page(include_deleted: Option<IncludeDeleted>) -> FindAllOrganizationsParams {
    FindAllOrganizationsParams {
        page: 1,
        page_size: 10,
        include_deleted,
    }
}

#[tokio::test]
async fn returns_created_orgs_active_only_by_default() {
    let server = SUITE.start().await;
    seed_orgs(&server).await;

    let page: PaginatedOrganizations = server
        .client
        .endpoint("organizationAdmin", "findAll")
        .query(&first_page(None))
        .send()
        .await
        .unwrap();

    assert_eq!(page.total, 1);
    assert_eq!(
        page.organizations
            .first()
            .map(|organization| organization.name.as_str()),
        Some("Acme")
    );
}

#[tokio::test]
async fn returns_tombstoned_orgs_when_include_deleted_true() {
    let server = SUITE.start().await;
    seed_orgs(&server).await;

    let page: PaginatedOrganizations = server
        .client
        .endpoint("organizationAdmin", "findAll")
        .query(&first_page(Some(IncludeDeleted::True)))
        .send()
        .await
        .unwrap();

    assert_eq!(page.total, 2);
}

#[tokio::test]
async fn returns_403_forbidden() {
    let server = MEMBER_SUITE.start().await;

    let error = server
        .client
        .endpoint("organizationAdmin", "findAll")
        .query(&first_page(None))
        .send::<PaginatedOrganizations>()
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
