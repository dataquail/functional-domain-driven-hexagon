use kernel::ddd::OrganizationId;
use organization_domain::organization::root_ops::{CreateInput, create, soft_delete};
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_all_organizations_handler;
use super::query::{FindAllOrganizationsQuery, OrganizationsPage};

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const LATER: OffsetDateTime = datetime!(2026-02-01 00:00 UTC);

async fn database_with_acme_and_deleted_beta() -> database::Database {
    let database = integration_database(&["organization.organizations"]).await;
    let repository = OrganizationRepositoryLive::new(database.clone());
    let create_org = |id, name: &str| {
        create(CreateInput {
            id,
            name: name.to_owned(),
            now: NOW,
        })
        .organization
    };
    repository
        .insert_one(&create_org(ACME, "Acme"))
        .await
        .unwrap();
    let beta = create_org(BETA, "Beta");
    repository.insert_one(&beta).await.unwrap();
    repository
        .update_one(&soft_delete(&beta, LATER).unwrap().organization)
        .await
        .unwrap();
    database
}

async fn find_all(database: &database::Database, include_deleted: bool) -> OrganizationsPage {
    find_all_organizations_handler(
        database,
        FindAllOrganizationsQuery {
            page: 1,
            page_size: 10,
            include_deleted,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn hides_soft_deleted_orgs_by_default() {
    let database = database_with_acme_and_deleted_beta().await;

    let page = find_all(&database, false).await;

    assert_eq!(page.total, 1);
    assert_eq!(page.organizations[0].name, "Acme");
}

#[tokio::test]
async fn returns_tombstoned_rows_when_include_deleted_is_true() {
    let database = database_with_acme_and_deleted_beta().await;

    assert_eq!(find_all(&database, true).await.total, 2);
}

#[tokio::test]
async fn returns_empty_total_0_on_an_empty_table() {
    let database = integration_database(&["organization.organizations"]).await;

    let page = find_all(&database, false).await;

    assert_eq!((page.total, page.organizations), (0, vec![]));
}
