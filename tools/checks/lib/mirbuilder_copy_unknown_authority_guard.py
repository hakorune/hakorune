#!/usr/bin/env python3
"""Freeze COPY-UNKNOWN0's LocalSSA post-success authority boundary."""

from __future__ import annotations

import sys
from pathlib import Path


TAG = "mirbuilder-copy-unknown-authority"
LOCAL = "src/mir/builder/ssa/local.rs"
MATERIALIZE = "src/mir/builder/ssa/local/materialize.rs"
POST_SUCCESS = "src/mir/builder/ssa/local/post_success.rs"
COPY_TYPE = "src/mir/builder/ssa/local/copy_type.rs"
SELF = "tools/checks/lib/mirbuilder_copy_unknown_authority_guard.py"


def fail(message: str) -> None:
    raise SystemExit(f"[{TAG}] ERROR: {message}")


def read(root: Path, relative: str) -> str:
    path = root / relative
    if not path.is_file():
        fail(f"missing {relative}")
    return path.read_text(encoding="utf-8")


def production_source(source: str) -> str:
    return source.split("#[cfg(test)]", maxsplit=1)[0]


def require_count(source: str, needle: str, expected: int, label: str) -> None:
    actual = source.count(needle)
    if actual != expected:
        fail(f"{label}: expected={expected} actual={actual}")


def require_absent(source: str, needle: str, label: str) -> None:
    if needle in source:
        fail(f"{label}: forbidden token remains: {needle}")


def main() -> None:
    root = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
    local = production_source(read(root, LOCAL))
    materialize = production_source(read(root, MATERIALIZE))
    post_success = production_source(read(root, POST_SUCCESS))
    copy_type = production_source(read(root, COPY_TYPE))

    require_count(
        materialize,
        "LocalSsaSourceTypeEntryV1::classify(",
        1,
        "source type-entry classifier consumer",
    )
    require_count(
        materialize,
        "PreparedLocalSsaPostSuccessV1::prepare(",
        1,
        "post-success decision owner",
    )
    require_count(
        materialize,
        "PreparedLocalSsaPhysicalCopyTypeV1::prepare(",
        1,
        "shared physical-Copy decision consumer",
    )
    require_count(
        materialize,
        "prepared_physical_copy_type.commit(",
        1,
        "shared physical-Copy commit consumer",
    )
    require_count(
        materialize,
        "prepared_post_success.commit(",
        1,
        "post-success commit consumer",
    )
    require_count(
        local,
        "fn ensure_inner_with_policy(",
        1,
        "checked materialization entry",
    )
    require_count(
        local,
        "LocalSsaFailurePolicyV1::Checked",
        2,
        "checked policy consumers (selected reuse and explicit checked entry)",
    )

    # The scoped carrier now forwards the formal and stored type to the
    # shared original-value Copy writer. Check each boundary directly.
    comparison = read(root, "src/mir/builder/ssa/local/checked_compare.rs")
    carrier = comparison.split("fn copy_resolved_operand(", 1)[-1]
    copy_writer = comparison.split("fn copy_in_current_block(", 1)[-1].split("#[cfg(test)]", 1)[0]
    roles = comparison.split("fn comparison_carriers(", 1)[-1].split("fn copy_resolved_operand(", 1)[0]
    require_count(carrier, "LocalSsaSourceTypeEntryV1::classify(", 1, "carrier stored-type consumer")
    require_count(carrier, "value != loan.value()", 1, "exact original carrier")
    require_count(carrier, "copy_in_current_block(builder, value, value", 1, "carrier uses the original-value Copy writer")
    require_absent(carrier, "MirType::Integer", "carrier Integer inference")
    require_count(copy_writer, "PreparedLocalSsaPhysicalCopyTypeV1::prepare(", 1, "shared original-value Copy decision")
    require_count(copy_writer, "prepared_type.commit(", 1, "shared original-value Copy commit")
    require_count(copy_writer, "src: root", 1, "direct original-value Copy")
    require_count(roles, "roles[side].is_some()", 1, "input-batch carrier duplicate refusal")

    require_count(
        post_success,
        "pub(super) fn classify_materialization(",
        1,
        "physical materialization classifier owner",
    )
    require_count(
        post_success,
        "pub(super) fn commit(",
        1,
        "post-success commit owner",
    )
    require_count(
        post_success,
        "LocalSsaMaterializationKindV1::PhysicalCopy(_)",
        1,
        "physical-Copy exact-lane exclusion",
    )
    require_count(
        post_success,
        "SuppressedByStoredUnknown { owner: String }",
        1,
        "stored-Unknown receiver compatibility decision",
    )
    require_count(
        post_success,
        "PublishBoxFromMissingType { owner: String }",
        1,
        "receiver-only Box fallback decision",
    )
    require_count(
        copy_type,
        "TypeFactDecisionV1::prepare(",
        1,
        "physical-Copy exact decision owner",
    )
    require_count(
        copy_type,
        "pub(super) fn commit(",
        1,
        "physical-Copy exact commit owner",
    )

    for forbidden, label in (
        ("value_types.insert(loc", "direct LocalSSA destination type write"),
        (
            "value_origin_newbox\n                .insert(loc",
            "direct LocalSSA destination origin write",
        ),
        ("TypeFactDecisionV1", "premature COPY0 consumer"),
        ("metadata::propagate", "metadata propagation authority"),
    ):
        require_absent(local + materialize + post_success, forbidden, label)

    oversized = [
        relative
        for relative in (LOCAL, MATERIALIZE, POST_SUCCESS, COPY_TYPE, SELF)
        if len(read(root, relative).splitlines()) >= 800
    ]
    if oversized:
        fail(f"source/check files reached 800 lines: {oversized}")

    print(
        f"[{TAG}] ok "
        "decision=1 commit=1 classifier=1 "
        "stored_unknown_lane=1 receiver_fallback_lane=1 "
        "physical_copy_decision=1 physical_copy_commit=1"
    )


if __name__ == "__main__":
    main()
