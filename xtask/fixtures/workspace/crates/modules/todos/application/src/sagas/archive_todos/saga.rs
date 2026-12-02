use todos_domain::todo::events::TodoCreated;

pub fn archive_todos_saga(event: &TodoCreated) -> u128 {
    event.id.0
}
