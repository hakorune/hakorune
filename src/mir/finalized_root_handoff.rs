//! Final artifact ownership shared by root families.
//! The pipeline owns this product while the backend view borrows it. Retaining
//! a source product does not issue source meaning or backend admission.

use crate::mir::normal_callable_semantic_package::{
    BirthAbiHandoffV1, EmittedNamedArrayRequirementV1, FinalizedBirthActualsV1,
    FinalizedRootResultAbiV1, FinalizedRootSourceHandoffV1, VerifiedCallableResultContractCohortV1,
};
use hakorune_mir_defs::CanonicalSameModuleCallableKeyV1;

/// Final artifact handoff for one exact callable or Script root, or a Module.
/// It is an opaque retention of source products, never a source or ABI issuer.
#[derive(Debug)]
pub(crate) enum FinalizedRootHandoffV1 {
    Module {
        callables: Option<VerifiedCallableResultContractCohortV1>,
        named_arrays: Box<[EmittedNamedArrayRequirementV1]>,
    },
    Script {
        root: crate::mir::builder::FinalizedScriptRootV1,
        callables: Option<VerifiedCallableResultContractCohortV1>,
        named_arrays: Box<[EmittedNamedArrayRequirementV1]>,
    },
    /// One exact callable root; `births` is empty when no Birth was selected.
    /// A component has the same source products and no `root_key`.
    Callable {
        root_key: Option<String>,
        named_arrays: Box<[EmittedNamedArrayRequirementV1]>,
        callables: Option<VerifiedCallableResultContractCohortV1>,
        root_source: Option<FinalizedRootSourceHandoffV1>,
        birth_actuals: Box<[FinalizedBirthActualsV1]>,
        births: Box<[BirthAbiHandoffV1]>,
    },
}

impl FinalizedRootHandoffV1 {
    pub(crate) fn validate_named_arrays(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<(), String> {
        validate_named_array_handoff_inputs(module, self.callables(), self.named_arrays(),
            &mut |owner, caller| match (self.callables(), self.root_source()) {
                (Some(cohort), Some(source)) => source.corroborates_root_array_caller_v1(cohort, owner, caller),
                _ => Ok(false),
            })
    }

    pub(crate) fn named_arrays(&self) -> &[EmittedNamedArrayRequirementV1] {
        match self {
            Self::Module { named_arrays, .. }
            | Self::Script { named_arrays, .. }
            | Self::Callable { named_arrays, .. } => named_arrays,
        }
    }

    pub(crate) fn callables(&self) -> Option<&VerifiedCallableResultContractCohortV1> {
        match self {
            Self::Module { callables, .. }
            | Self::Script { callables, .. }
            | Self::Callable { callables, .. } => callables.as_ref(),
        }
    }

    pub(crate) fn script_root(&self) -> Option<&crate::mir::builder::FinalizedScriptRootV1> {
        match self {
            Self::Script { root, .. } => Some(root),
            Self::Module { .. } | Self::Callable { .. } => None,
        }
    }

    pub(crate) fn root_key(&self) -> Option<&str> {
        match self {
            Self::Module { .. } | Self::Script { .. } => None,
            Self::Callable { root_key, .. } => root_key.as_deref(),
        }
    }

    pub(crate) fn root_result(
        &self,
        module: &crate::mir::MirModule,
    ) -> Result<Option<FinalizedRootResultAbiV1>, String> {
        match self.root_source() {
            Some(source) => source.result_abi(module),
            None => Ok(None),
        }
    }

    pub(crate) fn root_source(&self) -> Option<&FinalizedRootSourceHandoffV1> {
        match self {
            Self::Module { .. } | Self::Script { .. } => None,
            Self::Callable { root_source, .. } => root_source.as_ref(),
        }
    }

    /// All checked Birth call actuals, retained once at the final handoff.
    /// Each row carries its caller owner and exact source site; consumers must
    /// match those rows against the physical caller function instead of using
    /// ValueId alone.
    pub(crate) fn birth_actuals(&self) -> Option<&[FinalizedBirthActualsV1]> {
        match self {
            Self::Module { .. } | Self::Script { .. } => None,
            Self::Callable { birth_actuals, .. } => Some(birth_actuals),
        }
    }

    pub(crate) fn births(&self) -> Option<&[BirthAbiHandoffV1]> {
        match self {
            Self::Module { .. } | Self::Script { .. } => None,
            Self::Callable { births, .. } => Some(births),
        }
    }
}

/// The original cohort lends its rows before an affine handoff consumes them.
/// Finalized consumers use the same source-owner and physical coverage checks.
pub(crate) fn validate_named_array_handoff_inputs(
    module: &crate::mir::MirModule,
    callables: Option<&VerifiedCallableResultContractCohortV1>,
    rows: &[EmittedNamedArrayRequirementV1],
    root_caller: &mut dyn FnMut(crate::mir::resolved_semantics::FunctionOwnerIdV1,
        &CanonicalSameModuleCallableKeyV1) -> Result<bool, String>,
) -> Result<(), String> {
    for row in rows {
        let key = crate::mir::builder::SelectedNormalCallableKeyV1::Cataloged(row.caller().clone());
        let agrees = match callables.and_then(|cohort| cohort.completed_result(&key)) {
            Some(result) => result.owner() == row.owner(),
            None if matches!(row, EmittedNamedArrayRequirementV1::OwnedHolder(_)) =>
                root_caller(row.owner(), row.caller())?,
            None => false,
        };
        if !agrees {
            return Err(crate::mir::named_array_obligation::fault(
                "handoff-source-owner-mismatch",
            ));
        }
    }
    crate::mir::normal_callable_semantic_package::validate_named_array_coverage(module, rows)
}

/// Null comparisons whose result Resolve fixed and the final MIR confirmed:
/// the defining function, the comparison's dst and its Normal result. The
/// executable writers transcribe the result; the published MIR is unchanged.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ProvenNullComparisonsV1 {
    results: std::collections::BTreeMap<(String, crate::mir::ValueId), bool>,
}

impl ProvenNullComparisonsV1 {
    pub(crate) fn insert(&mut self, function: String, dst: crate::mir::ValueId, result: bool) -> Result<(), String> {
        match self.results.insert((function, dst), result) {
            Some(previous) if previous != result => Err("[freeze:contract][null-comparison/result-conflict]".into()),
            _ => Ok(()),
        }
    }
    pub(crate) fn result(&self, function: &str, dst: crate::mir::ValueId) -> Option<bool> {
        self.results.get(&(function.to_owned(), dst)).copied()
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.results.is_empty()
    }
}
