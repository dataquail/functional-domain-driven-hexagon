//! A small, closed AST of predicates over an aggregate's root-level scalar fields, and the
//! specifications that carry it.
//!
//! There is deliberately no "some child row matches" node, so a join-shaped filter cannot be a
//! [`Specification`]; a predicate over a child collection stays a plain closure and never
//! reaches a repository.

use std::fmt;
use std::sync::Arc;

use time::OffsetDateTime;
use uuid::Uuid;

/// A value an `Eq` criterion compares a column with.
#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    Text(String),
    Integer(i64),
    Boolean(bool),
    Uuid(Uuid),
    Timestamp(OffsetDateTime),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Criteria {
    And(Vec<Criteria>),
    Or(Vec<Criteria>),
    Not(Box<Criteria>),
    IsNull { field: &'static str },
    IsNotNull { field: &'static str },
    Eq { field: &'static str, value: Scalar },
}

/// A field type an `Eq` specification may compare.
pub trait ScalarValue: PartialEq {
    fn to_scalar(&self) -> Scalar;
}

impl ScalarValue for String {
    fn to_scalar(&self) -> Scalar {
        Scalar::Text(self.clone())
    }
}

impl ScalarValue for i64 {
    fn to_scalar(&self) -> Scalar {
        Scalar::Integer(*self)
    }
}

impl ScalarValue for i32 {
    fn to_scalar(&self) -> Scalar {
        Scalar::Integer(i64::from(*self))
    }
}

impl ScalarValue for bool {
    fn to_scalar(&self) -> Scalar {
        Scalar::Boolean(*self)
    }
}

impl ScalarValue for Uuid {
    fn to_scalar(&self) -> Scalar {
        Scalar::Uuid(*self)
    }
}

impl ScalarValue for OffsetDateTime {
    fn to_scalar(&self) -> Scalar {
        Scalar::Timestamp(*self)
    }
}

/// A field type `is_null` / `is_not_null` may test: `None` reads as SQL `NULL`.
pub trait Nullable {
    fn is_absent(&self) -> bool;
}

impl<T> Nullable for Option<T> {
    fn is_absent(&self) -> bool {
        self.is_none()
    }
}

/// One root-level field of `T`: its logical name (what a repository's column map is keyed by)
/// and how to read it. Declare each once beside the root, as a `const`.
pub struct Field<T, V> {
    name: &'static str,
    read: fn(&T) -> &V,
}

impl<T, V> Field<T, V> {
    pub const fn new(name: &'static str, read: fn(&T) -> &V) -> Self {
        Self { name, read }
    }

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub fn read<'a>(&self, candidate: &'a T) -> &'a V {
        (self.read)(candidate)
    }
}

impl<T, V> Clone for Field<T, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, V> Copy for Field<T, V> {}

type Predicate<T> = Arc<dyn Fn(&T) -> bool + Send + Sync>;

/// A predicate that also carries its [`Criteria`], so the same value filters in memory (a fake
/// repository, a domain guard) and compiles to SQL (a live repository). [`Spec`] is the only way
/// to build one.
pub struct Specification<T> {
    predicate: Predicate<T>,
    criteria: Criteria,
}

impl<T> Clone for Specification<T> {
    fn clone(&self) -> Self {
        Self {
            predicate: Arc::clone(&self.predicate),
            criteria: self.criteria.clone(),
        }
    }
}

impl<T> fmt::Debug for Specification<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Specification")
            .field("criteria", &self.criteria)
            .finish()
    }
}

impl<T> Specification<T> {
    fn new(predicate: impl Fn(&T) -> bool + Send + Sync + 'static, criteria: Criteria) -> Self {
        Self {
            predicate: Arc::new(predicate),
            criteria,
        }
    }

    pub fn is_satisfied_by(&self, candidate: &T) -> bool {
        (self.predicate)(candidate)
    }

    pub fn criteria(&self) -> &Criteria {
        &self.criteria
    }
}

/// The builders.
pub struct Spec;

impl Spec {
    pub fn is_null<T: 'static, V: Nullable + 'static>(field: Field<T, V>) -> Specification<T> {
        Specification::new(
            move |candidate| field.read(candidate).is_absent(),
            Criteria::IsNull { field: field.name },
        )
    }

    pub fn is_not_null<T: 'static, V: Nullable + 'static>(field: Field<T, V>) -> Specification<T> {
        Specification::new(
            move |candidate| !field.read(candidate).is_absent(),
            Criteria::IsNotNull { field: field.name },
        )
    }

    pub fn eq<T: 'static, V: ScalarValue + Send + Sync + 'static>(
        field: Field<T, V>,
        value: impl Into<V>,
    ) -> Specification<T> {
        let value: V = value.into();
        let criteria = Criteria::Eq {
            field: field.name,
            value: value.to_scalar(),
        };
        Specification::new(move |candidate| *field.read(candidate) == value, criteria)
    }

    /// True when empty.
    pub fn and<T: 'static>(specs: impl IntoIterator<Item = Specification<T>>) -> Specification<T> {
        let specs: Vec<_> = specs.into_iter().collect();
        let criteria = Criteria::And(specs.iter().map(|spec| spec.criteria.clone()).collect());
        Specification::new(
            move |candidate| specs.iter().all(|spec| spec.is_satisfied_by(candidate)),
            criteria,
        )
    }

    /// False when empty.
    pub fn or<T: 'static>(specs: impl IntoIterator<Item = Specification<T>>) -> Specification<T> {
        let specs: Vec<_> = specs.into_iter().collect();
        let criteria = Criteria::Or(specs.iter().map(|spec| spec.criteria.clone()).collect());
        Specification::new(
            move |candidate| specs.iter().any(|spec| spec.is_satisfied_by(candidate)),
            criteria,
        )
    }

    #[allow(clippy::should_implement_trait)]
    pub fn not<T: 'static>(spec: Specification<T>) -> Specification<T> {
        let criteria = Criteria::Not(Box::new(spec.criteria.clone()));
        Specification::new(move |candidate| !spec.is_satisfied_by(candidate), criteria)
    }
}
