//! Source-neutral completion receipt for one existing Variable assignment.
//!
//! This box does not implement assignment semantics. It calls the existing
//! `MirBuilder::build_assignment_from_value` authority exactly once and
//! retains the requested target, RHS, and returned carrier.

use crate::mir::function::LocalContractWriteKind;
use crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use crate::mir::resolved_control_flow::NoDisplacedHomeV1;
use crate::mir::resolved_semantics::{BindingRefV1, FunctionOwnerIdV1, SourceExprSiteV1, SourceNodeSiteV1};
use crate::mir::{BasicBlockId, LocalSlotId, MirBuilder, MirInstruction, ValueId};
use std::{cell::RefCell, rc::Rc};

#[derive(Debug)]
pub(in crate::mir) struct CompletedVariableAssignmentV1 {
    target: Box<str>,
    rhs: ValueId,
    assigned: ValueId,
    scalar: Option<CheckedRebindDestinationV1>,
    contract_write: Option<(BasicBlockId, MirInstruction)>,
    _seal: CompletedVariableAssignmentSealV1,
}

#[derive(Debug)]
struct CompletedVariableAssignmentSealV1;

/// Opaque destination issued only from the installed source/Home rebind frame
/// and its exact current BindingRef-to-value/name crosswalk. This is not a
/// physical type test and cannot be minted from a flag or an arbitrary name.
#[derive(Debug)]
pub(in crate::mir) struct CheckedRebindDestinationV1 {
    frame: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
    current: RebindLocation,
    checked_slot: Option<LocalSlotId>,
}
#[derive(Debug)]
struct RebindLocation {
    binding: BindingRefV1,
    name: String,
    previous: ValueId,
}

impl RebindLocation {
    fn prepare(builder: &MirBuilder, state: &CallableSemanticLoweringState, owner: FunctionOwnerIdV1, binding: BindingRefV1,
    ) -> Result<Self, String> {
        let name = state.source_loop_binding_name(binding, &builder.function_state.variable_ctx.variable_map)?.to_owned();
        let previous = state.value_for_exact_binding(owner, binding).map_err(|error| error.to_string())?;
        Ok(Self { binding, name, previous })
    }

    fn validate(&self, builder: &MirBuilder, name: &str) -> Result<(), String> {
        if name != self.name || builder.function_state.variable_ctx.variable_map.get(name) != Some(&self.previous) {
            return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
        }
        Ok(())
    }

    fn initializer(&self, state: &CallableSemanticLoweringState) -> Result<ValueId, String> {
        let observed = state.observe_binding_value_v2(self.binding)
            .map_err(|error| error.to_string())?;
        if observed.binding_value() != (self.binding, self.previous) {
            return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
        }
        // Any intervening rebind drops declaration provenance, including a
        // write of the very same SSA value.
        Ok(observed.loan_local_initializer_v1(self.binding)?.0)
    }
}

impl CheckedRebindDestinationV1 {
    pub(in crate::mir::builder) fn prepare(builder: &MirBuilder,
        state: &CallableSemanticLoweringState,
        ledger: &crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1,
        frame: std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
    ) -> Result<Self, String> {
        ledger.validate_rebind_expression_source_v1(&frame)?;
        let current = RebindLocation::prepare(builder, state, frame.source().owner(), frame.target())?;
        let checked_slot = builder.function_state.binding_ctx.lookup(&current.name)
            .map(LocalSlotId::from)
            .filter(|slot| builder.function_state.current_function.as_ref().is_some_and(
                |function| crate::mir::type_contracts::local_slot::local_slot_contract(function, *slot).is_some(),
            ));
        Ok(Self { frame, current, checked_slot })
    }
    pub(in crate::mir::builder) fn name(&self) -> &str { &self.current.name }
    pub(in crate::mir::builder) fn previous(&self) -> ValueId {
        self.current.previous
    }
    pub(in crate::mir::builder) fn validate(&self, builder: &MirBuilder, name: &str) -> Result<(), String> {
        self.current.validate(builder, name)
    }
}

/// Per-assignment correspondence with the source-proved declaration. The
/// state handle is borrowed only for the preflight and the Normal commit.
pub(in crate::mir::builder) struct RawNoDisplacedHomeV1 {
    state: Rc<RefCell<CallableSemanticLoweringState>>,
    current: RebindLocation,
    initializer: ValueId,
}

impl RawNoDisplacedHomeV1 {
    pub(in crate::mir::builder) fn prepare(
        builder: &MirBuilder,
        state: Rc<RefCell<CallableSemanticLoweringState>>,
        proof: &NoDisplacedHomeV1,
        statement: &SourceNodeSiteV1,
        target: &SourceExprSiteV1,
    ) -> Result<Self, String> {
        if proof.statement().node() != statement || proof.target() != target {
            return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
        }
        let (current, initializer) = {
            let state = state.borrow();
            let current = RebindLocation::prepare(builder, &state, proof.binding().owner(), proof.binding())?;
            let initializer = current.initializer(&state)?;
            (current, initializer)
        };
        Ok(Self { state, current, initializer })
    }

    pub(in crate::mir::builder) fn validate(&self, builder: &MirBuilder, name: &str) -> Result<(), String> {
        self.current.validate(builder, name)?;
        if self.current.initializer(&self.state.borrow())? != self.initializer {
            return Err("[freeze:contract][scalar-rebind/destination-drift]".into());
        }
        Ok(())
    }
}

impl CompletedVariableAssignmentV1 {
    pub(in crate::mir) fn matches_rebind_frame_v1(&self,
        frame: &std::rc::Rc<crate::mir::resolved_semantics::home_new_prefix::CheckedBindingRebindFrameV1>,
    ) -> bool {
        self.scalar.as_ref().is_some_and(|source| std::rc::Rc::ptr_eq(&source.frame, frame) && source.name() == self.target.as_ref())
    }
    #[cfg(test)]
    pub(in crate::mir) fn target(&self) -> &str {
        &self.target
    }

    pub(in crate::mir) const fn rhs(&self) -> ValueId {
        self.rhs
    }

    pub(in crate::mir) const fn assigned(&self) -> ValueId {
        self.assigned
    }

    pub(in crate::mir::builder) fn record_checked_write(
        &mut self,
        block: BasicBlockId,
        effects: &[MirInstruction],
    ) -> bool {
        match effects {
            [] => {}
            [instruction @ MirInstruction::LocalContractWrite { .. }] => {
                self.contract_write = Some((block, instruction.clone()));
            }
            _ => return false,
        }
        self.valid_checked_result()
    }

    pub(in crate::mir) fn contract_write(&self) -> Option<&(BasicBlockId, MirInstruction)> {
        self.contract_write.as_ref()
    }

    pub(in crate::mir) fn valid_checked_result(&self) -> bool {
        match (self.scalar.as_ref().and_then(|destination| destination.checked_slot),
               self.contract_write()) {
            (None, None) => self.rhs == self.assigned,
            (Some(slot), Some((_, MirInstruction::LocalContractWrite {
                dst, src, local_slot_id, write_kind: LocalContractWriteKind::Reassign,
            }))) => (*dst, *src, *local_slot_id) == (self.assigned, self.rhs, slot),
            _ => false,
        }
    }

    #[cfg(test)]
    pub(in crate::mir::builder) fn discard(self) {}
}

#[derive(Debug)]
pub(in crate::mir::builder) struct RejectedVariableAssignmentCompletionV1 {
    target: Box<str>,
    rhs: ValueId,
    detail: Box<str>,
}

impl RejectedVariableAssignmentCompletionV1 {
    pub(in crate::mir::builder) fn bounded_report(&self) -> String {
        format!(
            "[variable-assignment/completion] target={} rhs={} detail={}",
            self.target,
            self.rhs.as_u32(),
            self.detail
        )
    }

    pub(in crate::mir::builder) fn discard(self) {}
}

pub(in crate::mir::builder) fn build_checked_variable_assignment_with_completion_v1(
    builder: &mut MirBuilder, destination: CheckedRebindDestinationV1, rhs: ValueId,
) -> Result<CompletedVariableAssignmentV1, RejectedVariableAssignmentCompletionV1> {
    complete(builder, destination.name().to_owned(), rhs, Some(destination))
}

fn complete(builder: &mut MirBuilder, target: String, rhs: ValueId, scalar: Option<CheckedRebindDestinationV1>)
    -> Result<CompletedVariableAssignmentV1, RejectedVariableAssignmentCompletionV1> {
    let result = match scalar.as_ref() {
        Some(source) => builder.build_assignment_from_value_for_checked_rebind_v1(target.clone(), rhs, source),
        None => builder.build_assignment_from_value(target.clone(), rhs),
    };
    match result {
        Ok(assigned) => Ok(CompletedVariableAssignmentV1 {
            target: target.into_boxed_str(),
            rhs,
            assigned,
            scalar,
            contract_write: None,
            _seal: CompletedVariableAssignmentSealV1,
        }),
        Err(detail) => Err(RejectedVariableAssignmentCompletionV1 {
            target: target.into_boxed_str(),
            rhs,
            detail: detail.into_boxed_str(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use crate::mir::{BindingId, MirBuilder, ValueId};

    use super::complete;

    fn declared_builder() -> MirBuilder {
        let mut builder = MirBuilder::new();
        let entry = crate::mir::BasicBlockId::new(0);
        let mut function = crate::mir::test_support::function(
            "assignment_receipt".into(),
            vec![],
            crate::mir::MirType::Void,
            crate::mir::EffectMask::PURE,
            entry,
        );
        function.add_block(crate::mir::BasicBlock::new(entry));
        builder.function_state.current_function = Some(function);
        builder.function_state.current_block = Some(entry);
        builder
            .function_state
            .variable_ctx
            .variable_map
            .insert("x".to_owned(), ValueId::new(1));
        builder
            .function_state
            .binding_ctx
            .insert("x".to_owned(), BindingId::new(1));
        builder
    }

    #[test]
    fn receipt_retains_the_existing_assignment_result() {
        let mut builder = declared_builder();
        let receipt = complete(
            &mut builder,
            "x".to_owned(),
            ValueId::new(7),
         None)
        .expect("declared assignment");
        assert_eq!(receipt.target(), "x");
        assert_eq!(receipt.rhs(), ValueId::new(7));
        assert_eq!(receipt.assigned(), ValueId::new(7));
        assert_eq!(builder.function_state.variable_ctx.variable_map.get("x"), Some(&ValueId::new(7)));
        assert!(builder.function_state.current_function.as_ref().unwrap().blocks.values()
            .flat_map(|block| block.all_instructions()).any(|row|
                matches!(row, crate::mir::MirInstruction::ReleaseStrong { values } if values.as_slice() == [ValueId::new(1)])),
            "raw legacy caller keeps its original release semantics");
        receipt.discard();
        check_displaced_home_at_source_rebind();
    }

    fn check_displaced_home_at_source_rebind() {
        use crate::mir::instruction::{InvokeOperation, StringInvokeOperation};
        use crate::mir::{MirCompiler, MirInstruction, NormalCompileRequestV1};

        hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
        let compile = |text: &str| {
            let source = crate::mir::test_support::callable_source(
                text, crate::parser::ParserBuildConfig::default(),
            );
            MirCompiler::with_options(true)
                .compile_normal(NormalCompileRequestV1::for_mir_mode_callable_source(
                    source, None, Default::default(),
                ))
                .expect("source reaches MIR verification")
        };
        for (initial, rhs) in [("1", "null"), ("null", "1"), ("1", "2")] {
            let result = compile(&format!(
                "static box Main {{ main() {{ local x = {initial}\nx = {rhs}\nreturn 0 }} }}"
            ));
            assert!(result.verification_result.is_ok());
            let main = &result.module.functions["main"];
            assert!(!main.blocks.values().flat_map(|block| block.all_instructions()).any(
                |row| matches!(row, MirInstruction::ReleaseStrong { .. }),
            ));
        }
        let text = compile(
            "static box Values { read(a: i64): i64 { return copy a } }
            static box Main { main() { local spare = \"other\" + \"binding\"
                local text = \"old\" + \"value\"
                text = (\"n=\" + Values.read(7)) + Values.read(7)
                print(text) return 0 } }",
        );
        assert!(text.verification_result.is_ok(), "{:?}", text.verification_result);
        let main = &text.module.functions["main"];
        let (install, old) = main.blocks.iter().find_map(|(id, block)| {
            block.instructions.iter().find_map(|row| match row {
                MirInstruction::StringResidenceInstall { replaces: Some(old), .. } => Some((*id, *old)),
                _ => None,
            })
        }).expect("Text replacement");
        let skip_jump = |block| match main.blocks[&block].terminator.as_ref() {
            Some(MirInstruction::Jump { target, .. }) => *target,
            _ => block,
        };
        let first = skip_jump(install);
        let Some(MirInstruction::Invoke {
            operation: InvokeOperation::String(StringInvokeOperation::End { value: temporary }),
            normal_landing,
            ..
        }) = main.blocks[&first].terminator.as_ref() else { panic!("first temporary End") };
        assert_ne!(*temporary, old);
        let second = skip_jump(*normal_landing);
        assert!(matches!(main.blocks[&second].terminator.as_ref(),
            Some(MirInstruction::Invoke {
                operation: InvokeOperation::String(StringInvokeOperation::End { value }), ..
            }) if *value == old
        ));
    }

    #[test]
    fn failure_retains_the_requested_target_and_rhs() {
        let mut builder = MirBuilder::new();
        let rejected = complete(
            &mut builder,
            "missing".to_owned(),
            ValueId::new(9),
         None)
        .expect_err("undeclared assignment");
        let report = rejected.bounded_report();
        assert!(report.contains("target=missing"));
        assert!(report.contains("rhs=9"));
        rejected.discard();
    }
}
