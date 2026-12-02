use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::marker::PhantomData;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use futures::FutureExt;

use crate::defect::{Defect, Failure};
use crate::dispatch_table::DispatchTable;
use crate::handler::{ErasedHandler, HandlerResult, Registered, typed_handler};
use crate::message::{Group, InGroup, Message, Side, SideKind, SubsetOf};
use crate::middleware::{DispatchContext, Endpoint, Middleware, Next, Outcome, OutcomeInner};
use crate::span_attributes::{ErasedExtractor, SpanAttributes, extract};

/// Two message types were routed under one tag, so a dispatch found a handler of the wrong type.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("tag '{tag}' is routed to a handler for a different message type")]
pub struct MistypedRoute {
    pub tag: String,
}

pub(crate) struct Core {
    side: SideKind,
    routes: HashMap<&'static str, ErasedHandler>,
    extractors: HashMap<&'static str, ErasedExtractor>,
    middleware: Vec<Arc<dyn Middleware>>,
}

impl Core {
    pub(crate) fn execute<M: Message>(
        self: &Arc<Self>,
        message: M,
    ) -> impl Future<Output = HandlerResult<M>> + Send + 'static {
        let core = Arc::clone(self);
        async move {
            let Some(handler) = core.routes.get(M::TAG).and_then(typed_handler::<M>) else {
                return Err(Failure::defect(MistypedRoute {
                    tag: M::TAG.to_owned(),
                }));
            };
            let extractor = core.extractors.get(M::TAG);
            let attributes = catch_unwind(AssertUnwindSafe(|| extract(extractor, &message)))
                .map_err(|panic| Failure::Defect(Defect::from_panic(panic)))?;
            let context = DispatchContext {
                tag: M::TAG,
                side: core.side,
                attributes,
            };
            let endpoint: Endpoint = Box::new(move || {
                Box::pin(async move {
                    match AssertUnwindSafe(async move { handler.handle(message).await })
                        .catch_unwind()
                        .await
                    {
                        Ok(Ok(success)) => Outcome(OutcomeInner::Success(Box::new(success))),
                        Ok(Err(Failure::Expected(error))) => {
                            Outcome(OutcomeInner::Expected(Box::new(error)))
                        }
                        Ok(Err(Failure::Defect(defect))) => Outcome::defect(defect),
                        Err(panic) => Outcome::defect(Defect::from_panic(panic)),
                    }
                })
            });
            let next = Next {
                chain: &core.middleware,
                context: &context,
                endpoint,
            };
            let outcome = AssertUnwindSafe(next.run())
                .catch_unwind()
                .await
                .unwrap_or_else(|panic| Outcome::defect(Defect::from_panic(panic)));
            into_result::<M>(outcome)
        }
    }
}

fn into_result<M: Message>(outcome: Outcome) -> HandlerResult<M> {
    let mistyped = || {
        Failure::defect(MistypedRoute {
            tag: M::TAG.to_owned(),
        })
    };
    match outcome.0 {
        OutcomeInner::Success(value) => value
            .downcast::<M::Success>()
            .map(|success| *success)
            .map_err(|_| mistyped()),
        OutcomeInner::Expected(value) => match value.downcast::<M::Failure>() {
            Ok(error) => Err(Failure::Expected(*error)),
            Err(_) => Err(mistyped()),
        },
        OutcomeInner::Defect(defect) => Err(Failure::Defect(defect)),
    }
}

/// How a dispatcher is built: the extractors its spans read and the middleware it runs inside
/// the default tracing middleware.
pub struct DispatcherOptions<G: Group> {
    span_attributes: SpanAttributes<G>,
    middleware: Vec<Arc<dyn Middleware>>,
}

impl<G: Group> Default for DispatcherOptions<G> {
    fn default() -> Self {
        Self {
            span_attributes: SpanAttributes::new(),
            middleware: Vec::new(),
        }
    }
}

impl<G: Group> DispatcherOptions<G> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn span_attributes(mut self, span_attributes: SpanAttributes<G>) -> Self {
        self.span_attributes = span_attributes;
        self
    }

    pub fn middleware(mut self, middleware: Arc<dyn Middleware>) -> Self {
        self.middleware.push(middleware);
        self
    }
}

/// A module's own dispatch surface over one group: it executes exactly the messages the group
/// carries, and is what a module publishes instead of the application-wide bus.
pub struct Dispatcher<G: Group> {
    core: Arc<Core>,
    group: PhantomData<fn() -> G>,
}

impl<G: Group> Clone for Dispatcher<G> {
    fn clone(&self) -> Self {
        Self {
            core: Arc::clone(&self.core),
            group: PhantomData,
        }
    }
}

impl<G: Group> Dispatcher<G> {
    pub fn new(registered: Registered<G>, options: DispatcherOptions<G>) -> Self {
        let mut middleware = vec![crate::middleware::tracing()];
        middleware.extend(options.middleware);
        Self {
            core: Arc::new(Core {
                side: <G::Side as Side>::KIND,
                routes: registered.routes.0,
                extractors: options.span_attributes.extractors,
                middleware,
            }),
            group: PhantomData,
        }
    }

    pub fn execute<M: InGroup<G>>(
        &self,
        message: M,
    ) -> impl Future<Output = HandlerResult<M>> + Send + 'static {
        self.core.execute(message)
    }

    /// The same handlers, reachable only through the messages `S` carries.
    pub fn subset<S: SubsetOf<G>>(&self) -> Dispatcher<S> {
        Dispatcher {
            core: Arc::clone(&self.core),
            group: PhantomData,
        }
    }

    pub fn tags(&self) -> &'static [&'static str] {
        G::TAGS
    }

    /// This dispatcher's routes, erased, for [`merge_dispatch_tables`].
    ///
    /// [`merge_dispatch_tables`]: crate::merge_dispatch_tables
    pub fn table(&self) -> DispatchTable<G::Side> {
        let entries: BTreeMap<&'static str, Arc<Core>> = G::TAGS
            .iter()
            .map(|tag| (*tag, Arc::clone(&self.core)))
            .collect();
        DispatchTable::from_entries(entries)
    }
}
