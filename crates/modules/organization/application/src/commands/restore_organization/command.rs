use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use organization_domain::organization::errors::{
    OrganizationMissingError, OrganizationNotDeleted, OrganizationNotFound,
};
use serde::{Deserialize, Serialize};

/// Clears a soft-deleted organization's tombstone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreOrganizationCommand {
    pub organization_id: OrganizationId,
}

impl Message for RestoreOrganizationCommand {
    type Side = Write;
    const TAG: &'static str = "RestoreOrganizationCommand";
    type Success = ();
    type Failure = RestoreOrganizationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum RestoreOrganizationError {
    #[error(transparent)]
    OrganizationNotFound(OrganizationNotFound),
    #[error(transparent)]
    OrganizationNotDeleted(OrganizationNotDeleted),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<OrganizationNotFound> for RestoreOrganizationError {
    fn from(error: OrganizationNotFound) -> Self {
        Self::OrganizationNotFound(error)
    }
}

impl From<OrganizationNotDeleted> for RestoreOrganizationError {
    fn from(error: OrganizationNotDeleted) -> Self {
        Self::OrganizationNotDeleted(error)
    }
}

impl From<PersistenceUnavailable> for RestoreOrganizationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<OrganizationMissingError> for RestoreOrganizationError {
    fn from(error: OrganizationMissingError) -> Self {
        match error {
            OrganizationMissingError::OrganizationNotFound(inner) => {
                Self::OrganizationNotFound(inner)
            }
            OrganizationMissingError::PersistenceUnavailable(inner) => {
                Self::PersistenceUnavailable(inner)
            }
        }
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable};
    use organization_domain::organization::errors::{OrganizationNotDeleted, OrganizationNotFound};
    use uuid::Uuid;

    use super::{RestoreOrganizationCommand, RestoreOrganizationError};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));

    impl Sample for RestoreOrganizationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for RestoreOrganizationError {
        fn samples() -> Vec<Self> {
            vec![
                OrganizationNotFound {
                    organization_id: ORGANIZATION,
                }
                .into(),
                OrganizationNotDeleted {
                    organization_id: ORGANIZATION,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
