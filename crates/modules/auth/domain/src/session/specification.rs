use kernel::ddd::{Field, Spec, Specification};

use super::id::SessionId;
use super::root::SessionRoot;

pub const ID: Field<SessionRoot, SessionId> = Field::new("id", |session| &session.id);

pub fn with_id(id: SessionId) -> Specification<SessionRoot> {
    Spec::eq(ID, id)
}
