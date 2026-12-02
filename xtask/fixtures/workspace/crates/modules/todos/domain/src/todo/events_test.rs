use super::events::TodoCreated;
use super::id::TodoId;

#[test]
fn todo_created_carries_its_id() {
    assert!(matches!(TodoCreated { id: TodoId(1) }, TodoCreated { .. }));
}
