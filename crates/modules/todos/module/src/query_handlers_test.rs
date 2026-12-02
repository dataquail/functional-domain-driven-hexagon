use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use todos_application::queries::TodoQueryGroup;
use todos_application::queries::find_todo_organization::query::FindTodoOrganizationQuery;
use todos_application::queries::list_todos::query::ListTodosQuery;

#[test]
fn every_todo_query_can_travel_as_json() {
    let problems = check_serializable::<TodoQueryGroup>()
        .message::<ListTodosQuery>()
        .message::<FindTodoOrganizationQuery>()
        .finish();

    assert_eq!(problems, vec![]);
}
