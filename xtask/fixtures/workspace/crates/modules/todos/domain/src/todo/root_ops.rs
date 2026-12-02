use super::errors::TodoError;
use super::events::TodoCreated;
use super::id::TodoId;
use super::root::TodoRoot;
use super::value_objects::title_value_object::TitleValueObject;

pub struct Outcome {
    pub root: TodoRoot,
    pub events: Vec<TodoCreated>,
}

pub fn create(id: TodoId, title: String) -> Result<Outcome, TodoError> {
    if title.is_empty() {
        return Err(TodoError::TitleEmpty);
    }
    Ok(Outcome {
        root: TodoRoot { id, title: TitleValueObject(title) },
        events: vec![TodoCreated { id }],
    })
}
