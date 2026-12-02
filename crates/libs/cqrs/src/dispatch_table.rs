use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::dispatcher::Core;
use crate::message::Side;

/// Two modules claim one tag.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("[DispatchTable] tag '{tag}' is claimed by more than one module")]
pub struct DuplicateDispatchTag {
    pub tag: String,
}

/// A declared tag that no merged dispatch surface answers.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "[{bus}] declared tags that nothing routes: {}. Is every module's dispatch surface merged at the composition root?",
    .tags.iter().map(|tag| format!("'{tag}'")).collect::<Vec<_>>().join(", ")
)]
pub struct UnroutableTags {
    pub bus: String,
    pub tags: Vec<String>,
}

/// A dispatch reached a bus for a tag its table has no entry for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("[{bus}] no handler registered for '{tag}'")]
pub struct MissingHandler {
    pub bus: String,
    pub tag: String,
}

/// Any of the ways the composition root can be mis-wired, for a boot sequence that `?`s them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WiringError {
    #[error(transparent)]
    DuplicateDispatchTag(#[from] DuplicateDispatchTag),
    #[error(transparent)]
    UnroutableTags(#[from] UnroutableTags),
    #[error(transparent)]
    MissingHandler(#[from] MissingHandler),
}

/// One side's routing table: tag to the dispatcher that owns it, types erased.
pub struct DispatchTable<S: Side> {
    pub(crate) entries: BTreeMap<&'static str, Arc<Core>>,
    side: PhantomData<fn() -> S>,
}

impl<S: Side> Default for DispatchTable<S> {
    fn default() -> Self {
        Self::from_entries(BTreeMap::new())
    }
}

impl<S: Side> DispatchTable<S> {
    pub(crate) fn from_entries(entries: BTreeMap<&'static str, Arc<Core>>) -> Self {
        Self {
            entries,
            side: PhantomData,
        }
    }

    pub fn tags(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.entries.keys().copied()
    }
}

/// Folds each module's dispatch surface into the one table a bus routes through.
pub fn merge_dispatch_tables<S: Side>(
    tables: impl IntoIterator<Item = DispatchTable<S>>,
) -> Result<DispatchTable<S>, DuplicateDispatchTag> {
    let mut merged = BTreeMap::new();
    for table in tables {
        for (tag, core) in table.entries {
            if merged.insert(tag, core).is_some() {
                return Err(DuplicateDispatchTag {
                    tag: tag.to_owned(),
                });
            }
        }
    }
    Ok(DispatchTable::from_entries(merged))
}
