use kernel::ddd::{OrganizationId, UserId};
use organization_domain::organization::root_ops::{CreateInput, create};
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::root_ops::{empty, grant_role};
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use organization_infrastructure::repositories::organization_roles::repository_live::OrganizationRolesRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_user_organization_roles_handler;
use super::policy_query::{FindUserOrganizationRolesQuery, UserOrganizationRolesView};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ISSUER: UserId = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

async fn database() -> database::Database {
    let database = integration_database(&[
        "organization.organization_roles",
        "organization.organizations",
        "user.users",
    ])
    .await;
    seed_user(&database, USER.into_uuid(), "alice@example.com").await;
    seed_user(&database, ISSUER.into_uuid(), "admin@example.com").await;
    OrganizationRepositoryLive::new(database.clone())
        .insert_one(
            &create(CreateInput {
                id: ORG,
                name: "Acme".to_owned(),
                now: datetime!(2026-01-01 00:00 UTC),
            })
            .organization,
        )
        .await
        .unwrap();
    database
}

async fn roles(database: &database::Database) -> UserOrganizationRolesView {
    find_user_organization_roles_handler(
        database,
        FindUserOrganizationRolesQuery {
            user_id: USER,
            organization_id: ORG,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn returns_an_empty_roles_array_for_a_user_org_with_none_granted() {
    let database = database().await;

    assert_eq!(
        roles(&database).await,
        UserOrganizationRolesView {
            user_id: USER,
            organization_id: ORG,
            roles: vec![]
        }
    );
}

#[tokio::test]
async fn returns_the_granted_roles_projected_to_bare_role_names() {
    let database = database().await;
    let granted = grant_role(&empty(USER, ORG), Admin, ISSUER).unwrap();
    OrganizationRolesRepositoryLive::new(database.clone())
        .upsert_one(&granted.organization_roles)
        .await
        .unwrap();

    assert_eq!(roles(&database).await.roles, vec!["admin".to_owned()]);
}
