use crate::todo::root::TodoRoot;

pub fn fingerprint(todo: &TodoRoot) -> usize {
    todo.title.0.len()
}
