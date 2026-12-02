use auth_domain::auth_identity::errors::{IdentityEmailAlreadyRegistered, IdentityMissingEmail};
use auth_domain::session::id::SessionId;
use cqrs::{Message, Write};
use kernel::ddd::{PersistenceUnavailable, UserId};
use serde::{Deserialize, Serialize};

/// From the OIDC callback: the issuer's `subject`, the signed-in email and whether the issuer
/// verified it, and the session TTLs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInCommand {
    pub subject: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub ttl_seconds: i64,
    pub absolute_ttl_seconds: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInResult {
    pub session_id: SessionId,
    pub user_id: UserId,
}

impl Message for SignInCommand {
    type Side = Write;
    const TAG: &'static str = "SignInCommand";
    type Success = SignInResult;
    type Failure = SignInError;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "_tag")]
pub enum SignInError {
    #[error(transparent)]
    IdentityMissingEmail(IdentityMissingEmail),
    #[error(transparent)]
    IdentityEmailAlreadyRegistered(IdentityEmailAlreadyRegistered),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<PersistenceUnavailable> for SignInError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}

#[cfg(any(test, feature = "testing"))]
mod samples {
    use auth_domain::auth_identity::errors::{
        IdentityEmailAlreadyRegistered, IdentityMissingEmail,
    };
    use auth_domain::session::id::SessionId;
    use cqrs::testing::Sample;
    use kernel::ddd::{PersistenceUnavailable, UserId};
    use uuid::Uuid;

    use super::{SignInCommand, SignInError, SignInResult};

    impl Sample for SignInCommand {
        fn samples() -> Vec<Self> {
            vec![
                Self {
                    subject: "identity-sub".to_owned(),
                    email: Some("ada@example.com".to_owned()),
                    email_verified: true,
                    ttl_seconds: 3600,
                    absolute_ttl_seconds: 43200,
                },
                Self {
                    subject: "identity-sub".to_owned(),
                    email: None,
                    email_verified: false,
                    ttl_seconds: 3600,
                    absolute_ttl_seconds: 43200,
                },
            ]
        }
    }

    impl Sample for SignInResult {
        fn samples() -> Vec<Self> {
            vec![Self {
                session_id: SessionId::new(Uuid::from_u128(1)),
                user_id: UserId::new(Uuid::from_u128(2)),
            }]
        }
    }

    impl Sample for SignInError {
        fn samples() -> Vec<Self> {
            vec![
                Self::IdentityMissingEmail(IdentityMissingEmail {
                    subject: "identity-sub".to_owned(),
                }),
                Self::IdentityEmailAlreadyRegistered(IdentityEmailAlreadyRegistered {
                    email: "ada@example.com".to_owned(),
                }),
                PersistenceUnavailable::new("connection refused").into(),
            ]
        }
    }
}
