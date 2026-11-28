use super::{MirBuilder, ValueId};
use hakorune_mir_core::MirValueKind;

impl MirBuilder {
    // ============================================================================
    // Phase 26-A: ValueId型安全化メソッド
    // ============================================================================

    /// 既存ValueIdの型情報を取得
    pub fn get_value_kind(&self, id: ValueId) -> Option<MirValueKind> {
        self.function_state.type_ctx.value_kinds.get(&id).copied()
    }

    /// 既存ValueIdに型情報を後付け（レガシー互換用）
    pub fn register_value_kind(&mut self, id: ValueId, kind: MirValueKind) {
        self.function_state.type_ctx.value_kinds.insert(id, kind);
    }

}
