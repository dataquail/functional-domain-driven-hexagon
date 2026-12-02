use std::sync::Arc;

use authz::{AuthzError, HasPermissions, PolicyRegistry, ResourceResolverRegistry};
use cqrs::{Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::{OrganizationId, UserId};
use kernel::ports::{Action, AppAuthz, CurrentUser};
use pretty_assertions::assert_eq;
use todos_domain::todo::id::TodoId;
use todos_infrastructure::acl::organization_access::acl_fake::OrganizationAccessFake;
use todos_infrastructure::acl::platform_roles::acl_fake::PlatformRolesFake;
use uuid::Uuid;

use super::policies::{TodoCollectionResource, TodoResource, todo_policies};
use super::resource_resolvers::{TodoResourceId, todo_collection_resolver, todo_resolver};
use crate::queries::find_todo_organization::query::{
    FindTodoOrganizationQuery, TodoOrganizationView,
};
use crate::queries::list_todos::query::{ListTodosQuery, ListTodosResultView};
use crate::queries::{TodoQueryGroup, TodoQueryHandlers};

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const TODO: TodoId = TodoId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const UNKNOWN_TODO: TodoId = TodoId::new(Uuid::nil());
const SUPER_ADMIN: UserId = UserId::new(Uuid::from_u128(0x5555_5555_5555_5555_5555_5555_5555_5555));
const MEMBER: UserId = UserId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));
const OUTSIDER: UserId = UserId::new(Uuid::from_u128(0xcccc_cccc_cccc_cccc_cccc_cccc_cccc_cccc));

/// `TODO` lives in `ORG`; no other todo exists.
fn todo_queries() -> Dispatcher<TodoQueryGroup> {
    Dispatcher::new(
        handlers_of(TodoQueryHandlers {
            find_todo_organization: handler(|query: FindTodoOrganizationQuery| async move {
                Ok(
                    (query.todo_id == TODO && query.organization_id == ORG).then_some(
                        TodoOrganizationView {
                            organization_id: ORG,
                        },
                    ),
                )
            }),
            list_todos: handler(|_: ListTodosQuery| async {
                Ok(ListTodosResultView { todos: vec![] })
            }),
        }),
        DispatcherOptions::new(),
    )
}

fn permissions() -> HasPermissions<AppAuthz> {
    HasPermissions::new(
        PolicyRegistry::new([todo_policies(
            Arc::new(PlatformRolesFake::with_super_admins([SUPER_ADMIN])),
            Arc::new(OrganizationAccessFake::with_memberships([(MEMBER, ORG)])),
        )])
        .unwrap(),
        ResourceResolverRegistry::new()
            .register::<TodoCollectionResource>(todo_collection_resolver())
            .unwrap()
            .register::<TodoResource>(todo_resolver(todo_queries()))
            .unwrap(),
    )
}

fn caller(user_id: UserId) -> CurrentUser {
    CurrentUser {
        session_id: "session".to_owned(),
        user_id,
    }
}

async fn may_on_collection(user_id: UserId, action: Action) -> bool {
    permissions()
        .has_scoped_permissions::<TodoCollectionResource>(&caller(user_id), action, &ORG)
        .await
        .is_ok()
}

async fn may_on_todo(user_id: UserId, action: Action) -> bool {
    let id = TodoResourceId {
        organization_id: ORG,
        todo_id: TODO,
    };
    permissions()
        .has_scoped_permissions::<TodoResource>(&caller(user_id), action, &id)
        .await
        .is_ok()
}

#[tokio::test]
async fn the_collection_admits_super_admins_and_members_and_refuses_outsiders() {
    let mut answers = vec![];
    for action in [Action::Create, Action::Read] {
        for user_id in [SUPER_ADMIN, MEMBER, OUTSIDER] {
            answers.push(may_on_collection(user_id, action).await);
        }
    }

    assert_eq!(answers, [true, true, false, true, true, false]);
}

#[tokio::test]
async fn a_todo_admits_super_admins_and_members_and_refuses_outsiders() {
    let mut answers = vec![];
    for action in [Action::Update, Action::Delete] {
        for user_id in [SUPER_ADMIN, MEMBER, OUTSIDER] {
            answers.push(may_on_todo(user_id, action).await);
        }
    }

    assert_eq!(answers, [true, true, false, true, true, false]);
}

#[tokio::test]
async fn an_unknown_todo_is_missing_rather_than_refused() {
    let id = TodoResourceId {
        organization_id: ORG,
        todo_id: UNKNOWN_TODO,
    };

    let outcome = permissions()
        .has_scoped_permissions::<TodoResource>(&caller(SUPER_ADMIN), Action::Update, &id)
        .await;

    assert!(matches!(outcome, Err(AuthzError::ResourceMissing(_))));
}
