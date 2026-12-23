//! Body completion keeps the original ledger and the body's existing Fault frame.
use std::{cell::RefCell, rc::Rc};
use crate::mir::{MirBuilder, ValueId};
use crate::mir::normal_callable_semantic_package::BodyEndValueV1;
use crate::mir::resolved_semantics::{FunctionOwnerIdV1};
use crate::mir::resolved_control_flow::VerifiedFunctionCompletionV1;
use crate::mir::normal_callable_semantic_package::OrdinaryNewClaimLedgerV1;
use crate::mir::builder::normal_callable_semantic_lowering_state::CallableSemanticLoweringState;
use crate::mir::builder::ordinary_new_admission::selected;

#[derive(Debug)]
pub(in crate::mir::builder) struct ImplicitCallableEndV1 {
    owner: FunctionOwnerIdV1,
    completion: Rc<VerifiedFunctionCompletionV1>,
    ledger: Rc<OrdinaryNewClaimLedgerV1>,
    state: Rc<RefCell<CallableSemanticLoweringState>>,
}
impl ImplicitCallableEndV1 {
    pub(in crate::mir::builder) fn new(
        owner: FunctionOwnerIdV1, completion: Rc<VerifiedFunctionCompletionV1>,
        ledger: Rc<OrdinaryNewClaimLedgerV1>, state: Rc<RefCell<CallableSemanticLoweringState>>,
    ) -> Result<Self, String> {
        if completion.owner() != owner || state.borrow().owner() != owner {
            return Err("[freeze:contract][implicit-exit/body-owner-mismatch]".into());
        }
        Ok(Self { owner, completion, ledger, state })
    }
    pub(in crate::mir::builder) fn owner(&self) -> FunctionOwnerIdV1 { self.owner }

    pub(in crate::mir::builder) fn emit_source_body_end_v1(
        &self, builder: &mut MirBuilder,
        source: &crate::mir::builder::raw_invocation_source_transport::RawInvocationSourceContextV1,
        end: usize,
    ) -> Result<(), String> {
        let (body, original_end) = self.completion.implicit_body_end()
            .ok_or("[freeze:contract][implicit-exit/source-end-missing]")?;
        if body.owner() != self.owner || source.site() != Some(&body.root())
            || body.kind() != crate::mir::compiler::located::SourceBodyKindV1::Function
            || u32::try_from(end).ok() != Some(original_end) {
            return Err("[freeze:contract][implicit-exit/body-end-drift]".into());
        }
        let value = crate::mir::builder::emission::constant::emit_void(builder)?;
        self.emit(builder, value, BodyEndValueV1::Unit)
    }

    /// The covered Script root's Program body falls through its last statement.
    /// Its result is Unit, or the value of its tail expression.
    pub(in crate::mir::builder) fn emit_program_body_end_v1(
        &self, builder: &mut MirBuilder, tail: Option<ValueId>,
    ) -> Result<(), String> {
        let (body, _) = self.completion.implicit_body_end()
            .ok_or("[freeze:contract][implicit-exit/source-end-missing]")?;
        if body.owner() != self.owner
            || body.kind() != crate::mir::compiler::located::SourceBodyKindV1::Program {
            return Err("[freeze:contract][implicit-exit/body-end-drift]".into());
        }
        // A tail with no process status is evaluated and dropped here.
        let unsupported = self.completion.unsupported_tail_v1();
        match tail.filter(|_| unsupported.is_none()) {
            Some(value) => {
                let value = defined_here_v1(builder, value)?;
                self.emit(builder, value, BodyEndValueV1::Retained)
            }
            None => {
                let value = crate::mir::builder::emission::constant::emit_void(builder)?;
                self.emit(builder, value,
                    unsupported.map_or(BodyEndValueV1::Unit, BodyEndValueV1::Unsupported))
            }
        }
    }

    pub(in crate::mir::builder) fn validate_finalized_body_v1(&self, builder: &MirBuilder) -> Result<(), String> {
        let function = builder.function_state.current_function.as_ref()
            .ok_or("[freeze:contract][implicit-exit/no-function]")?;
        self.ledger.validate_implicit_callable_body_end_v1(self.owner, function)?;
        self.state.borrow().validate_fault_frame(function)
    }

    fn emit(&self, builder: &mut MirBuilder, value: ValueId, meaning: BodyEndValueV1) -> Result<(), String> {
        let block = builder.function_state.current_block
            .ok_or("[freeze:contract][implicit-exit/no-block]")?;
        // The producer is the row of this block which defines the value.
        let producer = builder.function_state.current_function.as_ref()
            .and_then(|function| function.get_block(block))
            .and_then(|block| block.instructions.iter().find(|instruction| instruction.dst_value() == Some(value)))
            .map(|instruction| (block, instruction.clone()));
        let Some(producer) = producer.filter(|_| self.state.borrow().owner() == self.owner) else {
            return Err("[freeze:contract][implicit-exit/value-producer-missing]".into());
        };
        selected::emit_implicit_root_home_exit_v1(builder, &mut *self.state.borrow_mut(),
            &self.ledger, self.owner, self.completion.clone(), producer, value, meaning)
    }
}

/// The tail value as a row of the current block: a bare Local read gives the
/// value of an earlier block, which is copied here.
fn defined_here_v1(builder: &mut MirBuilder, value: ValueId) -> Result<ValueId, String> {
    let defined = builder.function_state.current_block.zip(builder.function_state.current_function.as_ref())
        .and_then(|(block, function)| function.get_block(block))
        .is_some_and(|block| block.instructions.iter().any(|row| row.dst_value() == Some(value)));
    if defined {
        return Ok(value);
    }
    let dst = builder.next_value_id();
    if let Some(kind) = builder.function_state.type_ctx.value_types.get(&value).cloned() {
        builder.function_state.type_ctx.value_types.insert(dst, kind);
    }
    builder.emit_instruction(crate::mir::MirInstruction::Copy { dst, src: value })?;
    Ok(dst)
}
