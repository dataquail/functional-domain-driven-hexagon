use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use super::id::TodoId;
use super::root::TodoRoot;

pub struct CreateInput {
    pub id: TodoId,
    pub organization_id: OrganizationId,
    pub title: String,
    pub now: OffsetDateTime,
}

pub fn create(input: CreateInput) -> TodoRoot {
    TodoRoot {
        id: input.id,
        organization_id: input.organization_id,
        title: input.title,
        completed: false,
        created_at: input.now,
        updated_at: input.now,
    }
}

pub struct UpdateInput {
    pub title: String,
    pub completed: bool,
    pub now: OffsetDateTime,
}

pub fn update(todo: &TodoRoot, input: UpdateInput) -> TodoRoot {
    TodoRoot {
        title: input.title,
        completed: input.completed,
        updated_at: input.now,
        ..todo.clone()
    }
}

/// Its own verb so the CLI can mark a todo done without resupplying its title.
pub fn complete(todo: &TodoRoot, now: OffsetDateTime) -> TodoRoot {
    TodoRoot {
        completed: true,
        updated_at: now,
        ..todo.clone()
    }
}
