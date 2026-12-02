use kernel::ddd::{OrganizationId, Spec, Specification};
use organization_domain::organization::errors::{OrganizationMissingError, OrganizationNotFound};
use organization_domain::organization::root::OrganizationRoot;
use organization_domain::organization::root_ops::{CreateInput, create, soft_delete};
use organization_domain::organization::specification::{not_deleted, with_id};
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_live::OrganizationRepositoryLive;

const ID: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn active_by_id(id: OrganizationId) -> Specification<OrganizationRoot> {
    Spec::and([with_id(id), not_deleted()])
}

fn acme() -> OrganizationRoot {
    create(CreateInput {
        id: ID,
        name: "Acme".to_owned(),
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .organization
}

async fn repository() -> OrganizationRepositoryLive {
    OrganizationRepositoryLive::new(integration_database(&["organization.organizations"]).await)
}

#[tokio::test]
async fn insert_and_find_one_round_trips_an_inserted_org() {
    let repository = repository().await;
    repository.insert_one(&acme()).await.unwrap();

    let found = repository.find_one(&active_by_id(ID)).await.unwrap();
    assert_eq!(found, Some(acme()));
}

#[tokio::test]
async fn find_one_returns_null_for_an_unknown_id() {
    let repository = repository().await;

    assert_eq!(repository.find_one(&active_by_id(ID)).await.unwrap(), None);
}

#[tokio::test]
async fn the_active_id_spec_hides_a_soft_deleted_row_with_id_returns_it() {
    let repository = repository().await;
    repository.insert_one(&acme()).await.unwrap();
    let deleted = soft_delete(&acme(), datetime!(2026-02-01 00:00 UTC)).unwrap();
    repository.update_one(&deleted.organization).await.unwrap();

    assert_eq!(repository.find_one(&active_by_id(ID)).await.unwrap(), None);
    let visible = repository.find_one(&with_id(ID)).await.unwrap().unwrap();
    assert_eq!(visible.deleted_at, Some(datetime!(2026-02-01 00:00 UTC)));
}

#[tokio::test]
async fn update_fails_organization_not_found_when_the_row_is_missing() {
    let repository = repository().await;

    assert_eq!(
        repository
            .update_one(&acme())
            .await
            .unwrap_err()
            .into_expected()
            .ok(),
        Some(OrganizationMissingError::OrganizationNotFound(
            OrganizationNotFound {
                organization_id: ID
            }
        ))
    );
}
