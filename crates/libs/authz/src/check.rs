use std::marker::PhantomData;
use std::sync::Arc;

use futures::future::BoxFuture;

use crate::config::{AuthzConfig, ScopedResource};

pub type CheckResult<C> = Result<bool, <C as AuthzConfig>::CheckFailure>;

/// A boolean predicate over `(caller, resource)`. A check takes its data source as an argument
/// where it is constructed and closes over it, so the registry holds fully closed checks.
pub trait Check<C: AuthzConfig, R: Send + Sync + ?Sized>: Send + Sync + 'static {
    fn check<'a>(&'a self, caller: &'a C::Caller, resource: &'a R)
    -> BoxFuture<'a, CheckResult<C>>;
}

impl<C, R, F> Check<C, R> for F
where
    C: AuthzConfig,
    R: Send + Sync + ?Sized,
    F: for<'a> Fn(&'a C::Caller, &'a R) -> BoxFuture<'a, CheckResult<C>> + Send + Sync + 'static,
{
    fn check<'a>(
        &'a self,
        caller: &'a C::Caller,
        resource: &'a R,
    ) -> BoxFuture<'a, CheckResult<C>> {
        self(caller, resource)
    }
}

pub type BoxCheck<C, R> = Arc<dyn Check<C, R>>;
/// The check type registered for a scoped resource's actions.
pub type CheckFor<C, R> = BoxCheck<C, <R as ScopedResource>::Loaded>;
/// The check type registered for an unscoped resource's actions.
pub type UnscopedCheck<C> = BoxCheck<C, ()>;

/// Boxes a closure as a check; the types are inferred from where it is used.
pub fn check_fn<C, R, F>(check: F) -> BoxCheck<C, R>
where
    C: AuthzConfig,
    R: Send + Sync + ?Sized + 'static,
    F: for<'a> Fn(&'a C::Caller, &'a R) -> BoxFuture<'a, CheckResult<C>> + Send + Sync + 'static,
{
    Arc::new(check)
}

/// A check that inspects only the caller, so one value serves scoped and unscoped resources.
pub struct CallerCheck<C, F> {
    check: F,
    config: PhantomData<fn() -> C>,
}

pub fn caller_check<C, F>(check: F) -> CallerCheck<C, F>
where
    C: AuthzConfig,
    F: for<'a> Fn(&'a C::Caller) -> BoxFuture<'a, CheckResult<C>> + Send + Sync + 'static,
{
    CallerCheck {
        check,
        config: PhantomData,
    }
}

impl<C, F> CallerCheck<C, F>
where
    C: AuthzConfig,
    F: for<'a> Fn(&'a C::Caller) -> BoxFuture<'a, CheckResult<C>> + Send + Sync + 'static,
{
    /// This caller check, boxed as a check over resource `R`.
    pub fn for_resource<R: Send + Sync + ?Sized + 'static>(self) -> BoxCheck<C, R> {
        Arc::new(self)
    }
}

impl<C, R, F> Check<C, R> for CallerCheck<C, F>
where
    C: AuthzConfig,
    R: Send + Sync + ?Sized,
    F: for<'a> Fn(&'a C::Caller) -> BoxFuture<'a, CheckResult<C>> + Send + Sync + 'static,
{
    fn check<'a>(&'a self, caller: &'a C::Caller, _: &'a R) -> BoxFuture<'a, CheckResult<C>> {
        (self.check)(caller)
    }
}

struct AnyOf<C: AuthzConfig, R: Send + Sync + ?Sized + 'static>(Vec<BoxCheck<C, R>>);
struct AllOf<C: AuthzConfig, R: Send + Sync + ?Sized + 'static>(Vec<BoxCheck<C, R>>);

/// OR: true as soon as one check is; false with no checks — denying is the safer floor.
pub fn any_of<C: AuthzConfig, R: Send + Sync + ?Sized + 'static>(
    checks: Vec<BoxCheck<C, R>>,
) -> BoxCheck<C, R> {
    Arc::new(AnyOf(checks))
}

/// AND: false as soon as one check is; true (vacuously) with no checks.
pub fn all_of<C: AuthzConfig, R: Send + Sync + ?Sized + 'static>(
    checks: Vec<BoxCheck<C, R>>,
) -> BoxCheck<C, R> {
    Arc::new(AllOf(checks))
}

impl<C: AuthzConfig, R: Send + Sync + ?Sized + 'static> Check<C, R> for AnyOf<C, R> {
    fn check<'a>(
        &'a self,
        caller: &'a C::Caller,
        resource: &'a R,
    ) -> BoxFuture<'a, CheckResult<C>> {
        Box::pin(async move {
            for check in &self.0 {
                if check.check(caller, resource).await? {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }
}

impl<C: AuthzConfig, R: Send + Sync + ?Sized + 'static> Check<C, R> for AllOf<C, R> {
    fn check<'a>(
        &'a self,
        caller: &'a C::Caller,
        resource: &'a R,
    ) -> BoxFuture<'a, CheckResult<C>> {
        Box::pin(async move {
            for check in &self.0 {
                if !check.check(caller, resource).await? {
                    return Ok(false);
                }
            }
            Ok(true)
        })
    }
}
