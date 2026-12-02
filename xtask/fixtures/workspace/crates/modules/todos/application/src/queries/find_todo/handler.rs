use todos_domain::todo::id::TodoId;

const SELECT_TODO: &str = "SELECT id, title FROM todos.todos WHERE id = $1";

pub fn find_todo_handler(id: TodoId) -> (TodoId, &'static str) {
    (id, SELECT_TODO)
}
