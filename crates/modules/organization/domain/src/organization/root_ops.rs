use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use super::errors::{OrganizationAlreadyDeleted, OrganizationNotDeleted};
use super::events::{OrganizationCreated, OrganizationRestored, OrganizationSoftDeleted};
use super::root::OrganizationRoot;
use super::specification::is_deleted;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<E> {
    pub organization: OrganizationRoot,
    pub events: Vec<E>,
}

pub struct CreateInput {
    pub id: OrganizationId,
    pub name: String,
    pub now: OffsetDateTime,
}

pub fn create(input: CreateInput) -> Outcome<OrganizationCreated> {
    let organization = OrganizationRoot {
        id: input.id,
        name: input.name,
        created_at: input.now,
        updated_at: input.now,
        deleted_at: None,
    };
    let event = OrganizationCreated {
        organization_id: organization.id,
        name: organization.name.clone(),
    };
    Outcome {
        organization,
        events: vec![event],
    }
}

pub fn soft_delete(
    organization: &OrganizationRoot,
    now: OffsetDateTime,
) -> Result<Outcome<OrganizationSoftDeleted>, OrganizationAlreadyDeleted> {
    if is_deleted().is_satisfied_by(organization) {
        return Err(OrganizationAlreadyDeleted {
            organization_id: organization.id,
        });
    }
    Ok(Outcome {
        organization: OrganizationRoot {
            updated_at: now,
            deleted_at: Some(now),
            ..organization.clone()
        },
        events: vec![OrganizationSoftDeleted {
            organization_id: organization.id,
        }],
    })
}

pub fn restore(
    organization: &OrganizationRoot,
    now: OffsetDateTime,
) -> Result<Outcome<OrganizationRestored>, OrganizationNotDeleted> {
    if !is_deleted().is_satisfied_by(organization) {
        return Err(OrganizationNotDeleted {
            organization_id: organization.id,
        });
    }
    Ok(Outcome {
        organization: OrganizationRoot {
            updated_at: now,
            deleted_at: None,
            ..organization.clone()
        },
        events: vec![OrganizationRestored {
            organization_id: organization.id,
        }],
    })
}
