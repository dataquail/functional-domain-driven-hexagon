use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::defect::Failure;
use crate::dispatch_table::{DispatchTable, MissingHandler, UnroutableTags};
use crate::dispatcher::Core;
use crate::handler::HandlerResult;
use crate::message::{Group, Message, Read, Side, SideKind, Write};

#[derive(Clone)]
pub(crate) enum Backend {
    Table(Arc<BTreeMap<&'static str, Arc<Core>>>),
    #[cfg(any(test, feature = "testing"))]
    Recording(Arc<crate::testing::Recorder>),
}

/// The application-wide dispatch surface for one side. `execute` resolves with exactly the
/// success and failure the message declares; the bus only finds the module that owns the tag.
pub struct Bus<S: Side> {
    pub(crate) backend: Backend,
    side: PhantomData<fn() -> S>,
}

pub type CommandBus = Bus<Write>;
pub type QueryBus = Bus<Read>;

impl<S: Side> Clone for Bus<S> {
    fn clone(&self) -> Self {
        Self::from_backend(self.backend.clone())
    }
}

pub(crate) fn bus_name(side: SideKind) -> &'static str {
    match side {
        SideKind::Command => "CommandBus",
        SideKind::Query => "QueryBus",
    }
}

impl<S: Side> Bus<S> {
    pub(crate) fn from_backend(backend: Backend) -> Self {
        Self {
            backend,
            side: PhantomData,
        }
    }

    pub fn execute<M: Message<Side = S>>(
        &self,
        message: M,
    ) -> impl Future<Output = HandlerResult<M>> + Send + 'static {
        let backend = self.backend.clone();
        async move {
            match backend {
                Backend::Table(table) => match table.get(M::TAG) {
                    Some(core) => core.execute(message).await,
                    None => Err(Failure::defect(MissingHandler {
                        bus: bus_name(S::KIND).to_owned(),
                        tag: M::TAG.to_owned(),
                    })),
                },
                #[cfg(any(test, feature = "testing"))]
                Backend::Recording(recorder) => recorder.answer(message),
            }
        }
    }

    /// Every tag this bus routes; dispatching never consults it.
    pub fn tags(&self) -> BTreeSet<&'static str> {
        match &self.backend {
            Backend::Table(table) => table.keys().copied().collect(),
            #[cfg(any(test, feature = "testing"))]
            Backend::Recording(_) => BTreeSet::new(),
        }
    }
}

/// The groups a bus is meant to route, checked when it is built.
pub struct BusOptions<S: Side> {
    declared_in: Vec<&'static [&'static str]>,
    side: PhantomData<fn() -> S>,
}

impl<S: Side> Default for BusOptions<S> {
    fn default() -> Self {
        Self {
            declared_in: Vec::new(),
            side: PhantomData,
        }
    }
}

impl<S: Side> BusOptions<S> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn declared_in<G: Group<Side = S>>(mut self) -> Self {
        self.declared_in.push(G::TAGS);
        self
    }
}

fn make_bus<S: Side>(
    table: DispatchTable<S>,
    options: BusOptions<S>,
) -> Result<Bus<S>, UnroutableTags> {
    let mut unroutable: Vec<String> = Vec::new();
    for tag in options.declared_in.iter().flat_map(|tags| tags.iter()) {
        if !table.entries.contains_key(tag) && !unroutable.iter().any(|seen| seen == tag) {
            unroutable.push((*tag).to_owned());
        }
    }
    if !unroutable.is_empty() {
        return Err(UnroutableTags {
            bus: bus_name(S::KIND).to_owned(),
            tags: unroutable,
        });
    }
    Ok(Bus::from_backend(Backend::Table(Arc::new(table.entries))))
}

/// Builds the command bus over the merged table; every tag `declared_in` names must be routed.
pub fn make_command_bus(
    table: DispatchTable<Write>,
    options: BusOptions<Write>,
) -> Result<CommandBus, UnroutableTags> {
    make_bus(table, options)
}

/// Builds the query bus over the merged table; every tag `declared_in` names must be routed.
pub fn make_query_bus(
    table: DispatchTable<Read>,
    options: BusOptions<Read>,
) -> Result<QueryBus, UnroutableTags> {
    make_bus(table, options)
}
