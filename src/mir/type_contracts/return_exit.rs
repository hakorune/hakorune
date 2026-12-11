use crate::mir::function::{
    ReturnExitContract, ReturnExitContractKind, ReturnExitContractOwner, ReturnExitVoidPolicy,
};
use hakorune_runtime::numeric_contract::exact_values::{
    exact_numeric_mir_type_from_declared_name, ExactNumericMirType,
};
use hakorune_runtime::numeric_contract::target::NumericTarget;
use crate::mir::type_contracts::guarantee_matrix::exact_numeric_return_exit_contract_is_active;
use crate::mir::MirFunction;

pub(crate) const RETURN_EXIT_EXACT_NUMERIC_CAPABILITY: &str = "return_exit_exact_numeric";
pub(crate) const RETURN_CONTRACT_CARRIER_MISSING_TAG: &str =
    "[type/return_contract_carrier_missing]";
pub(crate) const RETURN_CONTRACT_CARRIER_DRIFT_TAG: &str = "[type/return_contract_carrier_drift]";
pub(crate) const RETURN_CONTRACT_FALLTHROUGH_TAG: &str =
    "[type/return_contract_fallthrough_forbidden]";

pub(crate) fn refresh_function_return_exit_contract(function: &mut MirFunction) {
    if !exact_numeric_return_exit_contract_is_active() {
        function.metadata.return_exit_contract = None;
        return;
    }
    function.metadata.return_exit_contract =
        build_return_exit_contract(function.metadata.declared_return_type_name.as_deref());
}

fn build_return_exit_contract(declared_type_name: Option<&str>) -> Option<ReturnExitContract> {
    let declared_type_name = declared_type_name?;
    exact_numeric_mir_type_from_declared_name(Some(declared_type_name), NumericTarget::host())?;
    Some(ReturnExitContract {
        contract_id: format!("return-exit:{declared_type_name}"),
        declared_type_name: declared_type_name.to_string(),
        contract_kind: ReturnExitContractKind::ExactNumeric,
        void_policy: ReturnExitVoidPolicy::RejectVoid,
        runtime_check_required: true,
        proof_elision_allowed: false,
        backend_capability_required: RETURN_EXIT_EXACT_NUMERIC_CAPABILITY.to_string(),
        source_return_annotation_present: true,
        owner: ReturnExitContractOwner::FunctionReturnContract,
    })
}

/// The selected C slice transports only `usize` through the existing Integer carrier.
pub(crate) fn selected_usize_return_contract(declared: &str) -> Option<ReturnExitContract> {
    (declared == "usize")
        .then(|| build_return_exit_contract(Some(declared)))
        .flatten()
}

/// Resolve the original return declaration against the selected target.
/// Callers first corroborate the retained contract with the function.
pub(crate) fn selected_usize_return_numeric_type(
    contract: &ReturnExitContract,
    target: NumericTarget,
) -> Option<ExactNumericMirType> {
    let declared = contract.declared_type_name.as_str();
    if selected_usize_return_contract(declared).as_ref() != Some(contract) {
        return None;
    }
    exact_numeric_mir_type_from_declared_name(Some(declared), target)
}

pub(crate) fn validate_return_exit_contract(function: &MirFunction) -> Result<(), String> {
    let expected =
        build_return_exit_contract(function.metadata.declared_return_type_name.as_deref());
    match (&expected, &function.metadata.return_exit_contract) {
        (None, None) => Ok(()),
        (Some(_), None) => Err(format!(
            "{} function={} declared_return={:?}",
            RETURN_CONTRACT_CARRIER_MISSING_TAG,
            function.signature.name,
            function.metadata.declared_return_type_name
        )),
        (None, Some(actual)) => Err(format!(
            "{} function={} unexpected={:?}",
            RETURN_CONTRACT_CARRIER_DRIFT_TAG, function.signature.name, actual
        )),
        (Some(expected), Some(actual)) if expected == actual => Ok(()),
        (Some(expected), Some(actual)) => Err(format!(
            "{} function={} expected={:?} actual={:?}",
            RETURN_CONTRACT_CARRIER_DRIFT_TAG, function.signature.name, expected, actual
        )),
    }
}

/// Exact completed result ABI for i64-origin queries. An unannotated Integer
/// result keeps its existing ABI; explicit other scalar spellings do not.
pub(crate) fn exact_i64_return_abi(
    function: &MirFunction,
) -> Option<crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1> {
    use crate::mir::exact_trivial_scalar_abi::ExactTrivialScalarAbiV1;
    if function.signature.return_type != crate::mir::MirType::Integer {
        return None;
    }
    match function.metadata.declared_return_type_name.as_deref() {
        None => Some(ExactTrivialScalarAbiV1::I64),
        Some(name) => ExactTrivialScalarAbiV1::classify(name)
            .filter(|abi| *abi == ExactTrivialScalarAbiV1::I64),
    }
}

#[cfg(test)]
mod tests;
