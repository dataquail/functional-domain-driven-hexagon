use kernel::ddd::{OrganizationId, UserId};

use super::errors::{AlreadyHasOrganizationRole, DoesNotHaveOrganizationRole};
use super::events::{OrganizationRoleGranted, OrganizationRoleRevoked};
use super::issued_role_value_object::IssuedRoleValueObject;
use super::organization_role_value_object::OrganizationRoleValueObject;
use super::root::OrganizationRolesRoot;
use super::specification::has_role;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<E> {
    pub organization_roles: OrganizationRolesRoot,
    pub events: Vec<E>,
}

/// The "no roles yet" aggregate a command starts from when the repository finds no rows.
pub fn empty(user_id: UserId, organization_id: OrganizationId) -> OrganizationRolesRoot {
    OrganizationRolesRoot {
        user_id,
        organization_id,
        roles: Vec::new(),
    }
}

pub fn grant_role(
    aggregate: &OrganizationRolesRoot,
    role: OrganizationRoleValueObject,
    issued_by: UserId,
) -> Result<Outcome<OrganizationRoleGranted>, AlreadyHasOrganizationRole> {
    if has_role(role)(aggregate) {
        return Err(AlreadyHasOrganizationRole {
            user_id: aggregate.user_id,
            organization_id: aggregate.organization_id,
            role,
        });
    }
    let mut roles = aggregate.roles.clone();
    roles.push(IssuedRoleValueObject { role, issued_by });
    Ok(Outcome {
        organization_roles: OrganizationRolesRoot {
            roles,
            ..aggregate.clone()
        },
        events: vec![OrganizationRoleGranted {
            user_id: aggregate.user_id,
            organization_id: aggregate.organization_id,
            role,
            issued_by,
        }],
    })
}

pub fn revoke_role(
    aggregate: &OrganizationRolesRoot,
    role: OrganizationRoleValueObject,
) -> Result<Outcome<OrganizationRoleRevoked>, DoesNotHaveOrganizationRole> {
    if !has_role(role)(aggregate) {
        return Err(DoesNotHaveOrganizationRole {
            user_id: aggregate.user_id,
            organization_id: aggregate.organization_id,
            role,
        });
    }
    Ok(Outcome {
        organization_roles: OrganizationRolesRoot {
            roles: aggregate
                .roles
                .iter()
                .filter(|issued| issued.role != role)
                .cloned()
                .collect(),
            ..aggregate.clone()
        },
        events: vec![OrganizationRoleRevoked {
            user_id: aggregate.user_id,
            organization_id: aggregate.organization_id,
            role,
        }],
    })
}
