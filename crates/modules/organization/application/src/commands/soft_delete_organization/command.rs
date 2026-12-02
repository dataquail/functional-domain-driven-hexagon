use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use organization_domain::organization::errors::{
    OrganizationAlreadyDeleted, OrganizationMissingError, OrganizationNotFound,
};
use serde::{Deserialize, Serialize};

/// Tombstones an organization; restoring it is possible.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SoftDeleteOrganizationCommand {
    pub organization_id: OrganizationId,
}

impl Message for SoftDeleteOrganizationCommand {
    type Side = Write;
    const TAG: &'static str = "SoftDeleteOrganizationCommand";
    type Success = ();
    type Failure = SoftDeleteOrganizationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum SoftDeleteOrganizationError {
    #[error(transparent)]
    OrganizationNotFound(OrganizationNotFound),
    #[error(transparent)]
    OrganizationAlreadyDeleted(OrganizationAlreadyDeleted),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<OrganizationNotFound> for SoftDeleteOrganizationError {
    fn from(error: OrganizationNotFound) -> Self {
        Self::OrganizationNotFound(error)
    }
}

impl From<OrganizationAlreadyDeleted> for SoftDeleteOrganizationError {
    fn from(error: OrganizationAlreadyDeleted) -> Self {
        Self::OrganizationAlreadyDeleted(error)
    }
}

impl From<PersistenceUnavailable> for SoftDeleteOrganizationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

impl From<OrganizationMissingError> for SoftDeleteOrganizationError {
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
    use organization_domain::organization::errors::{
        OrganizationAlreadyDeleted, OrganizationNotFound,
    };
    use uuid::Uuid;

    use super::{SoftDeleteOrganizationCommand, SoftDeleteOrganizationError};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));

    impl Sample for SoftDeleteOrganizationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                organization_id: ORGANIZATION,
            }]
        }
    }

    impl Sample for SoftDeleteOrganizationError {
        fn samples() -> Vec<Self> {
            vec![
                OrganizationNotFound {
                    organization_id: ORGANIZATION,
                }
                .into(),
                OrganizationAlreadyDeleted {
                    organization_id: ORGANIZATION,
                }
                .into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
