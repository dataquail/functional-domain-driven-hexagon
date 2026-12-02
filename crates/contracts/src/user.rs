//! `UserContract.ts`: the `user` group, under `/users`.

use serde::{Deserialize, Serialize};

use crate::datetime::DateTimeUtc;
use crate::decode::{Validate, check, path_params, serde_js};
use crate::error::contract_error;
use crate::ids::UserId;

contract_error!(UserAlreadyExistsError = 409 { email: String, message: String });
contract_error!(UserNotFoundError = 404 { user_id: UserId, message: String });

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Address {
    pub country: String,
    pub street: String,
    pub postal_code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: UserId,
    pub email: String,
    #[serde(deserialize_with = "serde_js::nullable")]
    pub address: Option<Address>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateUserPayload {
    pub email: String,
    pub country: String,
    pub street: String,
    pub postal_code: String,
}

impl Validate for CreateUserPayload {
    fn validate(self) -> Result<Self, String> {
        check::length_between("email", &self.email, 3, 255)?;
        check::length_between("country", &self.country, 2, 50)?;
        check::length_between("street", &self.street, 2, 50)?;
        check::length_between("postalCode", &self.postal_code, 2, 10)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateUserResponse {
    pub id: UserId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FindUsersParams {
    #[serde(
        deserialize_with = "serde_js::int_from_string",
        serialize_with = "serde_js::int_to_string"
    )]
    pub page: i64,
    #[serde(
        deserialize_with = "serde_js::int_from_string",
        serialize_with = "serde_js::int_to_string"
    )]
    pub page_size: i64,
}

impl Validate for FindUsersParams {
    fn validate(self) -> Result<Self, String> {
        check::between("page", self.page, 1, i64::MAX)?;
        check::between("pageSize", self.page_size, 1, 100)?;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginatedUsers {
    pub users: Vec<User>,
    pub page: i64,
    pub page_size: i64,
    pub total: i64,
}

path_params!(UserIdParams { id: UserId = "id" });

pub type FindSuccess = PaginatedUsers;
pub type CreateSuccess = CreateUserResponse;
