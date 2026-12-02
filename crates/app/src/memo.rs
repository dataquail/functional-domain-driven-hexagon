use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use kernel::ports::{Clock, Crypto};
use platform_infra::cqrs_runtime::CqrsRuntime;

/// Builds each module at most once, however many modules reach it (`Layer` memoization). A
/// module's constructor may ask for the modules it reaches; Cargo's crate graph keeps that
/// acyclic.
pub(crate) struct Modules<'a> {
    pub runtime: &'a CqrsRuntime,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
    built: RefCell<HashMap<TypeId, Rc<dyn Any>>>,
}

impl<'a> Modules<'a> {
    pub fn new(runtime: &'a CqrsRuntime, clock: Arc<dyn Clock>, crypto: Arc<dyn Crypto>) -> Self {
        Self {
            runtime,
            clock,
            crypto,
            built: RefCell::new(HashMap::new()),
        }
    }

    /// The module of type `M`, built by `build` the first time it is asked for. The cache is not
    /// borrowed while `build` runs, so a module may ask for the modules it reaches.
    pub fn get_or_build<M: 'static>(&self, build: impl FnOnce(&Self) -> M) -> Rc<M> {
        let cached = self.built.borrow().get(&TypeId::of::<M>()).cloned();
        if let Some(module) = cached.and_then(|module| module.downcast::<M>().ok()) {
            return module;
        }
        let module = Rc::new(build(self));
        self.built
            .borrow_mut()
            .insert(TypeId::of::<M>(), Rc::clone(&module) as Rc<dyn Any>);
        module
    }
}
