//! 🎯 箱理論: Call命令発行専用モジュール
//!
//! 責務: MIR Call命令の発行のみ
//! - emit_unified_call: 統一Call発行（Phase 3対応）
//! - emit_method_call/emit_constructor_call: 便利ラッパー

use super::super::{EffectMask, MirBuilder, MirInstruction, ValueId};
use super::unified_emitter::{
    CompletedUnifiedValueCallEmissionV1, UnifiedCallEmitterBox, UnifiedValueCallReceiptErrorV1,
};
use super::CallTarget;
use crate::mir::builder::function_signature_lookup::FunctionSignatureLookupV1;
use crate::mir::definitions::call_unified::TypeCertainty;

impl MirBuilder {
    /// Unified call emission - delegates to UnifiedCallEmitterBox
    /// 箱理論: 統一Call発行ロジックを unified_emitter.rs に集約
    pub fn emit_unified_call(
        &mut self,
        dst: Option<ValueId>,
        target: CallTarget,
        args: Vec<ValueId>,
    ) -> Result<(), String> {
        UnifiedCallEmitterBox::emit_unified_call(self, dst, target, args)
    }

    /// Emit a typed no-destination Call after its source owner selects the target.
    pub(in crate::mir::builder) fn emit_unified_call_required_v1(
        &mut self,
        target: CallTarget,
        args: Vec<ValueId>,
    ) -> Result<(), String> {
        UnifiedCallEmitterBox::emit_unified_call_required_v1(self, target, args)
    }

    /// Emit a Call with a header lookup borrowed for this invocation.
    pub(in crate::mir::builder) fn emit_unified_call_with_lookup(
        &mut self,
        dst: Option<ValueId>,
        target: CallTarget,
        args: Vec<ValueId>,
        lookup: Option<&dyn FunctionSignatureLookupV1>,
    ) -> Result<(), String> {
        UnifiedCallEmitterBox::emit_unified_call_with_lookup(self, dst, target, args, lookup)
    }

    /// Emit a Call with its prepared MapBox write replay.
    pub(in crate::mir::builder) fn emit_unified_call_with_map_replay(
        &mut self,
        dst: Option<ValueId>,
        target: CallTarget,
        args: Vec<ValueId>,
        map_write_replay: Option<
            crate::mir::builder::types::map_value::post_success::PreparedMapWriteReplayV1,
        >,
    ) -> Result<(), String> {
        UnifiedCallEmitterBox::emit_unified_call_with_map_replay(
            self,
            dst,
            target,
            args,
            map_write_replay,
        )
    }

    /// Emit a value call with a physical receipt and an optional header lookup.
    pub(in crate::mir::builder) fn emit_unified_value_call_with_lookup_receipt_v1(
        &mut self,
        destination: ValueId,
        target: CallTarget,
        args: Vec<ValueId>,
        lookup: Option<&dyn FunctionSignatureLookupV1>,
    ) -> Result<CompletedUnifiedValueCallEmissionV1, UnifiedValueCallReceiptErrorV1> {
        UnifiedCallEmitterBox::emit_unified_value_call_with_lookup_receipt_v1(
            self,
            destination,
            target,
            args,
            lookup,
        )
    }

    /// Receipt-required value call whose result publication is source-owned.
    pub(in crate::mir::builder) fn emit_unified_value_call_with_external_result_publication_receipt_v1(
        &mut self,
        destination: ValueId,
        target: CallTarget,
        args: Vec<ValueId>,
    ) -> Result<CompletedUnifiedValueCallEmissionV1, UnifiedValueCallReceiptErrorV1> {
        UnifiedCallEmitterBox::emit_unified_value_call_with_external_result_publication_receipt_v1(
            self,
            destination,
            target,
            args,
        )
    }

    /// Emit a method call (box.method)
    pub fn emit_method_call(
        &mut self,
        dst: Option<ValueId>,
        receiver: ValueId,
        method: String,
        args: Vec<ValueId>,
    ) -> Result<(), String> {
        self.emit_unified_call(
            dst,
            CallTarget::Method {
                box_type: None, // Auto-infer
                method,
                receiver,
            },
            args,
        )
    }

    /// Emit a constructor call (new BoxType)
    pub fn emit_constructor_call(
        &mut self,
        dst: ValueId,
        box_type: String,
        args: Vec<ValueId>,
    ) -> Result<(), String> {
        self.emit_unified_call(Some(dst), CallTarget::Constructor(box_type), args)
    }

    /// Emit the transitional post-NewBox birth marker for collection literals.
    pub fn emit_constructor_birth_marker(
        &mut self,
        receiver: ValueId,
        box_type: &'static str,
    ) -> Result<(), String> {
        self.emit_instruction(crate::mir::ssot::method_call::runtime_method_call(
            None,
            receiver,
            box_type,
            "birth",
            vec![],
            EffectMask::MUT,
            TypeCertainty::Known,
        ))
    }

    // ========================================
    // Private helper methods (small functions)
    // ========================================

    // ✅ 箱化完了:
    // - emit_unified_call_impl → UnifiedCallEmitterBox::emit_unified_call_impl (unified_emitter.rs)
    // - emit_value_unified → UnifiedCallEmitterBox::emit_value_unified (unified_emitter.rs)
    // - apply_static_runtime_guard → CalleeGuardBox::apply_static_runtime_guard (guard.rs)
}
