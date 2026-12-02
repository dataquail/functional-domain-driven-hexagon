use todos_domain::todo::id::TodoId;

pub fn is_todo_owner(id: TodoId, caller: u128) -> bool {
    id.0 == caller
}
