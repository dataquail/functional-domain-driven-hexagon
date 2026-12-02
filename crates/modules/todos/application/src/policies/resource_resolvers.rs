use authz::{BoxResolver, ResolveError, resolver_fn};
use cqrs::Dispatcher;
use kernel::ddd::OrganizationId;
use kernel::ports::{AppAuthz, ResourceNotFound};
use todos_domain::todo::id::TodoId;

use crate::policies::policies::{TodoCollectionResource, TodoResource};
use crate::queries::TodoQueryGroup;
use crate::queries::find_todo_organization::query::FindTodoOrganizationQuery;

/// What both todo resources resolve to, so one membership check serves them both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TodoOrgContext {
    pub organization_id: OrganizationId,
}

/// A `todo` is addressed through its organization's path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TodoResourceId {
    pub organization_id: OrganizationId,
    pub todo_id: TodoId,
}

/// An echo: the collection's identity is its organization, so there is nothing to load, and a
/// non-member must not learn whether the organization exists.
pub fn todo_collection_resolver() -> BoxResolver<AppAuthz, TodoCollectionResource> {
    resolver_fn(|organization_id: &OrganizationId| {
        let organization_id = *organization_id;
        Box::pin(async move { Ok(TodoOrgContext { organization_id }) })
    })
}

/// Loads the todo scoped to its organization: absence, or a todo living in another organization,
/// is `Missing`. A store outage stays a failure, so it answers the same 503 as one in the use case.
pub fn todo_resolver(
    todo_queries: Dispatcher<TodoQueryGroup>,
) -> BoxResolver<AppAuthz, TodoResource> {
    resolver_fn(move |id: &TodoResourceId| {
        let found = todo_queries.execute(FindTodoOrganizationQuery {
            organization_id: id.organization_id,
            todo_id: id.todo_id,
        });
        Box::pin(async move {
            found
                .await
                .map_err(ResolveError::Failure)?
                .map(|view| TodoOrgContext {
                    organization_id: view.organization_id,
                })
                .ok_or_else(|| ResolveError::Missing(ResourceNotFound::new("")))
        })
    })
}
