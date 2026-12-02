use kernel::ddd::{Field, Spec, Specification};

use super::root::AuthIdentityRoot;

pub const SUBJECT: Field<AuthIdentityRoot, String> =
    Field::new("subject", |identity| &identity.subject);

pub fn by_subject(subject: impl Into<String>) -> Specification<AuthIdentityRoot> {
    Spec::eq(SUBJECT, subject.into())
}
