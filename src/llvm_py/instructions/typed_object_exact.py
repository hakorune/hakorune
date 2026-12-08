from typing import Any, Dict, Iterable, Optional


_STORAGE_TAGS = {
    "i64": 1,
    "handle": 2,
    "isize": 3,
    "usize": 4,
    "i8": 5,
    "i16": 6,
    "i32": 7,
    "u8": 8,
    "u16": 9,
    "u32": 10,
    "u64": 11,
}

_UNSIGNED_STORAGES = {"usize", "u8", "u16", "u32", "u64"}
_SIGNED_STORAGES = {"isize", "i8", "i16", "i32", "i64"}
_LEGACY_STORAGES = {"i64", "handle"}


def normalize_storage(raw: Any) -> Optional[str]:
    if not isinstance(raw, str):
        return None
    storage = raw.strip().lower()
    if storage in _STORAGE_TAGS:
        return storage
    return None


def storage_tag(raw: Any) -> Optional[int]:
    storage = normalize_storage(raw)
    if storage is None:
        return None
    return _STORAGE_TAGS.get(storage)


def is_unsigned_storage(raw: Any) -> bool:
    storage = normalize_storage(raw)
    return storage in _UNSIGNED_STORAGES


def is_signed_storage(raw: Any) -> bool:
    storage = normalize_storage(raw)
    return storage in _SIGNED_STORAGES


def is_handle_storage(raw: Any) -> bool:
    return normalize_storage(raw) == "handle"


def exact_object_plans(
    plans: Iterable[Any], functions: Iterable[Dict[str, Any]],
) -> list[Dict[str, Any]]:
    # A box with an exact field route needs the typed-object carrier even
    # when each of its fields fits the compatibility i64/handle layout.
    routed_boxes = {
        row.get("receiver_box_name")
        for function in functions
        for row in ((function.get("metadata") or {}).get("route_decisions") or [])
        if isinstance(row, dict)
        and row.get("source_plan_kind") == "TypedObjectExactSlotRoute"
        and isinstance(row.get("receiver_box_name"), str)
    }
    exact_plans = []
    for plan in plans or []:
        if not isinstance(plan, dict):
            continue
        storages = {
            normalize_storage(field.get("storage")) if isinstance(field, dict) else None
            for field in plan.get("fields", []) or []
        }
        if storages and None not in storages and (
            plan.get("box_name") in routed_boxes or storages - _LEGACY_STORAGES
        ):
            exact_plans.append(plan)
    return exact_plans


def exact_object_plan_for_box(plans: Iterable[Any], box_name: Any) -> Optional[Dict[str, Any]]:
    if not isinstance(box_name, str):
        return None
    for plan in plans or []:
        if isinstance(plan, dict) and plan.get("box_name") == box_name:
            return plan
    return None


def exact_field_plan_for_box(
    plans: Iterable[Any],
    box_name: Any,
    field_name: Any,
) -> Optional[Dict[str, Any]]:
    plan = exact_object_plan_for_box(plans, box_name)
    if plan is None or not isinstance(field_name, str):
        return None
    for field in plan.get("fields", []) or []:
        if isinstance(field, dict) and field.get("name") == field_name:
            storage = normalize_storage(field.get("storage"))
            if storage is None:
                return None
            row = dict(field)
            row["storage"] = storage
            return row
    return None

