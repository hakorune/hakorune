from typing import Any, Dict, Optional

import llvmlite.ir as ir

from instructions.field_access import (
    _canonical_bool_i64,
    _canonical_i64,
    _ensure_handle,
    _mark_integer_immediate,
    _resolve_receiver,
    _resolve_typed_float_value,
)
from instructions.newbox import lower_newbox
from instructions.primitive_handles import resolver_value_type, unbox_primitive_handle_if_needed
from instructions.sum_runtime import ENUM_PAYLOAD_FIELD, ENUM_TAG_FIELD, runtime_box_name
from instructions.sum_ops_payload import (
    _payload_kind,
    _payload_handle_value,
    _resolve_payload_value,
    _record_sum_payload_fact,
    _resolved_payload_fact,
    _project_payload_fact,
    _storage_kind_from_fact,
    _apply_payload_fact_to_result,
    _set_i64_field,
    _set_bool_field,
    _set_float_field,
    _set_handle_field,
    _get_i64_field,
    _get_bool_field,
    _get_float_field,
    _get_handle_field,
)
from instructions.typeop import _emit_trap
from utils.values import safe_vmap_write


def lower_variant_make(
    builder: ir.IRBuilder,
    module: ir.Module,
    dst_vid: Optional[int],
    enum_name: Optional[str],
    variant: Optional[str],
    tag: Optional[int],
    payload_vid: Optional[int],
    payload_type: Optional[str],
    vmap: Dict[int, Any],
    resolver,
    preds,
    block_end_values,
    bb_map,
) -> None:
    if dst_vid is None or not enum_name:
        raise RuntimeError("[sum_ops] variant_make requires dst and variant name")
    lower_newbox(builder, module, runtime_box_name(enum_name), [], int(dst_vid), vmap, resolver)
    recv_h = vmap[int(dst_vid)]
    _set_i64_field(
        builder,
        module,
        recv_h,
        ENUM_TAG_FIELD,
        ir.Constant(ir.IntType(64), int(tag or 0)),
    )

    if payload_vid is None:
        return

    payload_value = _resolve_payload_value(
        builder,
        int(payload_vid),
        vmap,
        resolver,
        preds,
        block_end_values,
        bb_map,
    )
    payload_meta = resolver_value_type(resolver, int(payload_vid))
    payload_fallback_kind = _payload_kind(payload_type)
    payload_fact = _resolved_payload_fact(
        resolver,
        int(payload_vid),
        payload_meta,
        payload_value,
        payload_type,
    )
    storage_kind = _storage_kind_from_fact(payload_fact)
    if storage_kind == "Integer":
        stored = unbox_primitive_handle_if_needed(
            builder,
            _canonical_i64(builder, payload_value, name_hint=f"variant_make_{variant}_payload"),
            payload_meta,
            name_hint=f"variant_make_{variant}_{payload_vid}",
        )
        stored = _canonical_i64(builder, stored, name_hint=f"variant_make_{variant}_i64")
        _set_i64_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, stored)
        _record_sum_payload_fact(resolver, int(dst_vid), payload_fact)
        return
    if storage_kind == "Bool":
        stored = unbox_primitive_handle_if_needed(
            builder,
            _canonical_i64(builder, payload_value, name_hint=f"variant_make_{variant}_payload"),
            payload_meta,
            name_hint=f"variant_make_{variant}_{payload_vid}",
        )
        stored = _canonical_bool_i64(builder, stored, name_hint=f"variant_make_{variant}_bool")
        _set_bool_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, stored)
        _record_sum_payload_fact(resolver, int(dst_vid), payload_fact)
        return
    if storage_kind == "Float":
        stored = _resolve_typed_float_value(
            builder,
            payload_value,
            payload_meta,
            name_hint=f"variant_make_{variant}_float",
        )
        _set_float_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, stored)
        _record_sum_payload_fact(resolver, int(dst_vid), payload_fact)
        return

    handle_value = _payload_handle_value(
        builder,
        module,
        int(payload_vid),
        payload_value,
        payload_meta,
        payload_fact,
        payload_fallback_kind,
    )
    _set_handle_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, handle_value)
    _record_sum_payload_fact(resolver, int(dst_vid), payload_fact)


def lower_variant_tag(
    builder: ir.IRBuilder,
    module: ir.Module,
    dst_vid: Optional[int],
    value_vid: Optional[int],
    enum_name: Optional[str],
    vmap: Dict[int, Any],
    resolver,
    preds,
    block_end_values,
    bb_map,
) -> None:
    if dst_vid is None or value_vid is None or not enum_name:
        raise RuntimeError("[sum_ops] variant_tag requires dst, value, and variant name")
    recv_val = _resolve_receiver(
        builder,
        int(value_vid),
        vmap,
        resolver,
        preds,
        block_end_values,
        bb_map,
    )
    recv_h = _ensure_handle(builder, module, recv_val)
    result = _get_i64_field(builder, module, recv_h, ENUM_TAG_FIELD, name_hint="variant_tag")
    safe_vmap_write(vmap, int(dst_vid), result, "variant_tag")
    _mark_integer_immediate(resolver, int(dst_vid))


def lower_variant_project(
    builder: ir.IRBuilder,
    module: ir.Module,
    dst_vid: Optional[int],
    value_vid: Optional[int],
    enum_name: Optional[str],
    variant: Optional[str],
    tag: Optional[int],
    payload_type: Optional[str],
    vmap: Dict[int, Any],
    resolver,
    preds,
    block_end_values,
    bb_map,
) -> None:
    if dst_vid is None or value_vid is None or not enum_name:
        raise RuntimeError("[sum_ops] variant_project requires dst, value, and variant name")
    recv_val = _resolve_receiver(
        builder,
        int(value_vid),
        vmap,
        resolver,
        preds,
        block_end_values,
        bb_map,
    )
    recv_h = _ensure_handle(builder, module, recv_val)
    actual_tag = _get_i64_field(builder, module, recv_h, ENUM_TAG_FIELD, name_hint="variant_project_tag")
    expected_tag = ir.Constant(ir.IntType(64), int(tag or 0))
    is_match = builder.icmp_unsigned("==", actual_tag, expected_tag, name=f"variant_tag_match_{dst_vid}")

    fn = builder.function
    trap_bb = fn.append_basic_block(name=f"variant_project_fail_{dst_vid}")
    ok_bb = fn.append_basic_block(name=f"variant_project_ok_{dst_vid}")
    builder.cbranch(is_match, ok_bb, trap_bb)

    builder.position_at_end(trap_bb)
    _emit_trap(builder)

    builder.position_at_end(ok_bb)
    payload_fact = _project_payload_fact(resolver, int(value_vid), payload_type)
    storage_kind = _storage_kind_from_fact(payload_fact)
    if storage_kind == "Integer":
        result = _get_i64_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, name_hint="variant_project_i64")
        safe_vmap_write(vmap, int(dst_vid), result, "variant_project_i64")
        _apply_payload_fact_to_result(resolver, int(dst_vid), payload_fact)
        return
    if storage_kind == "Bool":
        result = _get_bool_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, name_hint="variant_project_bool")
        safe_vmap_write(vmap, int(dst_vid), result, "variant_project_bool")
        _apply_payload_fact_to_result(resolver, int(dst_vid), payload_fact)
        return
    if storage_kind == "Float":
        result = _get_float_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, name_hint="variant_project_float")
        safe_vmap_write(vmap, int(dst_vid), result, "variant_project_float")
        _apply_payload_fact_to_result(resolver, int(dst_vid), payload_fact)
        return

    result = _get_handle_field(builder, module, recv_h, ENUM_PAYLOAD_FIELD, name_hint="variant_project_handle")
    safe_vmap_write(vmap, int(dst_vid), result, "variant_project_handle")
    _apply_payload_fact_to_result(resolver, int(dst_vid), payload_fact)
