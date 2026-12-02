use kernel::ddd::{OrganizationId, Spec, Specification, UserId};
use organization_domain::organization_roles::issued_role_value_object::IssuedRoleValueObject;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::root::OrganizationRolesRoot;
use organization_domain::organization_roles::root_ops::{empty, grant_role};
use organization_domain::organization_roles::specification::{for_organization, for_user};
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::repository_fake::OrganizationRolesRepositoryFake;

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ISSUED_BY: UserId = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));

fn for_pair() -> Specification<OrganizationRolesRoot> {
    Spec::and([for_user(USER), for_organization(ORG)])
}

#[tokio::test]
async fn find_one_returns_null_for_a_previously_unseen_user_org_pair() {
    let repository = OrganizationRolesRepositoryFake::new();

    assert_eq!(repository.find_one(&for_pair()).await.unwrap(), None);
}

#[tokio::test]
async fn round_trips_a_saved_aggregate_via_find_one() {
    let repository = OrganizationRolesRepositoryFake::new();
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
