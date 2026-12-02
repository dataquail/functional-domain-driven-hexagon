use super::priority_value_object::PriorityValueObject;

pub fn raise(priority: &PriorityValueObject) -> PriorityValueObject {
    PriorityValueObject(priority.0.saturating_add(1))
}
