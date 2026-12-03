//! MetadataPropagationBox — MIR のメタデータ（型/起源）の伝播
//! 仕様不変・小粒。各所のコピペを置換するための薄い関数郡。

use crate::mir::builder::observe::types as type_trace;
use crate::mir::builder::MirBuilder;
use crate::mir::{MirType, ValueId};

/// src から dst へ builder 内メタデータ（value_types / value_origin_newbox）を伝播する。
#[inline]
pub fn propagate(builder: &mut MirBuilder, src: ValueId, dst: ValueId) {
    if let Some(t) = builder
        .function_state
        .type_ctx
        .value_types
        .get(&src)
        .cloned()
    {
        builder.function_state.type_ctx.value_types.insert(dst, t);
    }
    if let Some(cls) = builder
        .function_state
        .type_ctx
        .value_origin_newbox
        .get(&src)
        .cloned()
    {
        builder
            .function_state
            .type_ctx
            .value_origin_newbox
            .insert(dst, cls);
    }
    if let Some(text) = builder
        .function_state
        .type_ctx
        .string_literals
        .get(&src)
        .cloned()
    {
        builder
            .function_state
            .type_ctx
            .string_literals
            .insert(dst, text);
    }
    if let Some(map_value_type) = builder
        .function_state
        .type_ctx
        .map_value_types
        .get(&src)
        .cloned()
    {
        builder
            .function_state
            .type_ctx
            .map_value_types
            .insert(dst, map_value_type);
    }
    let literal_facts: Vec<(String, MirType)> = builder
        .function_state
        .type_ctx
        .map_literal_value_types
        .iter()
        .filter(|((value_id, _), _)| *value_id == src)
        .map(|((_, key), ty)| (key.clone(), ty.clone()))
        .collect();
    for (key, ty) in literal_facts {
        builder
            .function_state
            .type_ctx
            .map_literal_value_types
            .insert((dst, key), ty);
    }
    builder
        .function_state
        .compilation
        .propagate_record_local_value(src, dst);
    type_trace::propagate("meta", src, dst);
}
