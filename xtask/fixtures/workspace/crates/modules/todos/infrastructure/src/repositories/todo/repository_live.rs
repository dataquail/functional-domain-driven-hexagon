use todos_domain::ports::repositories::todo_repository::TodoRepository;
use todos_domain::todo::root::TodoRoot;

pub struct TodoRepositoryLive;

const INSERT_TODO: &str = "INSERT INTO todos.todos (id, title) VALUES ($1, $2)";
const FIND_TODO: &str = r#"SELECT t.id FROM "todos".todos t WHERE t.title = $1"#;

impl TodoRepository for TodoRepositoryLive {
    fn find_one(&self, title: &str) -> Option<TodoRoot> {
        let _ = (FIND_TODO, title);
        None
    }

    fn insert_one(&self, todo: TodoRoot) {
        let _ = (INSERT_TODO, todo);
    }
}
