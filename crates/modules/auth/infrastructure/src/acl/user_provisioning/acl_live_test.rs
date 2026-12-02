use std::sync::{Arc, Mutex, PoisonError};

use auth_domain::ports::acl::user_provisioning_acl::{
    ProvisionError, UserProvisioning, UserProvisioningConflict,
};
use auth_imports::user_access_commands::{CreateUserCommand, CreateUserError, CreatedUserId};
use auth_imports::user_access_errors::UserAlreadyExists;
use auth_imports::user_sign_in_access_queries::UserIdByEmail;
use kernel::ddd::{Failure, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::acl_live::{CreateUser, FindUserIdByEmail, UserProvisioningLive};

const USER: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

fn unused_find() -> FindUserIdByEmail {
    Arc::new(|_| Box::pin(async { Ok(UserIdByEmail(None)) }))
}

#[tokio::test]
async fn dispatches_create_user_payload_for_the_email_and_returns_the_new_user_id() {
    let dispatched = Arc::new(Mutex::new(Vec::new()));
    let recorder = Arc::clone(&dispatched);
    let create_user: CreateUser = Arc::new(move |command: CreateUserCommand| {
        recorder
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(command);
        Box::pin(async { Ok(CreatedUserId(USER)) })
    });
    let acl = UserProvisioningLive::over(create_user, unused_find());

    assert_eq!(
        acl.provision("ada@example.com")
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Ok(USER)
    );
    assert_eq!(
        *dispatched.lock().unwrap_or_else(PoisonError::into_inner),
        vec![CreateUserCommand {
            email: "ada@example.com".to_owned(),
            country: None,
            street: None,
            postal_code: None,
        }]
    );
}

#[tokio::test]
async fn maps_the_user_modules_user_already_exists_to_user_provisioning_conflict() {
    let create_user: CreateUser = Arc::new(|command: CreateUserCommand| {
        Box::pin(async move {
            Err(Failure::Expected(CreateUserError::UserAlreadyExists(
                UserAlreadyExists {
                    email: command.email,
                },
            )))
        })
    });
    let acl = UserProvisioningLive::over(create_user, unused_find());

    assert_eq!(
        acl.provision("ada@example.com")
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Err(Some(ProvisionError::UserProvisioningConflict(
            UserProvisioningConflict {
                email: "ada@example.com".to_owned()
            }
        )))
    );
}

#[tokio::test]
async fn asks_the_user_module_for_the_user_registered_under_an_email() {
    let create_user: CreateUser = Arc::new(|_| Box::pin(async { Ok(CreatedUserId(USER)) }));
    let find: FindUserIdByEmail = Arc::new(|query| {
        Box::pin(async move {
            Ok(UserIdByEmail(
                (query.email == "ada@example.com").then_some(USER),
            ))
        })
    });
    let acl = UserProvisioningLive::over(create_user, find);

    assert_eq!(
        acl.find_by_email("ada@example.com")
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Ok(Some(USER))
    );
    assert_eq!(
        acl.find_by_email("bob@example.com")
            .await
            .map_err(|failure| failure.into_expected().ok()),
        Ok(None)
    );
}
