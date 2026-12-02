use kernel::ddd::UserId;

use super::errors::{AlreadyHasRole, DoesNotHaveRole};
use super::events::{RoleGranted, RoleRevoked};
use super::role_value_object::RoleValueObject;
use super::root::RolesRoot;
use super::specification::has_role;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<E> {
    pub roles: RolesRoot,
    pub events: Vec<E>,
}

/// The "no roles yet" aggregate a grant starts from when the repository found no rows.
pub fn empty(user_id: UserId) -> RolesRoot {
    RolesRoot {
        user_id,
        roles: Vec::new(),
    }
}

pub fn grant(
    aggregate: &RolesRoot,
    role: RoleValueObject,
) -> Result<Outcome<RoleGranted>, AlreadyHasRole> {
    if has_role(role)(aggregate) {
        return Err(AlreadyHasRole {
            user_id: aggregate.user_id,
            role,
        });
    }

    let mut roles = aggregate.roles.clone();
    roles.push(role);

    Ok(Outcome {
        roles: RolesRoot {
            user_id: aggregate.user_id,
            roles,
        },
        events: vec![RoleGranted {
            user_id: aggregate.user_id,
            role,
        }],
    })
}

pub fn revoke(
    aggregate: &RolesRoot,
    role: RoleValueObject,
) -> Result<Outcome<RoleRevoked>, DoesNotHaveRole> {
    if !has_role(role)(aggregate) {
        return Err(DoesNotHaveRole {
            user_id: aggregate.user_id,
            role,
        });
    }

    Ok(Outcome {
        roles: RolesRoot {
            user_id: aggregate.user_id,
            roles: aggregate
                .roles
                .iter()
                .copied()
                .filter(|held| *held != role)
                .collect(),
        },
        events: vec![RoleRevoked {
            user_id: aggregate.user_id,
            role,
        }],
    })
}
