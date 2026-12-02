use database::Database;
use kernel::ddd::{OrganizationId, Spec, Specification, UserId};
use organization_domain::organization_roles::issued_role_value_object::IssuedRoleValueObject;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::root::OrganizationRolesRoot;
use organization_domain::organization_roles::root_ops::{empty, grant_role, revoke_role};
use organization_domain::organization_roles::specification::{for_organization, for_user};
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use uuid::Uuid;

use super::repository_live::OrganizationRolesRepositoryLive;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ISSUED_BY: UserId = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));

fn for_pair() -> Specification<OrganizationRolesRoot> {
    Spec::and([for_user(USER), for_organization(ORG)])
}

/// The roles table references the member and the issuer, both users, and the organization.
async fn repository() -> OrganizationRolesRepositoryLive {
    let database = integration_database(&[
        "organization.organization_roles",
        "organization.organizations",
        "user.users",
    ])
    .await;
    seed_user(&database, USER.into_uuid(), "alice@example.com").await;
    seed_user(&database, ISSUED_BY.into_uuid(), "admin@example.com").await;
    seed_organization(&database).await;
    OrganizationRolesRepositoryLive::new(database)
}

async fn seed_organization(database: &Database) {
    database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), NULL)"#,
            &[&ORG.into_uuid()],
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn find_one_returns_null_when_no_rows_exist_the_empty_case_is_the_callers() {
    let repository = repository().await;

    assert_eq!(repository.find_one(&for_pair()).await.unwrap(), None);
}

#[tokio::test]
async fn persists_granted_roles_with_the_issued_by_audit_and_round_trips() {
    let repository = repository().await;
    let granted = grant_role(&empty(USER, ORG), Admin, ISSUED_BY).unwrap();
    repository
        .upsert_one(&granted.organization_roles)
        .await
        .unwrap();

    let fetched = repository.find_one(&for_pair()).await.unwrap().unwrap();
    assert_eq!(
        fetched.roles,
        vec![IssuedRoleValueObject {
            role: Admin,
            issued_by: ISSUED_BY
        }]
    );
}

#[tokio::test]
async fn replaces_existing_rows_when_an_aggregate_revokes_a_role() {
    let repository = repository().await;
    let granted = grant_role(&empty(USER, ORG), Admin, ISSUED_BY).unwrap();
    repository
        .upsert_one(&granted.organization_roles)
        .await
        .unwrap();
    let revoked = revoke_role(&granted.organization_roles, Admin).unwrap();
    repository
        .upsert_one(&revoked.organization_roles)
        .await
        .unwrap();

    assert_eq!(repository.find_one(&for_pair()).await.unwrap(), None);
}
