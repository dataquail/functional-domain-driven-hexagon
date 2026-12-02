use std::any::Any;
use std::collections::HashMap;
use std::future::Future;
use std::marker::PhantomData;
use std::sync::Arc;

use futures::future::BoxFuture;

use crate::defect::Failure;
use crate::message::{Group, HandlerSet, Message};

/// What a handler (and a dispatch) of `M` resolves with.
pub type HandlerResult<M> = Result<<M as Message>::Success, Failure<<M as Message>::Failure>>;

/// Answers one message. Any `Fn(M) -> impl Future<Output = HandlerResult<M>>` is a handler.
pub trait Handler<M: Message>: Send + Sync + 'static {
    fn handle(&self, message: M) -> BoxFuture<'static, HandlerResult<M>>;
}

impl<M, F, Fut> Handler<M> for F
where
    M: Message,
    F: Fn(M) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = HandlerResult<M>> + Send + 'static,
{
    fn handle(&self, message: M) -> BoxFuture<'static, HandlerResult<M>> {
        Box::pin(self(message))
    }
}

pub type BoxHandler<M> = Arc<dyn Handler<M>>;

/// Boxes a closure as the handler of `M`; `M` is inferred from the field it is assigned to.
pub fn handler<M, F, Fut>(handle: F) -> BoxHandler<M>
where
    M: Message,
    F: Fn(M) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = HandlerResult<M>> + Send + 'static,
{
    Arc::new(handle)
}

pub(crate) type ErasedHandler = Arc<dyn Any + Send + Sync>;

/// A group's handlers keyed by tag, with their types erased. Built by the group macros.
#[derive(Default)]
pub struct Routes(pub(crate) HashMap<&'static str, ErasedHandler>);

impl Routes {
    #[doc(hidden)]
    pub fn new() -> Self {
        Self::default()
    }

    #[doc(hidden)]
    pub fn insert<M: Message>(&mut self, handler: BoxHandler<M>) {
        self.0.insert(M::TAG, Arc::new(handler));
    }
}

pub(crate) fn typed_handler<M: Message>(erased: &ErasedHandler) -> Option<BoxHandler<M>> {
    erased.downcast_ref::<BoxHandler<M>>().cloned()
}

/// A group whose every message has a handler — the only thing a dispatcher is built from.
pub struct Registered<G: Group> {
    pub(crate) routes: Routes,
    group: PhantomData<fn() -> G>,
}

/// Binds a group's handlers. The handler set is a struct with one required field per message,
/// so a missing handler does not compile.
pub fn handlers_of<H: HandlerSet>(handlers: H) -> Registered<H::Group> {
    Registered {
        routes: handlers.into_routes(),
        group: PhantomData,
    }
}
