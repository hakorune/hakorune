# lang/src/runtime/meta — Compiler Semantic Tables

Scope:
- Own compiler-side semantic tables for stage2 cutover.
- Keep runtime kernel behavior in `runtime/kernel/`.
- Keep host transport in `runtime/host/`.

Responsibilities:
- `mir_call` route-policy retirement notes and generated metadata handoff.
- `mir_call` prepass need-flag retirement notes and generated metadata handoff.
- `mir_call` constructor/global/string-extern surface-policy retirement notes.
- `CoreMethodContract` seed rows for Array/String/Map method surfaces.
- audited support meta utilities with explicit quarantine / retirement notes.

Non-goals:
- No kernel behavior.
- No host transport.
- No raw substrate / allocator backend.
- No direct LLVM emission.

Rule:
- This layer owns tables and policy words only.
- Native seams remain responsible for lowering, probing, and final code emission.

## Current modules

- `core_method_contract_box.hako`
  - `CoreMethodContractBox.rows()`
  - `CoreMethodContractBox.schema_fields()`
  - `CoreMethodContractBox.find(box_name, method_name, arity)`
  - `CoreMethodContractBox.core_op_for(box_name, method_name, arity)`
  - owns the first Array/String/Map compiler contract seed rows.
  - carries `lowering_tier` as contract data only.
  - does not emit `.inc` code or decide hot inline lowering.
- `generated/core_method_contract_manifest.json`
  - derived from `CoreMethodContractBox`
  - guarded by `tools/checks/core_method_contract_manifest_guard.sh`
  - paired with `tools/checks/core_method_contract_inc_no_growth_guard.sh`
    to stop new `.inc` method/box-name classifier growth
  - not a semantic owner; regenerate instead of hand-editing.
- `provider_slot_contract_box.hako`
  - normalized `hako.text.scan@1` grouping for `TextSliceRange` and
    `TextFindNeedle`.
  - borrows CoreMethod operation identity; it does not redefine result/effect
    rows, select a provider, or emit runtime ABI.
  - exported as `selfhost.meta.TextScanProviderSlotContract` in
    `hako_module.toml`.
- `generated/provider_slot_contract_manifest.json`
  - deterministic projection checked by
    `tools/provider_slot_contract_manifest_codegen.py`.

## Root Invariant

- Root-level `.hako` files in this directory are semantic contract tables or
  explicit root facades only.
- Support utilities belong under `support/`.
- Each support export needs an owner-audit card and a caller-count retirement
  condition.
- `291x-300` closes the current root cleanup with `CoreMethodContractBox` as
  the only live semantic contract owner here.

## Retired Modules

- `mir_call_route_policy_box.hako`
  - retired by `291x-290`.
  - had no active `.hako` or Rust caller after the CoreMethodContract route
    metadata migration.
  - route selection stays metadata-first through
    `lang/c-abi/shims/hako_llvmc_ffi_mir_call_route_policy.inc`.
  - do not reintroduce a by-name route table unless it is generated from
    CoreMethod/manifest metadata and wired as the actual producer.
- `mir_call_need_policy_box.hako`
  - owner-audited by `291x-291` and retired by `291x-292`.
  - had no active `.hako` or Rust caller; it is registered transitional
    vocabulary debt, not the executable need-policy owner.
  - need flags stay native through
    `lang/c-abi/shims/hako_llvmc_ffi_mir_call_need_policy.inc` until a
    generated producer or typed LoweringPlan owns those flags.
  - do not reintroduce a by-name need table unless it is generated from
    CoreMethod/manifest metadata and wired as the actual producer.
- `mir_call_surface_policy_box.hako`
  - owner-audited by `291x-293` and retired by `291x-294`.
  - had no active `.hako` or Rust caller; it is registered transitional
    vocabulary debt, not the executable surface-policy owner.
  - constructor/global/string-extern surfaces stay native through
    `lang/c-abi/shims/hako_llvmc_ffi_mir_call_surface_policy.inc` until a
    generated producer or typed LoweringPlan owns those flags.
  - do not reintroduce a by-name surface table unless it is generated from
    CoreMethod/manifest metadata and wired as the actual producer.
- `using_resolver.hako`
  - owner-audited by `291x-296` and retired by `291x-297`.
  - no external `selfhost.meta.UsingResolver` user was found outside
    `UsingDecision`.
  - Stage1/Pipeline using resolver boxes remain the real compiler owners.
- `using_decision.hako`
  - owner-audited by `291x-296` and retired by `291x-297`.
  - depended only on the retired `selfhost.meta.UsingResolver` support stub.
