use kernel::ddd::UserId;
use serde::{Deserialize, Serialize};

use super::role_value_object::RoleValueObject;

/// A role can be granted only once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("AlreadyHasRole: user {user_id} already holds {role}")]
pub struct AlreadyHasRole {
    pub user_id: UserId,
    pub role: RoleValueObject,
}

impl AlreadyHasRole {
    pub const TAG: &'static str = "AlreadyHasRole";
}

/// Only a role currently held can be revoked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("DoesNotHaveRole: user {user_id} does not hold {role}")]
pub struct DoesNotHaveRole {
    pub user_id: UserId,
    pub role: RoleValueObject,
}

impl DoesNotHaveRole {
    pub const TAG: &'static str = "DoesNotHaveRole";
}

/// The actor of a grant cannot be its target. A command-level invariant: the aggregate carries
/// no actor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("CannotPromoteSelf: user {user_id} cannot grant themselves a role")]
pub struct CannotPromoteSelf {
    pub user_id: UserId,
}

impl CannotPromoteSelf {
    pub const TAG: &'static str = "CannotPromoteSelf";
}
