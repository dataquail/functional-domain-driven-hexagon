use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification, UserId};
use user_domain::ports::repositories::user_repository::UserRepository;
use user_domain::user::errors::{
    InsertUserError, UserAlreadyExists, UserMissingError, UserNotFound,
};
use user_domain::user::root::UserRoot;

/// In-memory `UserRepository` for use-case tests; each instance has its own store. Enforces the
/// unique email the live table does.
#[derive(Default)]
pub struct UserRepositoryFake {
    store: Mutex<HashMap<UserId, UserRoot>>,
}

impl UserRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> std::sync::MutexGuard<'_, HashMap<UserId, UserRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl UserRepository for UserRepositoryFake {
    async fn insert_one(&self, user: &UserRoot) -> Result<(), Failure<InsertUserError>> {
        let mut store = self.store();
        if store.values().any(|stored| stored.email == user.email) {
            return Err(InsertUserError::from(UserAlreadyExists {
                email: user.email.clone(),
            })
            .into());
        }
        store.insert(user.id, user.clone());
        Ok(())
    }

    async fn update_one(&self, user: &UserRoot) -> Result<(), Failure<UserMissingError>> {
        let mut store = self.store();
        let Some(stored) = store.get_mut(&user.id) else {
            return Err(UserMissingError::from(UserNotFound { user_id: user.id }).into());
        };
        *stored = user.clone();
        Ok(())
    }

    async fn delete_one(&self, id: UserId) -> Result<(), Failure<UserMissingError>> {
        match self.store().remove(&id) {
            Some(_) => Ok(()),
            None => Err(UserMissingError::from(UserNotFound { user_id: id }).into()),
        }
    }

    async fn find_one(
        &self,
        spec: &Specification<UserRoot>,
    ) -> Result<Option<UserRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|user| spec.is_satisfied_by(user))
            .cloned())
    }
}
