//! `CliTodosContract.ts`: the `cliTodos` group, under `/cli/orgs`.

use serde::{Deserialize, Serialize};

use crate::decode::{Validate, check, path_params};
use crate::error::contract_error;
use crate::ids::{OrganizationId, TodoId};

contract_error!(CliTodoNotFoundError = 404 { message: String });

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliTodo {
    pub id: TodoId,
    pub title: String,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliCreateTodoPayload {
    pub title: String,
}

impl Validate for CliCreateTodoPayload {
    fn validate(self) -> Result<Self, String> {
        Ok(Self {
            title: check::trimmed_non_empty("title", self.title)?,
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

pub type ListSuccess = Vec<CliTodo>;
pub type CreateSuccess = CliTodo;
pub type CompleteSuccess = CliTodo;
