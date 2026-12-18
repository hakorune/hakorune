//! v3 exit contracts, restored from the saved bytes alone: the declared
//! return type goes back into the function, and the one rule the writer
//! checked against (`build_return_exit_contract`, through
//! `refresh_function_return_exit_contract`) builds the contract once. For
//! now only an explicit `i64` return is carried; every Normal exit must then
//! give back a proven i64. A Fault exit returns no value.
use super::integers::{IntegerProofV1, IntegersV1};
use super::shape::error;
use crate::mir::{MirFunction, MirInstruction as MI, MirType};
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Lane;
use serde_json::Value;

pub(super) fn restore_exit_contract(
    function: &mut MirFunction,
    contract: &Value,
    carriers: Option<&[Lane]>,
) -> Result<(), String> {
    let Some(declared) = contract.get("declared_return_type_name") else {
        return Ok(());
    };
    if declared.as_str() != Some("i64") || function.signature.return_type != MirType::Integer {
        return Err(error("exit-contract"));
    }
    function.metadata.declared_return_type_name = Some("i64".to_owned());
    crate::mir::type_contracts::return_exit::refresh_function_return_exit_contract(function);
    // An obligation the rule could not build is refused, never emptied.
    if function.metadata.return_exit_contract.is_none() {
        return Err(error("exit-contract"));
    }
    let integers = IntegersV1::of(function, carriers);
    for block in function.blocks.values() {
        if let Some(MI::Return { value }) = &block.terminator {
            if !value.is_some_and(|value| integers.proves(value, IntegerProofV1::Derived)) {
                return Err(error("exit-value"));
            }
        }
    }
    Ok(())
}
