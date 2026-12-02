use auth_domain::auth_identity::errors::{IdentityEmailAlreadyRegistered, IdentityMissingEmail};
use auth_domain::auth_identity::root::AuthIdentityRoot;
use auth_domain::auth_identity::specification::by_subject;
use auth_domain::ports::acl::user_provisioning_acl::{ProvisionError, UserProvisioning};
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::id::SessionId;
use auth_domain::session::root_ops::{CreateInput, create};
use cqrs::{Failure, HandlerResult};
use kernel::ddd::UserId;
use kernel::ports::{Clock, Crypto};
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{SignInCommand, SignInError, SignInResult};

const IDENTITY_PROVIDER: &str = "better-auth";

pub struct SignInDependencies<'a> {
    pub identities: &'a dyn AuthIdentityRepository,
    pub sessions: &'a dyn SessionRepository,
    pub provisioning: &'a dyn UserProvisioning,
    pub unit_of_work: &'a UnitOfWork,
    pub clock: &'a dyn Clock,
    pub crypto: &'a dyn Crypto,
}

/// An unknown subject: linked to the user already registered under its email when the issuer
/// verified that email, else provisioned a new user.
async fn link_new_identity(
    deps: &SignInDependencies<'_>,
    command: &SignInCommand,
) -> Result<UserId, Failure<SignInError>> {
    let Some(email) = command.email.clone() else {
        return Err(SignInError::IdentityMissingEmail(IdentityMissingEmail {
            subject: command.subject.clone(),
        })
        .into());
    };
    let existing = if command.email_verified {
        deps.provisioning
            .find_by_email(&email)
            .await
            .map_err(|failure| failure.map_expected(SignInError::from))?
    } else {
        None
    };
    let user_id = match existing {
        Some(user_id) => user_id,
        None => deps
            .provisioning
            .provision(&email)
            .await
            .map_err(|failure| {
                failure.map_expected(|error| match error {
                    ProvisionError::UserProvisioningConflict(conflict) => {
                        SignInError::IdentityEmailAlreadyRegistered(
                            IdentityEmailAlreadyRegistered {
                                email: conflict.email,
                            },
                        )
                    }
                    ProvisionError::PersistenceUnavailable(down) => down.into(),
                })
            })?,
    };
    deps.identities
        .insert_one(&AuthIdentityRoot {
            subject: command.subject.clone(),
            user_id,
            provider: IDENTITY_PROVIDER.to_owned(),
        })
        .await
        .map_err(|failure| failure.map_expected(SignInError::from))?;
    Ok(user_id)
}

#[tracing::instrument(name = "signInHandler", skip_all, fields(user.id))]
pub async fn sign_in_handler(
    deps: SignInDependencies<'_>,
    command: SignInCommand,
) -> HandlerResult<SignInCommand> {
    async {
        let identity = deps
            .identities
            .find_one(&by_subject(command.subject.clone()))
            .await
            .map_err(|failure| failure.map_expected(SignInError::from))?;
        let user_id = match identity {
            Some(found) => found.user_id,
            None => link_new_identity(&deps, &command).await?,
        };
        let session_id = SessionId::new(deps.crypto.random_uuid_v4());
        let session = create(CreateInput {
            id: session_id,
            user_id,
            subject: command.subject.clone(),
            now: deps.clock.now(),
            ttl_seconds: command.ttl_seconds,
            absolute_ttl_seconds: command.absolute_ttl_seconds,
        });
        deps.sessions
            .insert_one(&session)
            .await
            .map_err(|failure| failure.map_expected(SignInError::from))?;
        tracing::Span::current().record("user.id", user_id.to_string());
        Ok(SignInResult {
            session_id,
            user_id,
        })
    }
    .with_unit_of_work(deps.unit_of_work)
    .await
}
