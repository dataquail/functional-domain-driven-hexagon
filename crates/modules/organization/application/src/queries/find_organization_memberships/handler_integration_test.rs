use std::collections::{HashMap, HashSet};

use kernel::ddd::{OrganizationId, UserId};
use organization_domain::membership::root_ops::{CreateInput as MembershipInput, create as membership};
use organization_domain::organization::root_ops::{CreateInput, create};
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject::Admin;
use organization_domain::organization_roles::root_ops::{empty, grant_role};
use organization_domain::ports::acl::users_lookup_acl::UserLookupView;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use organization_infrastructure::acl::users_lookup::acl_fake::UsersLookupFake;
use organization_infrastructure::repositories::membership::repository_live::MembershipRepositoryLive;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use organization_infrastructure::repositories::organization_roles::repository_live::OrganizationRolesRepositoryLive;
use pretty_assertions::assert_eq;
use test_support::integration::{integration_database, seed_user};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_organization_memberships_handler;
use super::query::{FindOrganizationMembershipsQuery, OrganizationMemberView};

const ORG_A: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG_B: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const USER_A: UserId = UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const USER_B: UserId = UserId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));
const USER_C: UserId = UserId::new(Uuid::from_u128(0xcccc_cccc_cccc_cccc_cccc_cccc_cccc_cccc));
const ORPHANED: UserId = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
const ISSUER: UserId = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9990));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

/// The membership and role reads hit the real database; emails come through the `UsersLookup`
/// port, served here by its fake, which knows every user but the orphaned one.
struct Seeded {
    database: database::Database,
    users_lookup: UsersLookupFake,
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
        for (id, email) in [
            (USER_A, "a@example.com"),
            (USER_B, "b@example.com"),
            (USER_C, "c@example.com"),
            (ORPHANED, "orphan@example.com"),
            (ISSUER, "issuer@example.com"),
        ] {
            seed_user(&database, id.into_uuid(), email).await;
        }
        let organizations = OrganizationRepositoryLive::new(database.clone());
        for (id, name) in [(ORG_A, "Acme"), (ORG_B, "Beta")] {
            organizations
                .insert_one(
                    &create(CreateInput {
                        id,
                        name: name.to_owned(),
                        now: NOW,
                    })
                    .organization,
                )
                .await
                .unwrap();
        }
        let users_lookup = UsersLookupFake::new(
            [
                (USER_A, "a@example.com"),
                (USER_B, "b@example.com"),
                (USER_C, "c@example.com"),
            ]
            .map(|(user_id, email)| UserLookupView {
                user_id,
                email: email.to_owned(),
            }),
        );
        Self {
            database,
            users_lookup,
        }
    }

    async fn seed_member(&self, user_id: UserId, organization_id: OrganizationId) {
        MembershipRepositoryLive::new(self.database.clone())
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

    async fn seed_admin(&self, user_id: UserId, organization_id: OrganizationId) {
        let granted = grant_role(&empty(user_id, organization_id), Admin, ISSUER).unwrap();
        OrganizationRolesRepositoryLive::new(self.database.clone())
            .upsert_one(&granted.organization_roles)
            .await
            .unwrap();
    }

    async fn members(&self, organization_id: OrganizationId) -> Vec<OrganizationMemberView> {
        find_organization_memberships_handler(
            &self.database,
            &self.users_lookup,
            FindOrganizationMembershipsQuery { organization_id },
        )
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn returns_only_the_requested_orgs_members_enriched_with_email() {
    let seeded = Seeded::new().await;
    seeded.seed_member(USER_A, ORG_A).await;
    seeded.seed_member(USER_B, ORG_A).await;
    seeded.seed_member(USER_C, ORG_B).await;

    let emails: HashSet<String> = seeded
        .members(ORG_A)
        .await
        .into_iter()
        .map(|member| member.email)
        .collect();
    assert_eq!(
        emails,
        HashSet::from(["a@example.com".to_owned(), "b@example.com".to_owned()])
    );
}

#[tokio::test]
async fn flags_admins_via_is_admin_and_leaves_plain_members_false() {
    let seeded = Seeded::new().await;
    seeded.seed_member(USER_A, ORG_A).await;
    seeded.seed_member(USER_B, ORG_A).await;
    seeded.seed_admin(USER_A, ORG_A).await;

    let is_admin_by_user: HashMap<UserId, bool> = seeded
        .members(ORG_A)
        .await
        .into_iter()
        .map(|member| (member.user_id, member.is_admin))
        .collect();
    assert_eq!(
        is_admin_by_user,
        HashMap::from([(USER_A, true), (USER_B, false)])
    );
}

#[tokio::test]
async fn returns_empty_when_the_org_has_no_members() {
    let seeded = Seeded::new().await;

    assert_eq!(seeded.members(ORG_A).await, vec![]);
}

#[tokio::test]
async fn skips_members_whose_user_record_is_missing_from_the_lookup() {
    let seeded = Seeded::new().await;
    seeded.seed_member(USER_A, ORG_A).await;
    seeded.seed_member(ORPHANED, ORG_A).await;

    let ids: Vec<UserId> = seeded
        .members(ORG_A)
        .await
        .into_iter()
        .map(|member| member.user_id)
        .collect();
    assert_eq!(ids, vec![USER_A]);
}
