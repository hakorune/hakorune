use super::MirBuilder;
use crate::mir::{BasicBlockId, ValueId};

// Phase 84-5: if_phi.rs deleted; finalization owns return-type strategy.

impl MirBuilder {
    pub(crate) fn define_current_block_phi_final(
        &mut self,
        dst: ValueId,
        inputs: Vec<(BasicBlockId, ValueId)>,
        tag: &str,
    ) -> Result<(), String> {
        let Some(cur_bb) = self.function_state.current_block else {
            return Err(format!(
                "[freeze:contract][phi_lifecycle/no_current_block] tag={tag}"
            ));
        };
        crate::mir::builder::emission::phi_lifecycle::define_phi_final(
            self, cur_bb, dst, inputs, tag,
        )
    }


    /// Publish the value of an if expression from its normal exits.
    pub(super) fn merge_if_result_v1(
        &mut self,
        arms: [(Option<BasicBlockId>, Option<ValueId>); 2],
    ) -> Result<Option<ValueId>, String> {
        let result = self.next_value_id();
        let inputs: Vec<_> = arms.into_iter()
            .filter_map(|(exit, value)| exit.map(|block| {
                value.map(|value| (block, value)).ok_or("[freeze:contract][if-form/expression-value-missing]")
            }))
            .collect::<Result<_, _>>()?;
        match inputs.as_slice() {
            [] => Err("[freeze:contract][if-form/no-normal-result]".into()),
            [(_, value)] => Ok(Some(*value)),
            _ => {
                if let Some(function) = self.function_state.current_function.as_mut() {
                    function.update_cfg();
                }
                if let (Some(function), Some(block)) = (
                    &self.function_state.current_function, self.function_state.current_block,
                ) {
                    crate::mir::phi_core::common::debug_verify_phi_inputs(function, block, &inputs);
                }
                self.insert_phi_with_dst(result, inputs)?;
                Ok(Some(result))
            }
        }
    }
}
