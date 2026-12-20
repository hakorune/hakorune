//! v3 entry contracts, restored from the saved bytes alone: the declared
//! formals go back into the function, and the one rule the writer checked
//! against (`build_parameter_entry_contracts`, through
//! `refresh_function_parameter_entry_contracts`) builds the contracts once.
//! Explicit `i64` and `usize` contracts use the existing i64 lane.
//! A borrowed tagged formal is unannotated and has no exact numeric contract.
use super::shape::error;
use crate::mir::exact_trivial_parameter_abi::ExactTrivialParameterAbiV1;
use crate::mir::function::MirParamDecl;
use crate::mir::MirFunction;
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Lane;

pub(super) fn restore_contracts(
    function: &mut MirFunction,
    declarations: Vec<MirParamDecl>,
    receiver: bool,
    carriers: Option<&[Lane]>,
) -> Result<(), String> {
    // One declaration per formal; only an instance or Birth definition's
    // first formal is its implicit receiver.
    if declarations.len() != function.params.len()
        || declarations.iter().enumerate().any(|(at, row)| row.implicit_receiver != (receiver && at == 0))
    {
        return Err(error("declared-parameters"));
    }
    if carriers.is_some_and(|lanes| {
        declarations.iter().zip(lanes).any(|(declaration, lane)| {
            *lane == Lane::BorrowedTaggedValue && declaration.declared_type_name.is_some()
        })
    }) {
        return Err(error("entry-contract"));
    }
    let obligations = declarations.iter().filter(|row| !row.implicit_receiver && row.declared_type_name.as_deref()
        .and_then(|name| hakorune_runtime::numeric_contract::exact_values::exact_numeric_mir_type_from_declared_name(
            Some(name), hakorune_runtime::numeric_contract::target::NumericTarget::host()))
        .is_some()).count();
    function.metadata.declared_param_decls = declarations;
    crate::mir::type_contracts::parameter_entry::refresh_function_parameter_entry_contracts(function);
    let contracts = &function.metadata.parameter_entry_contracts;
    // An obligation the rule could not build is refused, never emptied.
    if contracts.len() != obligations {
        return Err(error("entry-contract"));
    }
    for contract in contracts {
        let at = contract.formal_parameter_index;
        let abi = ExactTrivialParameterAbiV1::classify(&contract.declared_type_name)
            .ok_or_else(|| error("entry-contract"))?;
        if function.signature.params.get(at) != Some(&abi.mir_type())
            || carriers.and_then(|lanes| lanes.get(at)) != Some(&Lane::ExistingCallableI64)
        {
            return Err(error("entry-contract"));
        }
    }
    Ok(())
}
