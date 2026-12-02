use cqrs::{Message, Write};
use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
use serde::{Deserialize, Serialize};

/// Creates an organization owned by its creator: the organization, the creator's membership and their `admin` role, in one transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrganizationCommand {
    pub name: String,
    pub actor_user_id: UserId,
}

/// The new organization's id, on the wire as the bare id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CreatedOrganizationId(pub OrganizationId);

impl Message for CreateOrganizationCommand {
    type Side = Write;
    const TAG: &'static str = "CreateOrganizationCommand";
    type Success = CreatedOrganizationId;
    type Failure = CreateOrganizationError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum CreateOrganizationError {
    #[error(transparent)]
    SuperAdminCannotOwnOrganization(SuperAdminCannotOwnOrganization),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<SuperAdminCannotOwnOrganization> for CreateOrganizationError {
    fn from(error: SuperAdminCannotOwnOrganization) -> Self {
        Self::SuperAdminCannotOwnOrganization(error)
    }
}

impl From<PersistenceUnavailable> for CreateOrganizationError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use cqrs::testing::Sample;
    use kernel::ddd::{OrganizationId, PersistenceUnavailable, UserId};
    use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
    use uuid::Uuid;

    use super::{CreateOrganizationCommand, CreateOrganizationError, CreatedOrganizationId};

    const ORGANIZATION: OrganizationId = OrganizationId::new(Uuid::from_u128(2));
    const USER: UserId = UserId::new(Uuid::from_u128(1));

    impl Sample for CreateOrganizationCommand {
        fn samples() -> Vec<Self> {
            vec![Self {
                name: "Acme".to_owned(),
                actor_user_id: USER,
            }]
        }
    }

    impl Sample for CreatedOrganizationId {
        fn samples() -> Vec<Self> {
            vec![Self(ORGANIZATION)]
        }
    }

    impl Sample for CreateOrganizationError {
        fn samples() -> Vec<Self> {
            vec![
                SuperAdminCannotOwnOrganization { user_id: USER }.into(),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
