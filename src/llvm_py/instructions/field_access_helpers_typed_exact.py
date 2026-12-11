import os

from typing import Any, Dict, Optional

import llvmlite.ir as ir

from instructions.field_access_helpers_common import (
    _canonical_i64,
    _declare,
    _direct_slot_nativedirect_storage_supported,
    _direct_slot_payload_ptr,
    _ensure_handle,
    _mark_bool_immediate,
    _mark_integer_immediate,
    _resolve_receiver,
)
from instructions.primitive_handles import resolver_value_type, unbox_primitive_handle_if_needed
from instructions.storage_mode_names import TYPED_OBJECT_DIRECT_SLOT_EXACT, TYPED_OBJECT_ENV
from instructions.typed_object_exact import (
    exact_field_plan_for_box,
    is_handle_storage,
    normalize_storage,
)
from instructions.typeop import _emit_trap
from utils.resolver_helpers import mark_as_handle

def _handle_box_type(meta: Any) -> Optional[str]:
    if isinstance(meta, dict) and meta.get("kind") == "handle":
        box_type = meta.get("box_type")
        if isinstance(box_type, str):
            return box_type
    return None


def _receiver_box_type(resolver, box_vid: Optional[int]) -> Optional[str]:
    if not isinstance(box_vid, int):
        return None
    return _handle_box_type(resolver_value_type(resolver, int(box_vid)))


def _exact_field_plan_for_receiver(
    resolver,
    box_vid: Optional[int],
    field_name: str,
    route: Optional[Dict[str, Any]],
) -> Optional[Dict[str, Any]]:
    receiver_box_type = (
        route["receiver_box_name"] if route else _receiver_box_type(resolver, box_vid)
    )
    plan = exact_field_plan_for_box(
        getattr(resolver, "typed_object_plans", []),
        receiver_box_type,
        field_name,
    )
    if route is not None and plan is None:
        raise RuntimeError("[typed-object/exact] route has no matching field plan")
    return plan


def _current_route_decisions_for_site(resolver) -> list[Dict[str, Any]]:
    if resolver is None:
        return []
    try:
        block_id = int(getattr(resolver, "current_block_id"))
        instruction_index = int(getattr(resolver, "current_instruction_index"))
    except (AttributeError, TypeError, ValueError):
        return []
    decisions_by_site = getattr(resolver, "route_decisions_by_site", None)
    if not isinstance(decisions_by_site, dict):
        return []
    decisions = decisions_by_site.get((block_id, instruction_index), [])
    return decisions if isinstance(decisions, list) else []


def _selected_typed_object_exact_slot_route_decision(
    *,
    resolver,
    box_vid: Optional[int],
    field_name: str,
    semantic_op: str,
) -> Optional[Dict[str, Any]]:
    rows = [
        row
        for row in _current_route_decisions_for_site(resolver)
        if isinstance(row, dict) and row.get("source_plan_kind") == "TypedObjectExactSlotRoute"
    ]
    if not rows:
        return None
    if len(rows) != 1:
        raise RuntimeError("[typed-object/exact] multiple routes at one field site")
    row = rows[0]
    receiver_box_type = _receiver_box_type(resolver, box_vid)
    if (
        row.get("semantic_op") != semantic_op
        or row.get("field_id") != field_name
        or not isinstance(row.get("receiver_box_name"), str)
        or (receiver_box_type is not None and row["receiver_box_name"] != receiver_box_type)
        or row.get("selected_lowering_form") not in ("exact_helper_bridge", "native_direct")
        or not isinstance(row.get("selected_bridge_symbol"), str)
        or not row["selected_bridge_symbol"]
        or type(row.get("selected_slot")) is not int
    ):
        raise RuntimeError("[typed-object/exact] invalid route for field site")
    return row


def _exact_field_slot(field_plan, route):
    storage = field_plan["storage"]
    slot = field_plan.get("slot")
    if type(slot) is not int or slot < 0:
        raise RuntimeError("[typed-object/exact] malformed field slot")
    if route is None:
        if storage not in ("i64", "handle"):
            raise RuntimeError(f"[typed-object/exact] route required for field storage: {storage}")
        return slot
    expected_storage = {"isize": "i64", "usize": "u64"}.get(storage, storage)
    if slot != route["selected_slot"] or expected_storage != normalize_storage(route.get("selected_storage")):
        raise RuntimeError("[typed-object/exact] route does not match field layout")
    return route["selected_slot"]


def _use_native_direct(route, storage):
    return (
        route["selected_lowering_form"] == "native_direct"
        and os.environ.get(TYPED_OBJECT_ENV) == TYPED_OBJECT_DIRECT_SLOT_EXACT
        and _direct_slot_nativedirect_storage_supported(storage)
    )


def _trap_if_status_zero(builder: ir.IRBuilder, status: ir.Value, *, name_hint: str) -> None:
    i64 = ir.IntType(64)
    fn = builder.block.function
    suffix = len(list(fn.blocks))
    ok_bb = fn.append_basic_block(name=f"{name_hint}_{suffix}_ok")
    trap_bb = fn.append_basic_block(name=f"{name_hint}_{suffix}_fail")
    is_ok = builder.icmp_unsigned("!=", status, ir.Constant(i64, 0), name=f"{name_hint}_is_ok")
    builder.cbranch(is_ok, ok_bb, trap_bb)
    builder.position_at_end(trap_bb)
    _emit_trap(builder)
    builder.position_at_end(ok_bb)


def _lower_exact_object_field_get(
    builder: ir.IRBuilder,
    module: ir.Module,
    box_vid: Optional[int],
    field_plan: Dict[str, Any],
    route: Optional[Dict[str, Any]],
    dst_vid: Optional[int],
    vmap: Dict[int, Any],
    resolver,
    preds,
    block_end_values,
    bb_map,
) -> ir.Value:
    i64 = ir.IntType(64)
    storage = field_plan["storage"]
    slot = _exact_field_slot(field_plan, route)
    recv_val = _resolve_receiver(
        builder, box_vid, vmap, resolver, preds, block_end_values, bb_map
    )
    recv_h = _ensure_handle(builder, module, recv_val)
    if route is not None and _use_native_direct(route, storage):
        ptr = _direct_slot_payload_ptr(builder, recv_h, slot)
        result = builder.load(ptr, name="typed_object_native_direct_payload_load")
    else:
        symbol = route["selected_bridge_symbol"] if route else "nyash.object.field_get_hii"
        callee = _declare(module, symbol, i64, [i64, i64])
        result = builder.call(callee, [recv_h, ir.Constant(i64, slot)], name="exact_slot_get")
    if dst_vid is not None:
        vmap[int(dst_vid)] = result
        if is_handle_storage(storage):
            mark_as_handle(resolver, int(dst_vid))
        elif field_plan.get("declared_type") in ("Bool", "BoolBox", "bool", "i1"):
            _mark_bool_immediate(resolver, int(dst_vid))
        else:
            _mark_integer_immediate(resolver, int(dst_vid))
    return result


def _lower_exact_object_field_set(
    builder: ir.IRBuilder,
    module: ir.Module,
    box_vid: Optional[int],
    value_vid: Optional[int],
    field_plan: Dict[str, Any],
    route: Optional[Dict[str, Any]],
    vmap: Dict[int, Any],
    resolver,
    preds,
    block_end_values,
    bb_map,
) -> ir.Value:
    i64 = ir.IntType(64)
    storage = field_plan["storage"]
    slot = _exact_field_slot(field_plan, route)
    recv_val = _resolve_receiver(
        builder, box_vid, vmap, resolver, preds, block_end_values, bb_map
    )
    recv_h = _ensure_handle(builder, module, recv_val)
    value_val = _resolve_receiver(
        builder, value_vid, vmap, resolver, preds, block_end_values, bb_map
    )
    value_meta = (
        resolver_value_type(resolver, int(value_vid)) if isinstance(value_vid, int) else None
    )
    value_val = unbox_primitive_handle_if_needed(
        builder,
        _canonical_i64(builder, value_val, name_hint="exact_field_set_value"),
        value_meta,
        name_hint=f"exact_field_set_{value_vid}",
    )
    value_val = _canonical_i64(builder, value_val, name_hint="exact_field_set_final")
    if field_plan.get("declared_type") in ("Bool", "BoolBox", "bool", "i1"):
        nonzero = builder.icmp_unsigned("!=", value_val, ir.Constant(i64, 0))
        value_val = builder.zext(nonzero, i64, name="exact_field_set_bool")
    if route is not None and _use_native_direct(route, storage):
        ptr = _direct_slot_payload_ptr(builder, recv_h, slot)
        builder.store(value_val, ptr)
        return ir.Constant(i64, 1)

    operands = [recv_h, ir.Constant(i64, slot), value_val]
    if route is None:
        callee = _declare(module, "nyash.object.field_set_hii", ir.VoidType(), [i64, i64, i64])
        builder.call(callee, operands)
        return ir.Constant(i64, 0)

    callee = _declare(module, route["selected_bridge_symbol"], i64, [i64, i64, i64])
    status = builder.call(callee, operands, name="exact_slot_set")
    _trap_if_status_zero(builder, status, name_hint="exact_slot_set")
    return status
