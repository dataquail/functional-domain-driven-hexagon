use authz::ResolveError;
use cqrs::{Dispatcher, DispatcherOptions, Failure, handler, handlers_of};
use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use kernel::ports::AppAuthz;
use pretty_assertions::assert_eq;
use todos_domain::todo::id::TodoId;
use uuid::Uuid;

use super::resource_resolvers::{
    TodoOrgContext, TodoResourceId, todo_collection_resolver, todo_resolver,
};
use crate::queries::find_todo_organization::query::{
    FindTodoOrganizationQuery, TodoOrganizationView,
};
use crate::queries::list_todos::query::{ListTodosQuery, ListTodosResultView};
use crate::queries::{TodoQueryGroup, TodoQueryHandlers};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const TODO: TodoId = TodoId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333));
const ID: TodoResourceId = TodoResourceId {
    organization_id: ORG,
    todo_id: TODO,
};

type Answer = Result<Option<TodoOrganizationView>, Failure<PersistenceUnavailable>>;

/// The resolver's only dependency is the query it dispatches, so the queries are faked down to
/// that one answer.
fn queries_answering(answer: Answer) -> Dispatcher<TodoQueryGroup> {
    Dispatcher::new(
        handlers_of(TodoQueryHandlers {
            find_todo_organization: handler(move |_: FindTodoOrganizationQuery| {
                let answer = answer.clone();
                async move { answer }
            }),
            list_todos: handler(|_: ListTodosQuery| async {
                Ok(ListTodosResultView { todos: vec![] })
            }),
        }),
        DispatcherOptions::new(),
    )
}

#[tokio::test]
async fn resolves_the_todos_organization_context() {
    let resolver = todo_resolver(queries_answering(Ok(Some(TodoOrganizationView {
        organization_id: ORG,
    }))));

    assert_eq!(
        resolver.resolve(&ID).await.ok(),
        Some(TodoOrgContext {
            organization_id: ORG
        })
    );
}

#[tokio::test]
async fn reports_absence_as_not_found() {
    let resolver = todo_resolver(queries_answering(Ok(None)));

    assert!(matches!(
        resolver.resolve(&ID).await,
        Err(ResolveError::<AppAuthz>::Missing(_))
    ));
}

/// A transient outage during resolution is the same outage as one during the use case, so it
/// must reach the endpoint as the same 503 rather than as a defect.
#[tokio::test]
async fn propagates_persistence_unavailable_as_a_failure_not_a_defect() {
    let resolver = todo_resolver(queries_answering(Err(Failure::Expected(
        PersistenceUnavailable::new("connection lost"),
    ))));

    assert!(matches!(
        resolver.resolve(&ID).await,
        Err(ResolveError::<AppAuthz>::Failure(Failure::Expected(_)))
    ));
}

#[tokio::test]
async fn the_collection_resolves_to_its_organization_without_loading_anything() {
    assert_eq!(
        todo_collection_resolver().resolve(&ORG).await.ok(),
        Some(TodoOrgContext {
            organization_id: ORG
        })
    );
}
