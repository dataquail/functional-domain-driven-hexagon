//! `TodosContract.ts`: the `todos` group, under `/orgs`.

use serde::{Deserialize, Serialize};

use crate::decode::{Validate, check, path_params};
use crate::error::contract_error;
use crate::ids::{OrganizationId, TodoId};

contract_error!(TodoNotFoundError = 404 { message: String });

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Todo {
    pub id: TodoId,
    pub title: String,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateTodoPayload {
    pub title: String,
}

impl Validate for CreateTodoPayload {
    fn validate(self) -> Result<Self, String> {
        Ok(Self {
            title: check::trimmed_non_empty("title", self.title)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateTodoPayload {
    pub title: String,
    pub completed: bool,
}

impl Validate for UpdateTodoPayload {
    fn validate(self) -> Result<Self, String> {
        Ok(Self {
            title: check::trimmed_non_empty("title", self.title)?,
            completed: self.completed,
        })
    }
}

path_params!(OrgParams {
    org_id: OrganizationId = "orgId"
});
path_params!(OrgTodoParams {
    org_id: OrganizationId = "orgId",
    id: TodoId = "id"
});

pub type GetSuccess = Vec<Todo>;
pub type CreateSuccess = Todo;
pub type UpdateSuccess = Todo;
