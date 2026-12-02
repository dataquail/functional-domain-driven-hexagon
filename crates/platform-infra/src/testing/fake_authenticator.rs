use async_trait::async_trait;
use axum::http::HeaderMap;
use kernel::ddd::UserId;
use kernel::ports::CurrentUser;
use uuid::Uuid;

use crate::auth::{AuthFailure, Authenticator};

/// Seeded as `super_admin` in `platform.roles` by the server test runtime.
pub const SUPER_ADMIN_CALLER_ID: UserId =
    UserId::new(Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_0000_0001));
pub const MEMBER_CALLER_ID: UserId =
    UserId::new(Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_0000_0002));

/// Authenticates every request as one fixed caller, whatever it carries.
#[derive(Debug, Clone)]
pub struct FakeAuthenticator {
    caller: CurrentUser,
}

impl FakeAuthenticator {
    pub fn new(caller: CurrentUser) -> Self {
        Self { caller }
    }

    pub fn super_admin() -> Self {
        Self::as_user(SUPER_ADMIN_CALLER_ID)
    }

    pub fn member() -> Self {
        Self::as_user(MEMBER_CALLER_ID)
    }

    pub fn as_user(user_id: UserId) -> Self {
        Self::new(CurrentUser {
            session_id: "test-session".to_owned(),
            user_id,
        })
    }
}

#[async_trait]
impl Authenticator for FakeAuthenticator {
    async fn authenticate(&self, _: &HeaderMap) -> Result<CurrentUser, AuthFailure> {
        Ok(self.caller.clone())
    }
}
