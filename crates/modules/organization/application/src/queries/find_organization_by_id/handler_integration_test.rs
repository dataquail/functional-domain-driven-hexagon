use kernel::ddd::OrganizationId;
use organization_domain::organization::root_ops::{CreateInput, create, soft_delete};
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_organization_by_id_handler;
use super::query::{FindOrganizationByIdQuery, OrganizationByIdView};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

async fn find(database: &database::Database) -> Option<OrganizationByIdView> {
    find_organization_by_id_handler(
        database,
        FindOrganizationByIdQuery {
            organization_id: ORG,
        },
    )
    .await
    .unwrap()
}

fn acme() -> organization_domain::organization::root::OrganizationRoot {
    create(CreateInput {
        id: ORG,
        name: "Acme".to_owned(),
        now: NOW,
    })
    .organization
}

#[tokio::test]
async fn returns_the_view_for_an_active_organization() {
    let database = integration_database(&["organization.organizations"]).await;
    OrganizationRepositoryLive::new(database.clone())
        .insert_one(&acme())
        .await
        .unwrap();

    assert_eq!(
        find(&database).await,
        Some(OrganizationByIdView {
            organization_id: ORG
        })
    );
}

#[tokio::test]
async fn returns_the_view_for_a_soft_deleted_organization() {
    let database = integration_database(&["organization.organizations"]).await;
    let repository = OrganizationRepositoryLive::new(database.clone());
    repository.insert_one(&acme()).await.unwrap();
    repository
        .update_one(&soft_delete(&acme(), NOW).unwrap().organization)
        .await
        .unwrap();

    assert_eq!(
        find(&database).await,
        Some(OrganizationByIdView {
            organization_id: ORG
        })
    );
}

#[tokio::test]
async fn returns_none_for_an_unknown_organization() {
    let database = integration_database(&["organization.organizations"]).await;

    assert_eq!(find(&database).await, None);
}
