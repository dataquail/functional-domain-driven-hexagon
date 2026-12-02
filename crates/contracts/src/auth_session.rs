//! `AuthContract.PrivateGroup`: the `authSession` group (`me`), under `/auth`.

use serde::{Deserialize, Serialize};

use crate::ids::UserId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentUserResponse {
    pub user_id: UserId,
    pub is_super_admin: bool,
}

pub type MeSuccess = CurrentUserResponse;
