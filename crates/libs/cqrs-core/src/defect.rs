use std::any::Any;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

/// A failure no caller is expected to handle: a wiring mistake, a broken invariant, a panic.
///
/// The equivalent of an Effect defect. It carries the error that caused it, so a boot check or a
/// test can name the condition (`defect.downcast_ref::<MissingHandler>()`) instead of matching a
/// message string.
#[derive(Clone)]
pub struct Defect(Arc<dyn Error + Send + Sync + 'static>);

impl Defect {
    pub fn new<E: Error + Send + Sync + 'static>(error: E) -> Self {
        Self(Arc::new(error))
    }

    pub fn msg(message: impl Into<String>) -> Self {
        Self::new(DefectMessage(message.into()))
    }

    pub fn from_panic(payload: Box<dyn Any + Send>) -> Self {
        let message = if let Some(text) = payload.downcast_ref::<&str>() {
            (*text).to_owned()
        } else if let Some(text) = payload.downcast_ref::<String>() {
            text.clone()
        } else {
            "a handler panicked with a non-string payload".to_owned()
        };
        Self::new(HandlerPanicked { message })
    }

    pub fn downcast_ref<E: Error + 'static>(&self) -> Option<&E> {
        self.0.downcast_ref::<E>()
    }

    pub fn is<E: Error + 'static>(&self) -> bool {
        self.downcast_ref::<E>().is_some()
    }

    pub fn error(&self) -> &(dyn Error + Send + Sync + 'static) {
        &*self.0
    }
}

impl fmt::Debug for Defect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Defect").field(&self.0).finish()
    }
}

impl fmt::Display for Defect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl Error for Defect {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&*self.0)
    }
}

/// A defect raised from a plain message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct DefectMessage(pub String);

/// A handler (or a middleware, or an extractor) panicked; the panic was caught at the dispatch.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("handler panicked: {message}")]
pub struct HandlerPanicked {
    pub message: String,
}

/// What a dispatch fails with: the failure its message declares, or a defect.
#[derive(Debug, Clone)]
pub enum Failure<E> {
    Expected(E),
    Defect(Defect),
}

impl<E> Failure<E> {
    pub fn defect(error: impl Error + Send + Sync + 'static) -> Self {
        Self::Defect(Defect::new(error))
    }

    pub fn expected(&self) -> Option<&E> {
        match self {
            Self::Expected(error) => Some(error),
            Self::Defect(_) => None,
        }
    }

    pub fn as_defect(&self) -> Option<&Defect> {
        match self {
            Self::Expected(_) => None,
            Self::Defect(defect) => Some(defect),
        }
    }

    pub fn into_expected(self) -> Result<E, Defect> {
        match self {
            Self::Expected(error) => Ok(error),
            Self::Defect(defect) => Err(defect),
        }
    }

    pub fn map_expected<F>(self, map: impl FnOnce(E) -> F) -> Failure<F> {
        match self {
            Self::Expected(error) => Failure::Expected(map(error)),
            Self::Defect(defect) => Failure::Defect(defect),
        }
    }

    /// Treats the declared failure as a defect too — for a caller with nowhere to send it.
    pub fn or_die(self) -> Defect
    where
        E: fmt::Debug,
    {
        match self {
            Self::Expected(error) => Defect::msg(format!("unhandled failure: {error:?}")),
            Self::Defect(defect) => defect,
        }
    }
}

impl<E> From<E> for Failure<E> {
    fn from(error: E) -> Self {
        Self::Expected(error)
    }
}

impl<E: fmt::Display> fmt::Display for Failure<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expected(error) => fmt::Display::fmt(error, f),
            Self::Defect(defect) => write!(f, "defect: {defect}"),
        }
    }
}

impl<E: Error + 'static> Error for Failure<E> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Expected(error) => Some(error),
            Self::Defect(defect) => Some(defect.error()),
        }
    }
}
