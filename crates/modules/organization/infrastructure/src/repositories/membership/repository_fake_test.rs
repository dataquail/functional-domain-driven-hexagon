use kernel::ddd::{OrganizationId, Spec, Specification, UserId};
use organization_domain::membership::errors::{MembershipMissingError, MembershipNotFound};
use organization_domain::membership::root::MembershipRoot;
use organization_domain::membership::root_ops::{CreateInput, create};
use organization_domain::membership::specification::{for_organization, for_user};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_fake::MembershipRepositoryFake;

const USER: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const OTHER_USER: UserId = UserId::new(Uuid::from_u128(0xcccc_cccc_cccc_cccc_cccc_cccc_cccc_cccc));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

fn by_pair(user_id: UserId, organization_id: OrganizationId) -> Specification<MembershipRoot> {
    Spec::and([for_user(user_id), for_organization(organization_id)])
}

fn membership() -> MembershipRoot {
    create(CreateInput {
        user_id: USER,
        organization_id: ORG,
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .membership
}

#[tokio::test]
async fn find_one_by_pair_spec_round_trips_an_inserted_membership() {
    let repository = MembershipRepositoryFake::new();
    repository.insert_one(&membership()).await.unwrap();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        Some(membership())
    );
}

#[tokio::test]
async fn insert_is_idempotent_a_second_insert_for_the_same_pk_is_a_no_op() {
    let repository = MembershipRepositoryFake::new();
    repository.insert_one(&membership()).await.unwrap();
    repository.insert_one(&membership()).await.unwrap();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        Some(membership())
    );
}

#[tokio::test]
async fn find_one_returns_null_when_absent() {
    let repository = MembershipRepositoryFake::new();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn delete_removes_the_row_subsequent_find_returns_null() {
    let repository = MembershipRepositoryFake::new();
    repository.insert_one(&membership()).await.unwrap();
    repository.delete_one(USER, ORG).await.unwrap();

    assert_eq!(
        repository.find_one(&by_pair(USER, ORG)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn delete_fails_membership_not_found_when_no_row_exists() {
    let repository = MembershipRepositoryFake::new();

    assert_eq!(
        repository
            .delete_one(USER, ORG)
            .await
            .unwrap_err()
            .into_expected()
            .ok(),
        Some(MembershipMissingError::MembershipNotFound(
            MembershipNotFound {
                user_id: USER,
                organization_id: ORG
            }
        ))
    );
}

#[tokio::test]
async fn only_finds_the_user_org_pair_that_was_inserted_not_a_sibling() {
    let repository = MembershipRepositoryFake::new();
    repository.insert_one(&membership()).await.unwrap();

    assert_eq!(
        repository
            .find_one(&by_pair(OTHER_USER, ORG))
            .await
            .unwrap(),
        None
    );
}
