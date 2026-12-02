use kernel::ddd::{Field, Spec, Specification, UserId};

use super::root::UserRoot;

pub const ID: Field<UserRoot, UserId> = Field::new("id", |user| &user.id);
pub const EMAIL: Field<UserRoot, String> = Field::new("email", |user| &user.email);

pub fn with_id(id: UserId) -> Specification<UserRoot> {
    Spec::eq(ID, id)
}

pub fn with_email(email: impl Into<String>) -> Specification<UserRoot> {
    Spec::eq(EMAIL, email.into())
}
