use cqrs::testing::RecordingEventBus;
use kernel::ddd::OrganizationId;
use kernel::testing::FixedClock;
use organization_domain::organization::errors::OrganizationNotFound;
use organization_domain::organization::events::OrganizationSoftDeleted;
use organization_domain::organization::root::OrganizationRoot;
use organization_domain::organization::root_ops::{CreateInput, create, soft_delete};
use organization_domain::organization::specification::with_id;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_infrastructure::repositories::organization::repository_fake::OrganizationRepositoryFake;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{SoftDeleteOrganizationCommand, SoftDeleteOrganizationError};
use super::handler::soft_delete_organization_handler;

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

fn active() -> OrganizationRoot {
    create(CreateInput {
        id: ORG,
        name: "Acme".to_owned(),
        now: NOW,
    })
    .organization
}

struct Harness {
    organizations: OrganizationRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            organizations: OrganizationRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn soft_delete(&self) -> Result<(), SoftDeleteOrganizationError> {
        soft_delete_organization_handler(
            &self.organizations,
            &self.events.bus(),
            &self.unit_of_work,
            &FixedClock::at(NOW),
            SoftDeleteOrganizationCommand {
                organization_id: ORG,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn tombstones_the_org_and_publishes_organization_soft_deleted() {
    let harness = Harness::new();
    harness.organizations.insert_one(&active()).await.unwrap();

    harness.soft_delete().await.unwrap();

    let stored = harness
        .organizations
        .find_one(&with_id(ORG))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.deleted_at, Some(NOW));
    assert_eq!(
        harness.events.of_type::<OrganizationSoftDeleted>(),
        vec![OrganizationSoftDeleted {
            organization_id: ORG
        }]
    );
}

#[tokio::test]
async fn fails_organization_not_found_when_the_org_doesnt_exist() {
    let harness = Harness::new();

    assert_eq!(
        harness.soft_delete().await,
        Err(OrganizationNotFound {
            organization_id: ORG
        }
        .into())
    );
}

#[tokio::test]
async fn fails_organization_not_found_when_the_org_is_already_soft_deleted() {
    let harness = Harness::new();
    let deleted = soft_delete(&active(), NOW).unwrap().organization;
    harness.organizations.insert_one(&deleted).await.unwrap();

    assert_eq!(
        harness.soft_delete().await,
        Err(OrganizationNotFound {
            organization_id: ORG
        }
        .into())
    );
}
