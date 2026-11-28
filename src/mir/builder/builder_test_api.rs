use super::MirBuilder;
use crate::mir::{BasicBlockId, EffectMask, FunctionSignature, MirInstruction, MirType, ValueId};

impl MirBuilder {
    pub(crate) fn new_typed_value_for_test(
        &mut self,
        kind: hakorune_mir_core::MirValueKind,
    ) -> hakorune_mir_core::TypedValueId {
        let id = self.alloc_value_for_test();
        self.register_value_kind(id, kind);
        hakorune_mir_core::TypedValueId::new(id, kind)
    }

    pub(crate) fn is_value_parameter_for_test(&self, id: ValueId) -> bool {
        self.get_value_kind(id).is_some_and(|kind| kind.is_parameter())
    }

    pub(in crate::mir::builder) fn prepare_module_for_test(&mut self) -> Result<(), String> {
        self.prepare_normal_default_module()?;
        if crate::config::env::builder_build_static_main_entry() {
            self.comp_ctx.callable_main_compatibility_policy =
                super::module_compat_policy::CallableMainCompatibilityPolicyV1::Required;
        }
        self.open_module_main_wrapper(crate::config::env::builder_safepoint_entry())
    }

    pub(in crate::mir::builder) fn finalize_module_for_test(
        &mut self,
        result: ValueId,
    ) -> Result<crate::mir::MirModule, String> {
        self.finalize_module_with_root_validation(result, None, |_| {
            Ok(crate::mir::function::RootOrdinaryNewObservation::NotIssued)
        })
    }

    pub(in crate::mir) fn instructions_for_test(&self) -> Vec<super::MirInstruction> {
        self.function_state
            .current_function
            .as_ref()
            .into_iter()
            .flat_map(|function| function.blocks.values())
            .flat_map(|block| block.instructions.iter().cloned())
            .collect()
    }

    pub(in crate::mir) fn value_type_for_test(&self, value: super::ValueId) -> Option<&super::MirType> {
        self.function_state.type_ctx.value_types.get(&value)
    }

    pub(in crate::mir) fn record_value_origin_span_for_test(
        &mut self,
        value: super::ValueId,
        span: crate::ast::Span,
    ) {
        self.function_state.value_origins.value_origin_spans.insert(value, span);
    }

    pub(in crate::mir) fn value_origin_span_for_test(
        &self,
        value: super::ValueId,
    ) -> Option<crate::ast::Span> {
        self.function_state.value_origins.span(value)
    }

    pub(crate) fn emit_debug_policy_bits_for_test(&self) -> [bool; 8] {
        let policy = *self.comp_ctx.emit_debug_policy();
        [
            policy.joinir_debug_enabled(),
            policy.strict_planner_required_debug_enabled(),
            policy.local_ssa_trace(),
            policy.trace_recv(),
            policy.builder_debug_enabled(),
            policy.static_call_trace(),
            policy.static_method_trace(),
            policy.call_resolve_trace(),
        ]
    }

    pub fn enter_function_for_test(&mut self, name: String) {
        let entry_block = self.core_ctx.next_block();
        let signature = FunctionSignature {
            name,
            params: vec![],
            return_type: MirType::Void,
            effects: EffectMask::PURE,
        };
        let function = self.new_function_with_metadata(signature, entry_block);
        self.function_state.current_function = Some(function);
        self.function_state.current_block = Some(entry_block);
        // Phase 29bq+: reset sealing session for new function
        self.function_state.canonical_control = Default::default();
    }

    pub fn exit_function_for_test(&mut self) {
        self.function_state.current_function = None;
        self.function_state.current_block = None;
    }

    pub fn push_block_for_test(&mut self) -> Result<BasicBlockId, String> {
        let block_id = self.core_ctx.next_block();
        self.start_new_block(block_id)?;
        Ok(block_id)
    }

    pub fn current_block_for_test(&self) -> Result<BasicBlockId, String> {
        self.function_state
            .current_block
            .ok_or_else(|| "No current block".to_string())
    }

    pub fn alloc_value_for_test(&mut self) -> ValueId {
        self.next_value_id()
    }

    pub fn emit_for_test(&mut self, inst: MirInstruction) -> Result<(), String> {
        self.emit_instruction(inst)
    }

    pub fn bind_function_parameter_for_test(&mut self, name: &str, value: ValueId) {
        self.function_state
            .scope
            .function_param_names
            .insert(name.to_string());
        self.function_state
            .variable_ctx
            .insert(name.to_string(), value);
    }

    pub fn bind_variable_for_test(&mut self, name: &str, value: ValueId) {
        self.function_state
            .variable_ctx
            .insert(name.to_string(), value);
    }
}
