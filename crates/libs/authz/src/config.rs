use std::fmt;
use std::hash::Hash;

/// The host types this library is written against but does not own, declared once by the host:
/// who is asking, what a check or resolver may fail with, how a resolver reports absence, what a
/// denial becomes, and the verbs a policy may be keyed on. The library ships no action vocabulary.
pub trait AuthzConfig: Send + Sync + 'static {
    type Caller: Send + Sync + 'static;
    type CheckFailure: fmt::Debug + Send + 'static;
    type ResourceMissing: fmt::Debug + Send + 'static;
    type Denied: fmt::Debug + Send + 'static;
    type Action: Copy + Eq + Hash + fmt::Debug + fmt::Display + Send + Sync + 'static;

    fn forbidden(message: String) -> Self::Denied;
}

/// Something a policy is keyed on. `NAME` is the resource half of a `resource.action` key.
pub trait Resource: 'static {
    const NAME: &'static str;
}

/// A resource whose checks see only the caller: no id is taken and no resolver runs.
pub trait UnscopedResource: Resource {}

/// A resource loaded by id before its checks run; the checks receive what was loaded.
pub trait ScopedResource: Resource {
    type Id: Send + Sync + 'static;
    type Loaded: Send + Sync + 'static;
}
