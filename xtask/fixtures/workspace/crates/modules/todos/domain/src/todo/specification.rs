use super::root::TodoRoot;

pub fn titled(todo: &TodoRoot) -> bool {
    !todo.title.0.is_empty()
}
