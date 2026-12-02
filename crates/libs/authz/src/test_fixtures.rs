use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use crate::{
    AuthzConfig, BoxCheck, BoxResolver, CheckResult, ResolveError, Resource, ScopedResource,
    UnscopedResource, caller_check, check_fn, resolver_fn,
};

pub struct App;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    View,
    Update,
    Administer,
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::View => "view",
            Self::Update => "update",
            Self::Administer => "administer",
        })
    }
}

pub struct Caller {
    pub user_id: &'static str,
    pub admin: bool,
}

#[derive(Debug, PartialEq)]
pub struct Forbidden(pub String);

#[derive(Debug, PartialEq)]
pub struct NotFound;

#[derive(Debug, PartialEq)]
pub struct Unavailable;

impl AuthzConfig for App {
    type Caller = Caller;
    type CheckFailure = Unavailable;
    type ResourceMissing = NotFound;
    type Denied = Forbidden;
    type Action = Action;

    fn forbidden(message: String) -> Forbidden {
        Forbidden(message)
    }
}

pub struct Document {
    pub owner: &'static str,
}

pub struct Documents;

impl Resource for Documents {
    const NAME: &'static str = "document";
}

impl ScopedResource for Documents {
    type Id = &'static str;
    type Loaded = Document;
}

pub struct Platform;

impl Resource for Platform {
    const NAME: &'static str = "platform";
}

impl UnscopedResource for Platform {}

pub const ALICE: Caller = Caller {
    user_id: "alice",
    admin: false,
};

pub const ROOT: Caller = Caller {
    user_id: "root",
    admin: true,
};

/// A data source a resolver reads from: id → owner, plus ids whose read fails.
pub struct DocumentStore {
    pub owners: HashMap<&'static str, &'static str>,
    pub broken: Vec<&'static str>,
}

pub fn store() -> Arc<DocumentStore> {
    Arc::new(DocumentStore {
        owners: HashMap::from([("doc-1", "alice"), ("doc-2", "bob")]),
        broken: vec!["doc-broken"],
    })
}

pub fn document_resolver(store: Arc<DocumentStore>) -> BoxResolver<App, Documents> {
    resolver_fn(move |id: &&'static str| {
        let store = Arc::clone(&store);
        let id = *id;
        Box::pin(async move {
            if store.broken.contains(&id) {
                return Err(ResolveError::Failure(Unavailable));
            }
            store
                .owners
                .get(id)
                .map(|owner| Document { owner })
                .ok_or(ResolveError::Missing(NotFound))
        })
    })
}

pub fn is_owner() -> BoxCheck<App, Document> {
    check_fn(|caller: &Caller, document: &Document| {
        Box::pin(async move { Ok(caller.user_id == document.owner) })
    })
}

pub fn is_admin<R: Send + Sync + 'static>() -> BoxCheck<App, R> {
    caller_check::<App, _>(|caller: &Caller| Box::pin(async move { Ok(caller.admin) }))
        .for_resource()
}

pub fn always(answer: bool) -> BoxCheck<App, ()> {
    check_fn(move |_: &Caller, (): &()| Box::pin(async move { CheckResult::<App>::Ok(answer) }))
}

pub fn failing<R: Send + Sync + 'static>() -> BoxCheck<App, R> {
    check_fn(|_: &Caller, _: &R| Box::pin(async { Err(Unavailable) }))
}
