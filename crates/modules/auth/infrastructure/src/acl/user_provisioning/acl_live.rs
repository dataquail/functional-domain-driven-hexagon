use std::sync::Arc;

use async_trait::async_trait;
use auth_domain::ports::acl::user_provisioning_acl::{
    ProvisionError, UserProvisioning, UserProvisioningConflict,
};
use auth_imports::user_access_commands::{
    CreateUserCommand, CreateUserError, CreatedUserId, UserAccessCommands,
};
use auth_imports::user_sign_in_access_queries::{
    FindUserIdByEmailQuery, UserIdByEmail, UserSignInAccessQueries,
};
use cqrs::{BoxFuture, Dispatcher, HandlerResult};
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

pub type CreateUser = Arc<
    dyn Fn(CreateUserCommand) -> BoxFuture<'static, HandlerResult<CreateUserCommand>> + Send + Sync,
>;
pub type FindUserIdByEmail = Arc<
    dyn Fn(FindUserIdByEmailQuery) -> BoxFuture<'static, HandlerResult<FindUserIdByEmailQuery>>
        + Send
        + Sync,
>;

/// The one place auth names the user module's messages. Provisioning is a dispatched command so it
/// joins sign-in's transaction.
pub struct UserProvisioningLive {
    create_user: CreateUser,
    find_user_id_by_email: FindUserIdByEmail,
}

impl UserProvisioningLive {
    pub fn new(
        user_commands: Dispatcher<UserAccessCommands>,
        user_queries: Dispatcher<UserSignInAccessQueries>,
    ) -> Self {
        Self::over(
            Arc::new(move |command| Box::pin(user_commands.execute(command))),
            Arc::new(move |query| Box::pin(user_queries.execute(query))),
        )
    }

    /// Over any answers to the two messages, so a test can stand in for the user module.
    pub fn over(create_user: CreateUser, find_user_id_by_email: FindUserIdByEmail) -> Self {
        Self {
            create_user,
            find_user_id_by_email,
        }
    }
}

#[async_trait]
impl UserProvisioning for UserProvisioningLive {
    #[tracing::instrument(name = "UserProvisioning.provision", skip_all)]
    async fn provision(&self, email: &str) -> Result<UserId, Failure<ProvisionError>> {
        let command = CreateUserCommand {
            email: email.to_owned(),
            country: None,
            street: None,
            postal_code: None,
        };
        let CreatedUserId(user_id) = (self.create_user)(command).await.map_err(|failure| {
            failure.map_expected(|error| match error {
                CreateUserError::UserAlreadyExists(_) => {
                    ProvisionError::UserProvisioningConflict(UserProvisioningConflict {
                        email: email.to_owned(),
                    })
                }
                CreateUserError::PersistenceUnavailable(down) => {
                    ProvisionError::PersistenceUnavailable(down)
                }
            })
        })?;
        Ok(user_id)
    }

    #[tracing::instrument(name = "UserProvisioning.findByEmail", skip_all)]
    async fn find_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserId>, Failure<PersistenceUnavailable>> {
        let UserIdByEmail(user_id) = (self.find_user_id_by_email)(FindUserIdByEmailQuery {
            email: email.to_owned(),
        })
        .await?;
        Ok(user_id)
    }
}
