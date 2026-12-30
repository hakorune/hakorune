//! Callable source entry permission over the shared physical frame owner.

use super::super::function_fault_frame::freeze;
use super::CallableSemanticLoweringState;
use crate::mir::{MirBuilder, MirFunction, ValueId};

impl CallableSemanticLoweringState {
    /// Only the source-identity-checked App Main root entry calls this.
    pub(in crate::mir::builder) fn select_root_fault_frame(&mut self) -> Result<(), String> {
        self.fault_frame
            .as_mut()
            .ok_or_else(|| freeze("state-transferred"))?
            .select_root()
    }

    pub(in crate::mir::builder) fn borrow_fault_frame(
        &mut self,
        builder: &mut MirBuilder,
    ) -> Result<ValueId, String> {
        let frame = self.fault_frame
            .as_mut()
            .ok_or_else(|| freeze("state-transferred"))?
            .materialize(builder)?;
        let scratch = &mut builder.function_state.compilation;
        if let (super::construction::ConstructionState::NotConstruction, Some(ledger)) =
            (&self.construction, self.ordinary_new_claim_ledger())
        {
            scratch.shared_fault_tail.get_or_insert_with(|| crate::mir::normal_callable_semantic_package::function_fault_tail_v1(ledger, self.owner()));
        }
        Ok(frame)
    }

    pub(in crate::mir::builder) fn observed_fault_frame_binding_v2(&self, function: &MirFunction)
        -> Result<Option<(crate::mir::BasicBlockId, crate::mir::MirInstruction)>, String> {
        self.fault_frame.as_ref().ok_or_else(|| freeze("state-transferred"))?.observed_binding_v2(function)
    }

    pub(in crate::mir::builder) fn fault_frame_binding(
        &self, function: &MirFunction,
    ) -> Result<(crate::mir::BasicBlockId, crate::mir::MirInstruction), String> {
        self.fault_frame.as_ref().ok_or_else(|| freeze("state-transferred"))?.binding(function)
    }

    pub(in crate::mir::builder) fn validate_fault_frame(
        &self,
        function: &MirFunction,
    ) -> Result<(), String> {
        self.fault_frame
            .as_ref()
            .ok_or_else(|| freeze("state-transferred"))?
            .validate(function)
    }
}
