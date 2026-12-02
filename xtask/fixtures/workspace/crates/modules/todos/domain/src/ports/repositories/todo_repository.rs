use crate::todo::root::TodoRoot;

pub trait TodoRepository {
    fn find_one(&self, title: &str) -> Option<TodoRoot>;
    fn insert_one(&self, todo: TodoRoot);
}
