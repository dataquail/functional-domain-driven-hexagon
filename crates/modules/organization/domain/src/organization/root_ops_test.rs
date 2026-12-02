use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::errors::{OrganizationAlreadyDeleted, OrganizationNotDeleted};
use super::events::{OrganizationCreated, OrganizationRestored, OrganizationSoftDeleted};
use super::root::OrganizationRoot;
use super::root_ops::{CreateInput, create, restore, soft_delete};

const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const LATER: OffsetDateTime = datetime!(2026-02-01 00:00 UTC);

fn id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn seed() -> OrganizationRoot {
    create(CreateInput {
        id: id(),
        name: "Acme".to_owned(),
        now: NOW,
    })
    .organization
}

#[test]
fn create_sets_id_name_timestamps_deleted_at_is_none() {
    let organization = seed();

    assert_eq!(organization.id, id());
    assert_eq!(organization.name, "Acme");
    assert_eq!(organization.created_at, NOW);
    assert_eq!(organization.updated_at, NOW);
    assert_eq!(organization.deleted_at, None);
}

#[test]
fn create_emits_organization_created() {
    let outcome = create(CreateInput {
        id: id(),
        name: "Acme".to_owned(),
        now: NOW,
    });

    assert_eq!(
        outcome.events,
        vec![OrganizationCreated {
            organization_id: id(),
            name: "Acme".to_owned()
        }]
    );
}

#[test]
fn soft_delete_sets_deleted_at_and_updated_at_emits_organization_soft_deleted() {
    let outcome = soft_delete(&seed(), LATER).unwrap();

    assert_eq!(outcome.organization.deleted_at, Some(LATER));
    assert_eq!(outcome.organization.updated_at, LATER);
    assert_eq!(
        outcome.events,
        vec![OrganizationSoftDeleted {
            organization_id: id()
        }]
    );
}

#[test]
fn soft_delete_fails_organization_already_deleted_when_the_org_is_already_soft_deleted() {
    let first = soft_delete(&seed(), LATER).unwrap();

    assert_eq!(
        soft_delete(&first.organization, LATER),
        Err(OrganizationAlreadyDeleted {
            organization_id: id()
        })
    );
}

#[test]
fn restore_clears_deleted_at_and_emits_organization_restored() {
    let deleted = soft_delete(&seed(), LATER).unwrap().organization;

    let restored = restore(&deleted, LATER).unwrap();

    assert_eq!(restored.organization.deleted_at, None);
    assert_eq!(
        restored.events,
        vec![OrganizationRestored {
            organization_id: id()
        }]
    );
}

#[test]
fn restore_fails_organization_not_deleted_when_the_org_isnt_deleted() {
    assert_eq!(
        restore(&seed(), LATER),
        Err(OrganizationNotDeleted {
            organization_id: id()
        })
    );
}
