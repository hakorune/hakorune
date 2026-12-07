from typing import Any, Dict, List, Optional

from cfg.utils import (
    collect_arrayish_value_ids,
    collect_integerish_value_ids,
    collect_non_negative_value_ids,
    collect_stringish_value_ids,
)
from context import FunctionLowerContext


def _safe_metadata(func_data: Dict[str, Any]) -> Dict[str, Any]:
    metadata = func_data.get("metadata", {}) if isinstance(func_data, dict) else {}
    return metadata if isinstance(metadata, dict) else {}


def _as_int_or_none(value: Any) -> Optional[int]:
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


def _load_value_types_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = _safe_metadata(func_data)
    value_types_json = metadata.get("value_types", {})
    builder.resolver.value_types = {}
    if not isinstance(value_types_json, dict):
        return
    for vid_str, vtype in value_types_json.items():
        vid = _as_int_or_none(vid_str)
        if vid is None:
            continue
        builder.resolver.value_types[vid] = vtype


def _load_exact_numeric_route_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = func_data.get("metadata", {}) if isinstance(func_data, dict) else {}

    def routes_by_dst(key: str) -> Dict[int, Dict[str, Any]]:
        rows = metadata.get(key, []) if isinstance(metadata, dict) else []
        result: Dict[int, Dict[str, Any]] = {}
        if not isinstance(rows, list):
            return result
        for row in rows:
            if not isinstance(row, dict):
                continue
            try:
                dst = int(row.get("dst"))
            except (TypeError, ValueError):
                continue
            normalized = dict(row)
            normalized["dst"] = dst
            for value_key in ("lhs", "rhs", "block", "instruction_index"):
                try:
                    normalized[value_key] = int(normalized[value_key])
                except (KeyError, TypeError, ValueError):
                    pass
            result[dst] = normalized
        return result

    builder.resolver.exact_numeric_binary_op_routes_by_dst = routes_by_dst(
        "exact_numeric_binary_op_routes"
    )
    builder.resolver.exact_numeric_compare_routes_by_dst = routes_by_dst(
        "exact_numeric_compare_routes"
    )
    builder.resolver.exact_numeric_shift_routes_by_dst = routes_by_dst(
        "exact_numeric_shift_routes"
    )


def _load_map_lookup_fusion_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("map_lookup_fusion_routes", [])
    by_site: Dict[tuple[int, int], List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.map_lookup_fusion_routes_by_site = {}
        return

    int_keys = (
        "block",
        "get_instruction_index",
        "has_instruction_index",
        "receiver_value",
        "key_value",
        "key_const",
        "get_result_value",
        "has_result_value",
        "stored_value_const",
    )
    bool_keys = ("stored_value_known_nonzero",)

    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        try:
            block = int(normalized.get("block"))
            get_instruction_index = int(normalized.get("get_instruction_index"))
            has_instruction_index = int(normalized.get("has_instruction_index"))
        except (TypeError, ValueError):
            continue
        normalized["block"] = block
        normalized["get_instruction_index"] = get_instruction_index
        normalized["has_instruction_index"] = has_instruction_index
        for key in int_keys:
            if key in {"block", "get_instruction_index", "has_instruction_index"}:
                continue
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            try:
                normalized[key] = int(value)
            except (TypeError, ValueError):
                pass
        for key in bool_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            if isinstance(value, bool):
                normalized[key] = value
                continue
            if isinstance(value, str):
                lowered = value.strip().lower()
                if lowered in {"1", "true", "yes"}:
                    normalized[key] = True
                    continue
                if lowered in {"0", "false", "no"}:
                    normalized[key] = False
                    continue
            normalized[key] = bool(value)

        by_site.setdefault((block, get_instruction_index), []).append(normalized)
        by_site.setdefault((block, has_instruction_index), []).append(normalized)

    builder.resolver.map_lookup_fusion_routes_by_site = by_site


def _load_map_repr_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("map_repr_plans", [])
    by_site: Dict[tuple[int, int], List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.map_repr_plans_by_site = {}
        return

    int_keys = (
        "block",
        "instruction_index",
        "site_id",
        "receiver_value",
        "key_value",
        "result_value",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        try:
            block = int(normalized.get("block"))
            instruction_index = int(normalized.get("instruction_index"))
        except (TypeError, ValueError):
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            try:
                normalized[key] = int(value)
            except (TypeError, ValueError):
                pass
        by_site.setdefault((block, instruction_index), []).append(normalized)

    builder.resolver.map_repr_plans_by_site = by_site


def _load_local_fastpath_fact_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("local_fastpath_facts", [])
    by_site: Dict[tuple[int, int], List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.local_fastpath_facts_by_site = {}
        return

    int_keys = (
        "block",
        "instruction_index",
        "site_id",
        "receiver_value",
        "key_value",
        "object_id",
        "alias_class",
        "route_plan_id",
        "storage_plan_id",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        try:
            block = int(normalized.get("block"))
            instruction_index = int(normalized.get("instruction_index"))
        except (TypeError, ValueError):
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            try:
                normalized[key] = int(value)
            except (TypeError, ValueError):
                pass
        by_site.setdefault((block, instruction_index), []).append(normalized)

    builder.resolver.local_fastpath_facts_by_site = by_site


def _load_local_map_storage_realization_plan_metadata(
    builder, func_data: Dict[str, Any]
) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("local_map_storage_realization_plans", [])
    by_receiver: Dict[int, List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.local_map_storage_realization_plans_by_receiver = {}
        return

    int_keys = (
        "receiver_value",
        "candidate_set_count",
        "candidate_scalar_get_count",
    )
    bool_keys = (
        "publication_materialization_required",
        "backend_lowering_enabled",
        "runtime_helper_enabled",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        receiver_value = _as_int_or_none(normalized.get("receiver_value"))
        if receiver_value is None:
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            coerced = _as_int_or_none(value)
            normalized[key] = coerced if coerced is not None else value
        for key in bool_keys:
            normalized[key] = _as_bool_or_none(normalized.get(key))
        by_receiver.setdefault(receiver_value, []).append(normalized)

    builder.resolver.local_map_storage_realization_plans_by_receiver = by_receiver


def _load_local_i64_map_direct_storage_plan_metadata(
    builder, func_data: Dict[str, Any]
) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("local_i64_map_direct_storage_plans", [])
    by_receiver: Dict[int, List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.local_i64_map_direct_storage_plans_by_receiver = {}
        return

    int_keys = (
        "receiver_value",
        "known_i64_key_set_count",
        "scalar_get_count",
    )
    bool_keys = (
        "entry_value_tracking_enabled",
        "publication_materialization_required",
        "backend_lowering_enabled",
        "runtime_helper_enabled",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        receiver_value = _as_int_or_none(normalized.get("receiver_value"))
        if receiver_value is None:
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            coerced = _as_int_or_none(value)
            normalized[key] = coerced if coerced is not None else value
        for key in bool_keys:
            normalized[key] = _as_bool_or_none(normalized.get(key))
        by_receiver.setdefault(receiver_value, []).append(normalized)

    builder.resolver.local_i64_map_direct_storage_plans_by_receiver = by_receiver


def _load_local_i64_map_entry_value_tracking_plan_metadata(
    builder, func_data: Dict[str, Any]
) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("local_i64_map_entry_value_tracking_plans", [])
    by_receiver: Dict[int, List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.local_i64_map_entry_value_tracking_plans_by_receiver = {}
        return

    int_keys = (
        "receiver_value",
        "set_block",
        "set_instruction_index",
        "key_value",
        "value_value",
        "key_const_if_known",
        "value_const_if_known",
    )
    bool_keys = (
        "backend_lowering_enabled",
        "runtime_helper_enabled",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        receiver_value = _as_int_or_none(normalized.get("receiver_value"))
        if receiver_value is None:
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            coerced = _as_int_or_none(value)
            normalized[key] = coerced if coerced is not None else value
        for key in bool_keys:
            normalized[key] = _as_bool_or_none(normalized.get(key))
        by_receiver.setdefault(receiver_value, []).append(normalized)

    builder.resolver.local_i64_map_entry_value_tracking_plans_by_receiver = by_receiver


def _as_bool_or_none(value: Any) -> Optional[bool]:
    if value is None:
        return None
    if isinstance(value, bool):
        return value
    if isinstance(value, str):
        lowered = value.strip().lower()
        if lowered in {"1", "true", "yes"}:
            return True
        if lowered in {"0", "false", "no"}:
            return False
    return bool(value)


def _load_direct_array_access_plan_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = func_data.get("metadata", {}) if isinstance(func_data, dict) else {}
    rows = metadata.get("direct_array_access_plans", []) if isinstance(metadata, dict) else []
    by_site: Dict[tuple[int, int], List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.direct_array_access_plans_by_site = {}
        return

    int_keys = (
        "block",
        "instruction_index",
        "receiver_value",
        "index_value",
        "value_value",
        "result_value",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        try:
            block = int(normalized.get("block"))
            instruction_index = int(normalized.get("instruction_index"))
        except (TypeError, ValueError):
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            try:
                normalized[key] = int(value)
            except (TypeError, ValueError):
                pass
        proof_ids = normalized.get("proof_ids")
        if isinstance(proof_ids, list):
            normalized["proof_ids"] = [
                item for item in proof_ids if isinstance(item, str) and item
            ]
        elif isinstance(normalized.get("proof_kind"), str):
            normalized["proof_ids"] = [normalized["proof_kind"]]
        else:
            normalized["proof_ids"] = []
        by_site.setdefault((block, instruction_index), []).append(normalized)
    builder.resolver.direct_array_access_plans_by_site = by_site

    decision_rows = metadata.get("route_decisions", []) if isinstance(metadata, dict) else []
    builder.resolver.route_decisions_metadata_present = (
        isinstance(metadata, dict)
        and "route_decisions" in metadata
        and isinstance(decision_rows, list)
    )
    decisions_by_site: Dict[tuple[int, int], List[Dict[str, Any]]] = {}
    if isinstance(decision_rows, list):
        for row in decision_rows:
            if not isinstance(row, dict):
                continue
            normalized = dict(row)
            try:
                block = int(normalized.get("block"))
                instruction_index = int(normalized.get("instruction_index"))
            except (TypeError, ValueError):
                continue
            normalized["block"] = block
            normalized["instruction_index"] = instruction_index
            decisions_by_site.setdefault((block, instruction_index), []).append(normalized)
    builder.resolver.route_decisions_by_site = decisions_by_site


def _load_fastmem_access_plan_metadata(builder, func_data: Dict[str, Any]) -> None:
    metadata = _safe_metadata(func_data)
    rows = metadata.get("fastmem_access_plans", [])
    by_site: Dict[tuple[int, int], List[Dict[str, Any]]] = {}
    if not isinstance(rows, list):
        builder.resolver.fastmem_access_plans_by_site = {}
        return

    int_keys = (
        "block",
        "instruction_index",
        "region",
        "base",
        "value",
        "result",
        "table",
        "index",
        "byte_offset",
        "field_size",
        "alignment",
        "element_stride",
        "element_size",
        "length",
    )
    for row in rows:
        if not isinstance(row, dict):
            continue
        normalized = dict(row)
        try:
            block = int(normalized.get("block"))
            instruction_index = int(normalized.get("instruction_index"))
        except (TypeError, ValueError):
            continue
        for key in int_keys:
            value = normalized.get(key)
            if value is None:
                normalized[key] = None
                continue
            try:
                normalized[key] = int(value)
            except (TypeError, ValueError):
                pass
        by_site.setdefault((block, instruction_index), []).append(normalized)
    builder.resolver.fastmem_access_plans_by_site = by_site


def _seed_resolver_fact_sets(
    builder,
    context: FunctionLowerContext,
    blocks: List[Dict[str, Any]],
    *,
    collect_non_negative=collect_non_negative_value_ids,
    collect_integerish=collect_integerish_value_ids,
    collect_arrayish=collect_arrayish_value_ids,
    collect_stringish=collect_stringish_value_ids,
) -> None:
    try:
        context.non_negative_value_ids = collect_non_negative(blocks)
        builder.resolver.non_negative_ids = context.non_negative_value_ids
    except (TypeError, ValueError):
        context.non_negative_value_ids = set()
        builder.resolver.non_negative_ids = context.non_negative_value_ids

    try:
        context.integerish_value_ids = collect_integerish(blocks)
        builder.resolver.integerish_ids = context.integerish_value_ids
    except (TypeError, ValueError):
        context.integerish_value_ids = set()
        builder.resolver.integerish_ids = context.integerish_value_ids

    try:
        context.resolver_array_ids = collect_arrayish(blocks)
        builder.resolver.array_ids = context.resolver_array_ids
    except (TypeError, ValueError):
        context.resolver_array_ids = set()
        builder.resolver.array_ids = context.resolver_array_ids

    try:
        inferred_stringish = collect_stringish(blocks)
        context.resolver_string_ids.clear()
        context.resolver_string_ids.update(inferred_stringish)
        builder.resolver.string_ids = context.resolver_string_ids
    except (TypeError, ValueError):
        context.resolver_string_ids.clear()
        builder.resolver.string_ids = context.resolver_string_ids
