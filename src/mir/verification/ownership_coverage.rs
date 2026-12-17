//! How far the finished module's ownership checks reached. A successful
//! verification only reports that the checks which ran found no error; this
//! says whether every exit of every function was among them.

use crate::mir::{MirFunction, MirModule, MirType};
use std::collections::BTreeMap;

/// One function whose exits the checks did not confirm, with the exit and
/// the reason the source validation kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnconfirmedOwnershipV1 {
    pub(crate) function: String,
    pub(crate) exit: Option<String>,
    pub(crate) reason: &'static str,
}

/// One finished function's real owner, borrowed from the finished ledger, and
/// what its source exit validation confirmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExitOwnershipRowV1 {
    pub(crate) owner: crate::mir::resolved_semantics::FunctionOwnerIdV1,
    /// The finished Birth take table (`None`: not collected).
    pub(crate) birth_takes: Option<std::collections::BTreeMap<
        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        std::collections::BTreeSet<u32>,
    >>,
    /// The ordinary-take supply (`None`: not collected).
    pub(crate) take: Option<FinalTakeSupplyV1>,
    pub(crate) exits: Result<(), UnconfirmedOwnershipV1>,
}

/// The ordinary-take contracts the final Verify borrows for one finished
/// function, from the same source the artifact move check reads: the call
/// take table, and the function's own move frame when the source lends one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FinalTakeSupplyV1 {
    pub(crate) call_takes: std::collections::BTreeMap<
        hakorune_mir_defs::CanonicalSameModuleCallableKeyV1,
        std::collections::BTreeMap<u32, hakorune_mir_defs::CanonicalObjectIdV1>,
    >,
    pub(crate) frame: Option<FinalTakeFrameV1>,
}

/// Source aliases, initial publications, entry ABI (owned parameters arrive
/// owned at entry) and Shared descriptors of one move function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FinalTakeFrameV1 {
    pub(crate) parameters: Vec<crate::mir::ownership_ssa::MirOwnershipKindV1>,
    pub(crate) owned_parameters: std::collections::BTreeMap<crate::mir::ValueId, hakorune_mir_defs::CanonicalObjectIdV1>,
    pub(crate) aliases: std::collections::BTreeMap<crate::mir::ValueId, crate::mir::ValueId>,
    pub(crate) initially_published: std::collections::BTreeSet<crate::mir::ValueId>,
    pub(crate) shared_descriptors: Vec<crate::mir::instruction::SharedDescriptorV1>,
}

/// Exit ownership rows recorded by the source validation, keyed by the
/// finished function symbol.
pub(crate) type ExitOwnershipRowsV1 = BTreeMap<String, ExitOwnershipRowV1>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnershipCoverageV1 {
    unconfirmed: Vec<UnconfirmedOwnershipV1>,
}

impl OwnershipCoverageV1 {
    /// Nothing examined the module: every exit stays unconfirmed.
    pub(crate) fn unexamined() -> Self {
        Self {
            unconfirmed: vec![UnconfirmedOwnershipV1 {
                function: String::new(),
                exit: None,
                reason: "ownership-not-examined",
            }],
        }
    }

    /// Each function is confirmed by its source exit validation row, by the
    /// counted proof the final Verify requires, or by carrying no value that
    /// can own anything. Every other function stays unconfirmed.
    pub(crate) fn for_module(module: &MirModule, rows: &ExitOwnershipRowsV1) -> Self {
        let mut unconfirmed = Vec::new();
        for (symbol, function) in &module.functions {
            match rows.get(symbol).map(|row| &row.exits) {
                Some(Ok(())) => {}
                Some(Err(row)) => unconfirmed.push(row.clone()),
                None if crate::mir::ownership_ssa::contains_counted_box_v1(function) => {}
                None if carries_no_owned_values(function) => {}
                None => unconfirmed.push(UnconfirmedOwnershipV1 {
                    function: symbol.clone(),
                    exit: None,
                    reason: "outside-exit-validation",
                }),
            }
        }
        Self { unconfirmed }
    }

    pub(crate) fn is_complete(&self) -> bool {
        self.unconfirmed.is_empty()
    }

    pub(crate) fn unconfirmed(&self) -> &[UnconfirmedOwnershipV1] {
        &self.unconfirmed
    }
}

/// Only plain numbers and Bool move through the function: no parameter,
/// result or value can hold a Box, a String, a container or an unknown
/// value, and no row asks for lifecycle validation.
fn carries_no_owned_values(function: &MirFunction) -> bool {
    let plain = |ty: &MirType| matches!(ty, MirType::Integer | MirType::Float | MirType::Bool | MirType::Void);
    function.signature.params.iter().all(plain)
        && plain(&function.signature.return_type)
        && !asks_for_lifecycle_validation(function)
        // The existing definition index names every defined value.
        && crate::mir::value_origin::build_value_def_map(function)
            .keys()
            .all(|value| function.metadata.value_types.get(value).is_some_and(plain))
}

fn asks_for_lifecycle_validation(function: &MirFunction) -> bool {
    function.blocks.values().flat_map(|block| block.all_instructions())
        .any(|row| row.requires_lifecycle_validation())
}
