//! Bidirectional final Call coverage, demanded before ordinary result filtering.
//! Metadata selects inspection; original source and finished packets prove it.
use super::*;
use hakorune_mir_ir::PhysicalCallableLaneCarrierV1 as Carrier;
use crate::mir::normal_callable_semantic_package::BorrowedCallArgumentOriginV1;
use crate::mir::verification::geometry::FunctionVerificationGeometry;
use crate::mir::MirModule;

#[path = "borrowed_call_uses.rs"]
mod borrowed_uses;
#[cfg(test)]
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) use borrowed_uses::verify_original_formal_return;
#[cfg(test)]
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) use borrowed_uses::projection_fixture;

pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn verify_borrowed_call_incoming<
    'module,
>(
    program: &PublishedLifecyclePhysicalProgramV1<'module>,
    module: &MirModule,
) -> Result<
    (
        BTreeMap<
            (usize, crate::mir::BasicBlockId, usize),
            BorrowedCallIncomingV1<'module>,
        >,
        BTreeMap<u32, ClosedBorrowedEntryV1>,
    ),
    String,
> {
    let take_contracts = match program.handoff().root_source() {
        Some(source) => source.take_call_contracts_v1()?,
        None => BTreeMap::new(),
    };
    let mut callees = BTreeMap::new();
    for function in program.functions() {
        let Some(carriers) = function.param_carriers() else {
            continue;
        };
        if !carriers.contains(&Carrier::BorrowedTaggedValue)
            && !function.role().ordinary_target().is_some_and(|key| take_contracts.contains_key(key)) {
            continue;
        }
        if let PublishedLifecyclePhysicalFunctionRoleV1::BirthUnit { abi } = function.role() {
            let source = program.handoff().root_source().ok_or_else(|| fault("borrowed-incoming/source-missing"))?;
            let callee = module.functions.get(function.name()).ok_or_else(|| fault("birth-caller-draft-missing"))?;
            source.validate_birth_text_entry_v1(abi, callee)?;
            continue;
        }
        let key = function
            .role()
            .ordinary_target()
            .ok_or_else(|| fault("borrowed-incoming/nonordinary-carrier"))?;
        if !matches!(
            key.namespace(),
            hakorune_mir_defs::SameModuleCallableNamespaceV1::InstanceBoxMethod
                | hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
        ) || (key.namespace()
            == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
            && !matches!(
                function.role(),
                PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryI64 { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryText { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryNullableText { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryBool { .. }
                    | PublishedLifecyclePhysicalFunctionRoleV1::OrdinaryDynamicCarrier { .. }
            ))
            || carriers.len() != function.params().len()
            || callees.insert(key, function).is_some()
        {
            return Err(fault("borrowed-incoming/callee-metadata"));
        }
    }
    let Some(source) = program.handoff().root_source() else {
        return if callees.is_empty() {
            Ok((BTreeMap::new(), BTreeMap::new()))
        } else {
            Err(fault("borrowed-incoming/source-missing"))
        };
    };
    // Source-declared entries are complete-empty by contract, so validate
    // their original physical declaration before walking executable calls.
    // This keeps malformed declaration parameters at the declaration gate
    // instead of reporting a downstream call projection mismatch first.
    let callables = program
        .handoff()
        .callables()
        .ok_or_else(|| fault("borrowed-incoming/declaration-owner"))?;
    let declarations = source.borrowed_declaration_keys_v1(callables)?;
    for key in &declarations {
        let owner = callables
            .owner_for_canonical_key(key)
            .ok_or_else(|| fault("borrowed-incoming/declaration-owner"))?;
        let symbol = module
            .canonical_callable_definition_symbol(key)
            .ok_or_else(|| fault("borrowed-incoming/declaration-target"))?;
        let function = module
            .functions
            .get(symbol)
            .ok_or_else(|| fault("borrowed-incoming/callee-function-missing"))?;
        source.borrowed_declaration_for_function_v1(owner, key, function)?;
    }
    let mut physical = BTreeMap::new();
    // Inspect every caller and every Call result, including Birth/Unit/Handle.
    for (caller_index, function) in program.functions().iter().enumerate() {
        for block in function.blocks() {
            for instruction in block
                .instructions()
                .iter()
                .copied()
                .chain(std::iter::once(block.terminator()))
            {
                let MirInstruction::Invoke {
                    operation: InvokeOperation::Call { call, result },
                    ..
                } = instruction.instruction()
                else {
                    continue;
                };
                let callee = match &call.callee {
                    Callee::SameModuleInstance { key, .. } => callees.get(key).copied(),
                    Callee::Global(global) => {
                        let mut matching = Vec::new();
                        for (key, function) in &callees {
                            if key.namespace()
                                == hakorune_mir_defs::SameModuleCallableNamespaceV1::StaticBoxMethod
                                && &key.canonical_global_target_v1()? == global
                            {
                                let symbol = module
                                    .canonical_callable_definition_symbol(key)
                                    .ok_or_else(|| {
                                        fault("borrowed-incoming/static-definition-missing")
                                    })?;
                                if symbol != function.name() {
                                    return Err(fault("borrowed-incoming/static-definition-drift"));
                                }
                                matching.push(*function);
                            }
                        }
                        if matching.len() > 1 {
                            return Err(fault("borrowed-incoming/static-definition-duplicate"));
                        }
                        matching.pop()
                    }
                    _ => None,
                };
                let Some(callee) = callee else {
                    continue;
                };
                // The callee's published role names the one result contract
                // its call sites may carry — scalar transport or the
                // checked-release object transport. `Map` roles remain
                // unadmitted on the borrowed lane.
                let expected = callee.role().ordinary_result()
                    .filter(|result| *result != InvokeCallResultKind::Map)
                    .ok_or_else(|| fault("borrowed-incoming/result-mismatch"))?;
                if *result != expected {
                    return Err(fault("borrowed-incoming/result-mismatch"));
                }
                if physical
                    .insert(
                        (caller_index, block.id(), instruction.index() as usize),
                        (call, result),
                    )
                    .is_some()
                {
                    return Err(fault("borrowed-incoming/physical-coordinate-duplicate"));
                }
            }
        }
    }
    let mut uses = borrowed_uses::BorrowedCallUses::default();
    let mut witnessed = BTreeMap::new();
    let mut owners = BTreeMap::new();
    let mut incoming = BTreeSet::new();
    let mut original = BTreeSet::new();
    source.visit_finalized_borrowed_call_nodes_v1(
        module,
        |packet, arguments, caller, (block, index), copies| {
            uses.receiver(source, packet, arguments, caller, (block, index), copies)?;
            let row = packet;
            let selected_source = packet.selects_borrowed_source(arguments);
            let callee = callees.get(row.target());
            if !selected_source && callee.is_none() {
                return Ok(());
            }
            let Some(callee) = callee else {
                source
                    .borrowed_finalized_call_actuals_v1(packet)?
                    .ok_or_else(|| fault("borrowed-incoming/actuals-missing"))?;
                return Err(fault("borrowed-incoming/callee-carrier-missing"));
            };
            let first_entry = !owners.contains_key(row.target());
            if let Some(previous) = owners.insert(row.target().clone(), row.callee_owner()) {
                if previous != row.callee_owner() {
                    return Err(fault("borrowed-incoming/callee-owner"));
                }
            }
            let callee_function = module
                .functions
                .get(callee.name())
                .ok_or_else(|| fault("borrowed-incoming/callee-function-missing"))?;
            let entry = source.borrowed_ordinary_entry_source_for_function_v1(
                row.callee_owner(),
                callee_function,
            )?;
            let values = source.borrowed_ordinary_entry_values_v1(row.callee_owner())?;
            let object_views = source.borrowed_ordinary_formal_object_views_v1(row.callee_owner(), callee_function)?;
            let offset = usize::from(callee.role().has_receiver());
            let carriers = callee.param_carriers().expect("selected borrowed column");
            let takes = take_contracts.get(row.target());
            let take_slots: BTreeSet<_> = takes.into_iter().flat_map(|rows| rows.keys())
                .map(|ordinal| *ordinal as usize + offset).collect();
            let mut selected_slots: BTreeSet<_> = carriers
                .iter()
                .enumerate()
                .filter_map(|(slot, carrier)| {
                    (*carrier == Carrier::BorrowedTaggedValue).then_some(slot)
                })
                .collect();
            if !selected_slots.is_disjoint(&take_slots) { return Err(fault("borrowed-incoming/entry-coverage")); }
            selected_slots.extend(take_slots.iter().copied());
            let mut proven_slots = BTreeSet::new();
            for (ordinal, binding, value) in values.iter() {
                let slot = *ordinal as usize + offset;
                if callee.params().get(slot) != Some(value)
                    || carriers.get(slot) != Some(&if take_slots.contains(&slot) { Carrier::ExistingCallableI64 } else { Carrier::BorrowedTaggedValue })
                {
                    return Err(fault("borrowed-incoming/entry-correspondence"));
                }
                if let Some(object) = takes.and_then(|rows| rows.get(ordinal)) {
                    if object_views.get(binding) != Some(object) {
                        return Err(fault("borrowed-incoming/entry-correspondence"));
                    }
                }
                proven_slots.insert(slot);
            }
            if selected_slots != proven_slots {
                return Err(fault("borrowed-incoming/entry-coverage"));
            }
            for target in entry.incoming_targets() {
                let target = target?;
                if target.target() != row.target() || target.callee_owner() != row.callee_owner() {
                    return Err(fault("borrowed-incoming/source-target"));
                }
                incoming.insert(target.call_site().clone());
            }
            let actuals = source
                .borrowed_finalized_call_actuals_v1(packet)?
                .ok_or_else(|| fault("borrowed-incoming/actuals-missing"))?;
            // Source use admissions are function obligations; incoming actuals
            // and their entry correspondence remain checked on every call.
            if first_entry {
                uses.entry(source, row.callee_owner(), callee_function)?;
            }
            let caller_owner = row.call_site().owner();
            let caller_entry = if source.has_borrowed_ordinary_entry_v1(caller_owner) {
                source.borrowed_ordinary_entry_source_for_function_v1(caller_owner, caller)?;
                source.borrowed_ordinary_entry_values_v1(caller_owner)?
            } else {
                Box::new([])
            };
            let origins = source.borrowed_call_entry_origins_v1(packet, actuals, caller, &caller_entry)?;
            let formals: BTreeMap<_, _> = origins.iter().filter_map(|(&ordinal, origin)| match *origin {
                BorrowedCallArgumentOriginV1::Formal { binding, formal } => Some((ordinal, (binding, formal))),
                BorrowedCallArgumentOriginV1::Rebound { .. } | BorrowedCallArgumentOriginV1::CheckedNormal { .. } => None,
            }).collect();
            let entry_operands = formals.iter().filter_map(|(&ordinal, &(_, formal))| {
                caller_entry.iter().find(|(_, root, _)| *root == formal)
                    .map(|(_, _, value)| (ordinal, *value))
            }).collect();
            uses.call(caller, (block, index), copies, &caller_entry, &formals)?;
            source.visit_finished_checked_text_arguments_v1(packet, caller, |formal, value, coordinate| {
                uses.checked_text_argument(caller, formal, value, coordinate)
            })?;
            uses.guarded_call(row.call_site(), caller, (block, index), formals)?;
            original.insert(row.call_site().clone());
            let mut callers = program
                .functions()
                .iter()
                .enumerate()
                .filter(|(_, function)| function.name() == caller.signature.name);
            let caller_index = callers
                .next()
                .ok_or_else(|| fault("borrowed-incoming/caller-missing"))?
                .0;
            if callers.next().is_some() {
                return Err(fault("borrowed-incoming/caller-duplicate"));
            }
            let coordinate = (caller_index, block, index);
            let published_call = physical
                .get(&coordinate)
                .ok_or_else(|| fault("borrowed-incoming/coordinate-mismatch"))?;
            corroborate_final_call(published_call.0, *published_call.1, caller, (block, index))?;
            for (ordinal, origin) in origins {
                if let BorrowedCallArgumentOriginV1::Rebound { producer }
                    | BorrowedCallArgumentOriginV1::CheckedNormal { producer } = origin
                {
                    verify_integer_argument(
                        &FunctionVerificationGeometry::new(caller),
                        published_call.0.args.get(ordinal as usize).copied(),
                        producer,
                    )?;
                }
            }
            let mut computed_operands = BTreeMap::new();
            for actual in actuals {
                if let Some(operand) = packet.borrowed_computed_argument_operand_v1(actual.ordinal,
                    crate::mir::normal_callable_semantic_package::CallValidationContextV1::Finalized(source))? {
                    if !matches!(operand, crate::mir::instruction::StringInvokeOperand::OwnedString(value)
                        | crate::mir::instruction::StringInvokeOperand::NormalInteger(value)
                        | crate::mir::instruction::StringInvokeOperand::DynamicCarrier(value)
                        if published_call.0.args.get(actual.ordinal as usize) == Some(&value))
                        || computed_operands.insert(actual.ordinal, operand).is_some() {
                        return Err(fault("borrowed-incoming/text-operand"));
                    }
                }
            }
            uses.computed_call(caller, (block, index), actuals, &computed_operands)?;
            uses.arrivals(actuals, &computed_operands);
            if witnessed.insert(coordinate, BorrowedCallIncomingV1 { actuals, computed_operands, entry_operands }).is_some() {
                return Err(fault("borrowed-incoming/coordinate-mismatch"));
            }
            Ok(())
        },
    )?;
    // A complete-empty declaration has no packet and no physical call coordinate.
    // Resolve its original owner independently; real incoming coverage stays exact.
    let mut source_only = Vec::new();
    for (key, callee) in &callees {
        if owners.contains_key(*key) {
            continue;
        }
        if module.canonical_callable_definition_symbol(key) != Some(callee.name()) {
            return Err(fault("borrowed-incoming/declaration-target"));
        }
        if !declarations.contains(*key) {
            source_only.push(*key);
            continue;
        }
        if !callee.role().has_receiver() {
            return Err(fault("borrowed-incoming/declaration-target"));
        }
        let function = module
            .functions
            .get(callee.name())
            .ok_or_else(|| fault("borrowed-incoming/callee-function-missing"))?;
        let owner = callables
            .owner_for_canonical_key(key)
            .ok_or_else(|| fault("borrowed-incoming/declaration-owner"))?;
        if callee.params() != function.params.as_slice()
            || callee.param_carriers() != function.metadata.physical_param_carriers.as_deref()
        {
            return Err(fault("borrowed-incoming/declaration-projection"));
        }
        uses.entry(source, owner, function)?;
        owners.insert((*key).clone(), owner);
    }
    // Physical calls were censused before this source selection. Dropping an
    // uncalled declaration cannot forgive a missing incoming witness.
    for key in source_only { callees.remove(key); }
    if owners.len() != callees.len()
        || incoming != original
        || witnessed.keys().copied().collect::<BTreeSet<_>>() != physical.keys().copied().collect()
    {
        return Err(fault("borrowed-incoming/coverage-mismatch"));
    }
    source.with_owned_field_write_functions_v1(module, |owner, function|
        uses.local_field_writes_entry(source, owner, function))?;
    let object_views = uses.finish(program, module)?;
    Ok((witnessed, object_views))
}

fn verify_integer_argument(
    function: &FunctionVerificationGeometry<'_>,
    operand: Option<crate::mir::ValueId>,
    producer: crate::mir::ValueId,
) -> Result<(), String> {
    if operand != Some(producer) || !crate::mir::verification::check_borrowed_call_integer_v1(function, producer) {
        return Err(fault("borrowed-incoming/integer-argument-producer"));
    }
    Ok(())
}

/// Exact consumer boundary: a coordinate alone cannot prove a published Call.
pub(in crate::mir::compiler::normal_default_pipeline::published_backend_view) fn corroborate_final_call(
    published: &crate::mir::definitions::MirCall,
    published_result: InvokeCallResultKind,
    caller: &crate::mir::MirFunction,
    (block, index): (crate::mir::BasicBlockId, usize),
) -> Result<(), String> {
    let actual = caller
        .blocks
        .get(&block)
        .and_then(|block| block.all_instructions().nth(index))
        .ok_or_else(|| fault("borrowed-incoming/actual-coordinate-missing"))?;
    if !matches!(actual, MirInstruction::Invoke {
        operation: InvokeOperation::Call { call, result }, ..
    } if call == published && *result == published_result)
    {
        return Err(fault("borrowed-incoming/actual-call-mismatch"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::verify_integer_argument;
    use crate::mir::instruction::InvokeOperation;
    use crate::mir::verification::geometry::FunctionVerificationGeometry;
    use crate::mir::{
        BasicBlock, BasicBlockId, ConstValue, EffectMask, MirFunction,
        MirInstruction, MirType, ValueId,
    };

    #[test]
    fn borrowed_integer_argument_checks_both_phi_arms_and_normal_invoke_edge() {
        let [entry, invoke, normal, fault, other, join] = [0, 1, 2, 3, 4, 5].map(BasicBlockId);
        let [condition, tagged, frame, extracted, literal, passed] = [0, 1, 2, 3, 4, 5].map(ValueId);
        let mut function = crate::mir::test_support::function(
            "borrowed_integer_argument/0".into(),
            vec![],
            MirType::Integer,
            EffectMask::READ,
            entry,
        );
        let entry_block = function.blocks.get_mut(&entry).unwrap();
        for (dst, value) in [
            (condition, ConstValue::Bool(true)),
            (tagged, ConstValue::Integer(4)),
            (frame, ConstValue::Null),
        ] {
            entry_block.add_instruction(MirInstruction::Const { dst, value });
        }
        entry_block.set_terminator(MirInstruction::Branch {
            condition,
            then_bb: invoke,
            else_bb: other,
            then_edge_args: None,
            else_edge_args: None,
        });
        let mut invoke_block = BasicBlock::new(invoke);
        invoke_block.set_terminator(MirInstruction::Invoke {
            operation: InvokeOperation::DynamicBorrowedInteger { tagged },
            normal_landing: normal,
            fault_landing: fault,
            fault_frame: frame,
        });
        function.add_block(invoke_block);

        let jump = MirInstruction::Jump { target: join, edge_args: None };
        let normal_result = MirInstruction::InvokeNormalResult { invoke_block: invoke, dst: extracted };
        let mut normal_block = BasicBlock::new(normal);
        normal_block.add_instruction(normal_result.clone());
        normal_block.set_terminator(jump.clone());
        function.add_block(normal_block);
        let mut fault_block = BasicBlock::new(fault);
        fault_block.set_terminator(MirInstruction::Return { value: Some(tagged) });
        function.add_block(fault_block);
        let mut other_block = BasicBlock::new(other);
        other_block.add_instruction(MirInstruction::Const { dst: literal, value: ConstValue::Integer(7) });
        other_block.set_terminator(jump.clone());
        function.add_block(other_block);
        let mut join_block = BasicBlock::new(join);
        join_block.add_instruction(MirInstruction::Phi {
            dst: passed,
            inputs: vec![(normal, extracted), (other, literal)],
            type_hint: Some(MirType::Integer),
        });
        join_block.set_terminator(MirInstruction::Return { value: Some(passed) });
        function.add_block(join_block);
        function.update_cfg();

        let verify = |function: &MirFunction| {
            verify_integer_argument(&FunctionVerificationGeometry::new(function), Some(passed), passed)
        };
        assert!(verify(&function).is_ok());

        let mut missing = function.clone();
        let MirInstruction::Phi { inputs, .. } =
            &mut missing.blocks.get_mut(&join).unwrap().instructions[0]
        else { unreachable!() };
        inputs.pop();
        assert!(verify(&missing).is_err());

        let mut wrong_arm = function.clone();
        let MirInstruction::Phi { inputs, .. } =
            &mut wrong_arm.blocks.get_mut(&join).unwrap().instructions[0]
        else { unreachable!() };
        inputs[1].1 = condition;
        assert!(verify(&wrong_arm).is_err());

        let normal_block = function.blocks.get_mut(&normal).unwrap();
        normal_block.instructions.clear();
        normal_block.instruction_spans.clear();
        normal_block.set_terminator(MirInstruction::Return { value: Some(tagged) });
        let fault_block = function.blocks.get_mut(&fault).unwrap();
        fault_block.add_instruction(normal_result);
        fault_block.set_terminator(jump);
        let MirInstruction::Phi { inputs, .. } =
            &mut function.blocks.get_mut(&join).unwrap().instructions[0]
        else { unreachable!() };
        inputs[0].0 = fault;
        function.update_cfg();
        assert!(verify(&function).is_err());
    }
}
