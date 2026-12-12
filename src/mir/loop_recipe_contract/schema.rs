//! Builder-free recursive Loop recipe schema.

use serde::{Deserialize, Serialize};

use super::ids::{
    LoopBindingKeyV1, LoopNodeKeyV1, LoopValueKeyV1,
};
#[cfg(test)]
pub(crate) use super::producer_id_migration_tests::{
    LoopNodeSourceBindingV1, LoopRecipeProvenanceV1, LoopRecipeSourceBindingV1,
    LoopRecipeSourceOwnerV1, LoopSourcePathStepV1, LoopSourcePathV1,
};

/// Root input whose binding is readable but never carried or written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LoopRecipeReadOnlyInputV1<Class> {
    pub(crate) owner_loop: LoopNodeKeyV1,
    pub(crate) binding: LoopBindingKeyV1,
    pub(crate) class: Class,
    pub(crate) entry_value: LoopValueKeyV1,
}
