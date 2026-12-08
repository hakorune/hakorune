"""Typed-object exact-slot inventory helpers.

These helpers derive report/check vocabulary from MIR JSON without changing
runtime behavior.
"""

from __future__ import annotations

from collections import Counter
from typing import Any


SIGNED_STORAGE_FAMILIES = {"i8", "i16", "i32", "i64", "isize"}
UNSIGNED_STORAGE_FAMILIES = {"u8", "u16", "u32", "u64", "usize"}
NATIVEDIRECT_REQUIRED_FACT_KEYS = (
    "object_storage_pinned_required",
    "field_address_stable_required",
    "object_generation_required",
    "slot_layout_stable_required",
    "handle_generation_validation_required",
    "lease_region_required",
    "lease_barrier_policy_required",
)


def root_list(data: dict[str, Any], key: str) -> list[dict[str, Any]]:
    value = data.get(key)
    if not isinstance(value, list):
        return []
    return [row for row in value if isinstance(row, dict)]


def typed_object_exact_slot_route_decisions(mir: dict[str, Any]) -> list[dict[str, Any]]:
    decisions: list[dict[str, Any]] = []
    for function in root_list(mir, "functions"):
        metadata = function.get("metadata")
        if not isinstance(metadata, dict):
            continue
        route_decisions = metadata.get("route_decisions")
        if not isinstance(route_decisions, list):
            continue
        for decision in route_decisions:
            if not isinstance(decision, dict):
                continue
            if decision.get("source_plan_kind") != "TypedObjectExactSlotRoute":
                continue
            if decision.get("selected_lowering_form") not in ("exact_helper_bridge", "native_direct"):
                continue
            decisions.append(decision)
    return decisions


def _sorted_join(values: set[str]) -> str:
    if not values:
        return "none"
    return ",".join(sorted(values))


def typed_object_exact_route_sample_rows(
    exact_slot_route_decisions: list[dict[str, Any]],
) -> list[tuple[str, str]]:
    if not exact_slot_route_decisions:
        return []
    first_route = exact_slot_route_decisions[0]
    return [
        (
            "typed_object_exact_route_0_function",
            str(first_route.get("function", "unknown")),
        ),
        (
            "typed_object_exact_route_0_site_id",
            str(first_route.get("site_id", "unknown")),
        ),
        (
            "typed_object_exact_route_0_selected_route",
            str(first_route.get("selected_route", "unknown")),
        ),
        (
            "typed_object_exact_route_0_selected_lowering_form",
            str(first_route.get("selected_lowering_form", "unknown")),
        ),
        (
            "typed_object_exact_route_0_selected_bridge_symbol",
            str(first_route.get("selected_bridge_symbol") or "none"),
        ),
    ]


def typed_object_exact_slot_inventory(mir: dict[str, Any]) -> dict[str, int | str]:
    decisions = typed_object_exact_slot_route_decisions(mir)
    counts: Counter[tuple[str, str]] = Counter()
    bridge_symbols = set()
    lowering_forms = set()
    for decision in decisions:
        counts[decision.get("semantic_op"), decision.get("selected_storage")] += 1
        if symbol := decision.get("selected_bridge_symbol"):
            bridge_symbols.add(symbol)
        lowering_forms.add(decision["selected_lowering_form"])

    # These counts describe declared routes. The active store and generated
    # code are outside MIR, so no runtime or compatibility hits are inferred.
    return {
        "typed_object_exact_slot_get_i64_count": sum(counts["FieldGet", storage] for storage in SIGNED_STORAGE_FAMILIES),
        "typed_object_exact_slot_set_i64_count": sum(counts["FieldSet", storage] for storage in SIGNED_STORAGE_FAMILIES),
        "typed_object_exact_slot_get_u64_count": sum(counts["FieldGet", storage] for storage in UNSIGNED_STORAGE_FAMILIES),
        "typed_object_exact_slot_set_u64_count": sum(counts["FieldSet", storage] for storage in UNSIGNED_STORAGE_FAMILIES),
        "typed_object_exact_slot_get_handle_count": counts["FieldGet", "handle"],
        "typed_object_exact_slot_set_handle_count": counts["FieldSet", "handle"],
        "typed_object_exact_helper_call_count": sum(
            decision["selected_lowering_form"] == "exact_helper_bridge"
            for decision in decisions
        ),
        "typed_object_inline_slot_load_count": 0,
        "typed_object_inline_slot_store_count": 0,
        "typed_object_compat_field_get_count": 0,
        "typed_object_get_compat_i64_count": 0,
        "typed_object_exact_name_lookup_count": 0,
        "typed_object_exact_internal_dispatch_count": 0,
        "typed_object_exact_silent_fallback_count": 0,
        "typed_object_required_route_failfast_count": sum(row.get("fallback_policy") == "fail_fast" for row in decisions),
        "typed_object_exact_slot_eligible_count": len(decisions),
        "typed_object_exact_slot_compat_legacy_count": 0,
        "typed_object_exact_route_decision_count": len(decisions),
        "typed_object_exact_lowering_forms": _sorted_join(lowering_forms),
        "typed_object_exact_bridge_symbols": _sorted_join(bridge_symbols),
    }


def typed_object_exact_slot_nativedirect_readiness_inventory(
    mir: dict[str, Any],
) -> dict[str, int | str]:
    exact_inventory = typed_object_exact_slot_inventory(mir)
    native_routes = {
        row["receiver_box_name"]
        for row in typed_object_exact_slot_route_decisions(mir)
        if row["selected_lowering_form"] == "native_direct"
        and isinstance(row.get("receiver_box_name"), str)
    }
    return {
        **exact_inventory,
        "typed_object_native_direct_candidate_count": len(native_routes),
        "typed_object_native_direct_ready": 0,
        "typed_object_native_direct_open": 0,
        "typed_object_direct_load_store_open": 0,
        "typed_object_native_direct_storage_substrate": "PinnedTypedObjectArena",
        "typed_object_native_direct_fallback_boundary": "explicit_materialized_view_handle",
        "typed_object_native_direct_selected_next": "typed_object_exact_slot_nativedirect_guard_surface",
    }


def typed_object_exact_slot_nativedirect_guard_surface_inventory(
    readiness: dict[str, int | str]
) -> dict[str, int | str]:
    return {
        "output_contract": "typed-object-exact-slot-nativedirect-guard-surface-v0",
        "input_contract": "typed-object-exact-slot-nativedirect-readiness-inventory-v0",
        "workload_id": str(
            readiness.get("workload_id", "representative-object-lifecycle-small-block-v0")
        ),
        "candidate_representation": "NativeDirect",
        "selected_route": "hako.typed_object.slot_load_i64",
        "selected_lowering_form": "exact_helper_bridge",
        "storage_substrate": "PinnedTypedObjectArena",
        "fallback_boundary": "explicit_materialized_view_handle",
        "typed_object_native_direct_ready": int(
            readiness.get("typed_object_native_direct_ready", 0)
        ),
        "typed_object_native_direct_open": int(
            readiness.get("typed_object_native_direct_open", 0)
        ),
        "typed_object_direct_load_store_open": int(
            readiness.get("typed_object_direct_load_store_open", 0)
        ),
        "object_storage_pinned_required": 1,
        "field_address_stable_required": 1,
        "object_generation_required": 1,
        "slot_layout_stable_required": 1,
        "handle_generation_validation_required": 1,
        "lease_region_required": 1,
        "lease_barrier_policy_required": 1,
        "silent_fallback_allowed": 0,
        "helper_load_writeback_substitution_allowed": 0,
        "raw_runtime_vec_pointer_exposure_allowed": 0,
        "by_name_hako_alloc_special_case_allowed": 0,
        "selected_next": "typed_object_exact_slot_nativedirect_pilot_selection",
        "winner_claim": 0,
        "replacement_active": 0,
        "hook_installed": 0,
        "global_allocator": 0,
        "summary": "ok",
    }


def typed_object_exact_slot_nativedirect_pilot_selection_inventory(
    guard_surface: dict[str, int | str]
) -> dict[str, int | str]:
    return {
        "output_contract": "typed-object-exact-slot-nativedirect-pilot-selection-v0",
        "input_contract": "typed-object-exact-slot-nativedirect-guard-surface-v0",
        "candidate_representation": str(
            guard_surface.get("candidate_representation", "NativeDirect")
        ),
        "selected_owner": "llvm_field_access_typed_object_exact_slot_nativedirect_pilot_selection",
        "selected_owner_file": "src/llvm_py/instructions/field_access_helpers_typed.py",
        "selected_backend": "typed_object_exact_slot_nativedirect",
        "selected_route": str(
            guard_surface.get("selected_route", "hako.typed_object.slot_load_i64")
        ),
        "selected_lowering_form": str(
            guard_surface.get("selected_lowering_form", "exact_helper_bridge")
        ),
        "storage_substrate": str(
            guard_surface.get("storage_substrate", "PinnedTypedObjectArena")
        ),
        "fallback_boundary": str(
            guard_surface.get(
                "fallback_boundary", "explicit_materialized_view_handle"
            )
        ),
        "required_facts": "|".join(NATIVEDIRECT_REQUIRED_FACT_KEYS),
        "pilot_open": 0,
        "implementation_open": 0,
        "optimization_open": 0,
        "llvm_lowering_open": 0,
        "native_direct_open": 0,
        "direct_load_store_open": 0,
        "selected_next": "typed_object_exact_slot_nativedirect_pilot_implementation",
        "winner_claim": 0,
        "replacement_active": 0,
        "hook_installed": 0,
        "global_allocator": 0,
        "summary": "ok",
    }


def typed_object_exact_slot_nativedirect_pilot_route_selection_inventory(
    implementation: dict[str, int | str]
) -> dict[str, int | str]:
    return {
        "output_contract": "typed-object-exact-slot-nativedirect-pilot-route-selection-v0",
        "input_contract": "typed-object-exact-slot-nativedirect-pilot-implementation-v0",
        "candidate_representation": str(
            implementation.get("candidate_representation", "NativeDirect")
        ),
        "selected_owner": "mir_route_decision_typed_object_exact_slot_nativedirect_pilot_route_selection",
        "selected_owner_file": "src/mir/route_decision.rs",
        "selected_backend": "typed_object_exact_slot_nativedirect",
        "selected_route": str(
            implementation.get("selected_route", "hako.typed_object.slot_load_i64")
        ),
        "selected_lowering_form": "native_direct",
        "selected_bridge_symbol": "none",
        "storage_substrate": str(
            implementation.get("storage_substrate", "PinnedTypedObjectArena")
        ),
        "fallback_boundary": str(
            implementation.get(
                "fallback_boundary", "explicit_materialized_view_handle"
            )
        ),
        "required_facts": "|".join(NATIVEDIRECT_REQUIRED_FACT_KEYS),
        "pilot_open": 1,
        "implementation_open": 1,
        "optimization_open": 1,
        "llvm_lowering_open": 1,
        "native_direct_open": 1,
        "direct_load_store_open": 1,
        "route_decision_native_direct_supported": 1,
        "helper_bridge_default_unchanged": 1,
        "helper_bridge_fallback_removed": 0,
        "winner_claim": 0,
        "replacement_active": 0,
        "hook_installed": 0,
        "global_allocator": 0,
        "selected_next": "typed_object_exact_slot_nativedirect_native_direct_smoke",
        "summary": "ok",
    }
