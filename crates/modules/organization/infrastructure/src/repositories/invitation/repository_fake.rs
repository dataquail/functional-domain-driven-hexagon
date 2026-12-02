use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, InvitationId, PersistenceUnavailable, Specification};
use organization_domain::invitation::errors::{InvitationMissingError, InvitationNotFound};
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;

/// In-memory `InvitationRepository`; reads newest first, like the live table.
#[derive(Default)]
pub struct InvitationRepositoryFake {
    store: Mutex<HashMap<InvitationId, InvitationRoot>>,
}

impl InvitationRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<InvitationId, InvitationRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn matching(&self, spec: &Specification<InvitationRoot>) -> Vec<InvitationRoot> {
        let mut found: Vec<InvitationRoot> = self
            .store()
            .values()
            .filter(|invitation| spec.is_satisfied_by(invitation))
            .cloned()
            .collect();
        found.sort_by_key(|invitation| Reverse(invitation.created_at));
        found
    }
}

#[async_trait]
impl InvitationRepository for InvitationRepositoryFake {
    async fn insert_one(
        &self,
        invitation: &InvitationRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store().insert(invitation.id, invitation.clone());
        Ok(())
    }

    async fn update_one(
        &self,
        invitation: &InvitationRoot,
    ) -> Result<(), Failure<InvitationMissingError>> {
        let mut store = self.store();
        let Some(stored) = store.get_mut(&invitation.id) else {
            return Err(InvitationMissingError::from(InvitationNotFound {
                invitation_id: invitation.id,
            })
            .into());
        };
        *stored = invitation.clone();
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<InvitationRoot>,
    ) -> Result<Option<InvitationRoot>, Failure<PersistenceUnavailable>> {
        Ok(self.matching(spec).into_iter().next())
    }

    async fn find_many(
        &self,
        spec: &Specification<InvitationRoot>,
    ) -> Result<Vec<InvitationRoot>, Failure<PersistenceUnavailable>> {
        Ok(self.matching(spec))
    }
}
