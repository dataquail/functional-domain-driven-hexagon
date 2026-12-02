use super::id::TodoId;
use super::value_objects::title_value_object::TitleValueObject;

#[derive(Debug, Clone, PartialEq)]
pub struct TodoRoot {
    pub id: TodoId,
    pub title: TitleValueObject,
}
