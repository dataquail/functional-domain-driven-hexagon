use database::rows::TodoRow;
use kernel::ddd::OrganizationId;
use platform_infra::database::ColumnMap;
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root::TodoRoot;

pub const COLUMNS: &ColumnMap = &[("id", "id"), ("organizationId", "organization_id")];

pub fn to_domain(row: TodoRow) -> TodoRoot {
    TodoRoot {
        id: TodoId::new(row.id),
        organization_id: OrganizationId::new(row.organization_id),
        title: row.title,
        completed: row.completed,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

pub fn to_persistence(todo: &TodoRoot) -> TodoRow {
    TodoRow {
        id: todo.id.into_uuid(),
        organization_id: todo.organization_id.into_uuid(),
        title: todo.title.clone(),
        completed: todo.completed,
        created_at: todo.created_at,
        updated_at: todo.updated_at,
    }
}
