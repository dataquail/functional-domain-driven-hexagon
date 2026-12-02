use std::collections::HashMap;

use kernel::ddd::{OrganizationId, UserId};
use organization_domain::membership::root_ops::{CreateInput as MembershipInput, create as membership};
use organization_domain::organization::root::OrganizationRoot;
use organization_domain::organization::root_ops::{CreateInput, create, soft_delete};
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::root_ops::{empty, grant_role};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use organization_infrastructure::repositories::membership::repository_live::MembershipRepositoryLive;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use organization_infrastructure::repositories::organization_roles::repository_live::OrganizationRolesRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_my_organizations_handler;
use super::query::{FindMyOrganizationsQuery, MyOrganizationsView};

const ALICE: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

struct Seeded {
    database: database::Database,
    organizations: OrganizationRepositoryLive,
    memberships: MembershipRepositoryLive,
}

fn organization(id: OrganizationId, name: &str) -> OrganizationRoot {
    create(CreateInput {
        id,
        name: name.to_owned(),
        now: NOW,
    })
    .organization
}

impl Seeded {
    async fn new() -> Self {
        let database = integration_database(&[
            "organization.organization_roles",
            "organization.memberships",
            "organization.organizations",
            "user.users",
        ])
        .await;
        seed_user(&database, ALICE.into_uuid(), "alice@example.com").await;
        seed_user(&database, BOB.into_uuid(), "bob@example.com").await;
        Self {
            organizations: OrganizationRepositoryLive::new(database.clone()),
            memberships: MembershipRepositoryLive::new(database.clone()),
            database,
        }
    }

    async fn join(&self, user_id: UserId, organization_id: OrganizationId) {
        self.memberships
            .insert_one(
                &membership(MembershipInput {
                    user_id,
                    organization_id,
                    now: NOW,
                })
                .membership,
            )
            .await
            .unwrap();
    }

    async fn mine(&self) -> MyOrganizationsView {
        find_my_organizations_handler(&self.database, FindMyOrganizationsQuery { user_id: ALICE })
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn returns_only_orgs_the_caller_is_a_member_of() {
    let seeded = Seeded::new().await;
    seeded
        .organizations
        .insert_one(&organization(ACME, "Acme"))
        .await
        .unwrap();
    seeded
        .organizations
        .insert_one(&organization(BETA, "Beta"))
        .await
        .unwrap();
    seeded.join(ALICE, ACME).await;
    seeded.join(BOB, BETA).await;

    let names: Vec<String> = seeded
        .mine()
        .await
        .organizations
        .into_iter()
        .map(|organization| organization.name)
        .collect();
    assert_eq!(names, vec!["Acme".to_owned()]);
}

#[tokio::test]
async fn flags_orgs_where_the_caller_holds_the_admin_role() {
    let seeded = Seeded::new().await;
    seeded
        .organizations
        .insert_one(&organization(ACME, "Acme"))
        .await
        .unwrap();
    seeded
        .organizations
        .insert_one(&organization(BETA, "Beta"))
        .await
        .unwrap();
    seeded.join(ALICE, ACME).await;
    seeded.join(ALICE, BETA).await;
    let granted = grant_role(&empty(ALICE, ACME), Admin, ALICE).unwrap();
    OrganizationRolesRepositoryLive::new(seeded.database.clone())
        .upsert_one(&granted.organization_roles)
        .await
        .unwrap();

    let is_admin_by_name: HashMap<String, bool> = seeded
        .mine()
        .await
        .organizations
        .into_iter()
        .map(|organization| (organization.name, organization.is_admin))
        .collect();
    assert_eq!(
        is_admin_by_name,
        HashMap::from([("Acme".to_owned(), true), ("Beta".to_owned(), false)])
    );
}

#[tokio::test]
async fn returns_an_empty_list_when_the_caller_has_no_memberships() {
    let seeded = Seeded::new().await;

    assert_eq!(seeded.mine().await.organizations, vec![]);
}

#[tokio::test]
async fn hides_soft_deleted_orgs() {
    let seeded = Seeded::new().await;
    let acme = organization(ACME, "Acme");
    seeded.organizations.insert_one(&acme).await.unwrap();
    seeded.join(ALICE, ACME).await;
    seeded
        .organizations
        .update_one(&soft_delete(&acme, NOW).unwrap().organization)
        .await
        .unwrap();

    assert_eq!(seeded.mine().await.organizations, vec![]);
}
