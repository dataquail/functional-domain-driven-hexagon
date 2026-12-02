use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use auth_domain::api_token::errors::{ApiTokenMissingError, ApiTokenNotFound};
use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};
use time::OffsetDateTime;

/// In-memory `ApiTokenRepository`; mirrors the live soft-revoke and active-only writes.
#[derive(Default)]
pub struct ApiTokenRepositoryFake {
    store: Mutex<HashMap<ApiTokenId, ApiTokenRoot>>,
}

impl ApiTokenRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<ApiTokenId, ApiTokenRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn active(&self, id: ApiTokenId) -> Result<ApiTokenRoot, Failure<ApiTokenMissingError>> {
        self.store()
            .get(&id)
            .filter(|token| token.revoked_at.is_none())
            .cloned()
            .ok_or_else(|| ApiTokenMissingError::from(ApiTokenNotFound {}).into())
    }
}

#[async_trait]
impl ApiTokenRepository for ApiTokenRepositoryFake {
    async fn insert_one(
        &self,
        token: &ApiTokenRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store().insert(token.id, token.clone());
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Option<ApiTokenRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|token| spec.is_satisfied_by(token))
            .cloned())
    }

    async fn find_many(
        &self,
        spec: &Specification<ApiTokenRoot>,
    ) -> Result<Vec<ApiTokenRoot>, Failure<PersistenceUnavailable>> {
        let mut found: Vec<ApiTokenRoot> = self
            .store()
            .values()
            .filter(|token| spec.is_satisfied_by(token))
            .cloned()
            .collect();
        found.sort_by_key(|token| std::cmp::Reverse(token.created_at));
        Ok(found)
    }

    async fn delete_one(&self, id: ApiTokenId) -> Result<(), Failure<ApiTokenMissingError>> {
        let token = self.active(id)?;
        self.store().insert(
            id,
            ApiTokenRoot {
                revoked_at: Some(OffsetDateTime::now_utc()),
                ..token
            },
        );
        Ok(())
    }

    async fn update_one(&self, token: &ApiTokenRoot) -> Result<(), Failure<ApiTokenMissingError>> {
        let stored = self.active(token.id)?;
        self.store().insert(
            token.id,
            ApiTokenRoot {
                last_used_at: token.last_used_at,
                ..stored
            },
        );
        Ok(())
    }
}
