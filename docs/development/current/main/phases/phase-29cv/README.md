---
Status: Active
Decision: accepted
Date: 2026-04-30
Scope: post-EXE-direct `Program(JSON v0)` keeper closeout after phase-29ci P26.
Related:
  - docs/development/current/main/CURRENT_STATE.toml
  - docs/development/current/main/10-Now.md
  - docs/development/current/main/phases/phase-29ci/P26-NYLLVMC-ENTRY-ARGS-BIRTH-PURE-FIRST.md
  - tools/selfhost/README.md
---

# Phase 29cv: Program JSON v0 Keeper Closeout

## Goal

Finish the `Program(JSON v0)` cleanup after the normal
`tools/selfhost/selfhost_build.sh --exe` route stopped producing Stage-B
Program(JSON v0).

This phase is not a broad language or backend redesign. It is a BoxShape
closeout lane: inventory the remaining keepers, move each keeper behind the
right owner, and delete dead helper surface when the repo no longer calls it.

## Current Read

- `phase-29ci` closed the public wrapper and raw-compat caller cleanup, then
  P26 unblocked the direct source -> MIR(JSON) -> ny-llvmc EXE route.
- Normal `selfhost_build.sh --mir`, `--run`, and `--exe` are now direct
  MIR(JSON) routes.
- `selfhost_build.sh --keep-tmp` and `NYASH_SELFHOST_KEEP_RAW=1` are retired
  from the facade; the old explicit Program(JSON v0) artifact capture and
  manual Stage-A/Stage-B dev runners are archived engineering evidence.
- `Program(JSON v0)` remains as internal/compat/debug infrastructure only.
- Remaining live Program(JSON v0) surfaces are compat capsules: explicit,
  bounded owners that pin compatibility seams without becoming mainline proof.
- The remaining work is keeper classification plus small delete slices, not a
  new acceptance-shape expansion.
- Thin shell/test seam cleanup is effectively exhausted through P32. Remaining
  work is explicit keeper replacement or final delete-last cleanup.
- P341A archives the unused manual Stage-A/Stage-B Program(JSON v0) dev
  runners from active `tools/dev/program_json_v0/`; the live diagnostic debt is
  still the shared raw emit helper while Stage1/fixture keepers source it.
- P342A archives two diagnostics-only phase29ch Program(JSON) probes that had
  no active tool/smoke callers. The live Stage1 contract keepers remain
  `stage1_contract.sh`, `run_stage1_cli.sh`, and the explicit compat route
  probe.
- P343A keeps `tools/selfhost/lib/stage1_contract.sh` from sourcing the raw
  Program(JSON v0) emit helper at load time. The helper is now loaded only by
  the direct `emit-program` branch.
- P344A applies the same load-time narrowing to `stageb_helpers.sh`; fixture
  callers still use `stageb_emit_program_json_v0_fixture()`, but raw emit helper
  source happens only inside that function.
- P345A adds the Stage0 LLVM line shape inventory SSOT. Every
  `GlobalCallTargetShape` now has a status/removal reading, and
  `missing_multi_function_emitter` is locked as a uniform MIR function emitter
  target rather than permission to add body-specific shapes.
- P346A makes that inventory executable with
  `tools/checks/stage0_shape_inventory_guard.sh`, so undocumented
  `GlobalCallTargetShape` growth fails before Stage0 silently learns another
  source-helper body shape.
- P347A archives the redundant phase29ch Program(JSON) text-only diagnostics
  probe. The live explicit supplied-Program(JSON) proof remains
  `tools/dev/phase29ch_program_json_compat_route_probe.sh`, which already
  exercises the `stage1_contract_exec_program_json_compat()` text transport.
- P349A archives the phase29ch raw direct `stage1-cli` absence probe. That
  `rc=97` raw-direct evidence is historical diagnostics, not a live
  Program(JSON v0) keeper.
- P350A archives the phase29ch Program(JSON) cold compat diagnostics probe.
  Live canonical proof now uses the explicit compat route probe and the exact
  Stage1 CLI emit contract smoke instead of a diagnostics-only cold-lane probe.
- P351A archives the phase29ch selfhost Program(JSON) helper parity probe. The
  Stage1/Stage2 `emit_from_program_json_v0(...)` helper evidence remains
  runnable under archived engineering evidence, not active `tools/dev/`.
- P352A archives the now-empty active `tools/dev/program_json_v0/` capsule
  marker. Active `tools/dev` no longer has a Program(JSON v0) dev-capsule
  directory; remaining Program(JSON v0) surfaces are explicit keepers below.
- P353A adds `tools/checks/program_json_dev_surface_guard.sh` and wires it into
  quick gate, so archived Program(JSON) diagnostics probes and the empty dev
  capsule directory cannot quietly return to active `tools/dev`.
- P354A archives the remaining historical phase29ch route diagnostics probes
  from active `tools/dev`. `phase29ch_program_json_compat_route_probe.sh`
  remains the only live phase29ch dev keeper, guarded by
  `tools/checks/phase29ch_route_probe_surface_guard.sh`.
- P355A archives two completed phase29ck pre-perf diagnostics probes from
  active `tools/dev`. Live phase29ck compat/dialect keepers remain active and
  are guarded by `tools/checks/phase29ck_preperf_probe_surface_guard.sh`.
- P356A archives the closed phase29ck small-entry perf diagnostics probes from
  active `tools/dev`. The live phase-level anchor is the runtime-proof smoke,
  and `tools/checks/phase29ck_small_entry_probe_surface_guard.sh` prevents
  those historical probes from returning quietly.
- P357A archives the landed phase29ci W17 verify proof from active `tools/dev`;
  it remains runnable as engineering evidence and is guarded by
  `tools/checks/phase29ci_verify_probe_surface_guard.sh`.
- P358A archives old phase216/217 normalization bring-up canaries from active
  `tools/dev`; the current phase2160 dehang proof remains active and is guarded
  by `tools/checks/phase216217_normalization_canary_surface_guard.sh`.
- P359A repairs the invocation contract for active dev sugar pre-expand helpers
  after inventory found the documented direct helper path and composed sugar
  helper relied on executable file-mode bits that this repo does not track.
- P360A archives old one-shot/dev-env utilities from active `tools/dev`;
  `enable_phase216_env.sh` and `rename_nyash_to_hako.sh` are now historical
  engineering evidence guarded by `tools/checks/legacy_dev_utility_surface_guard.sh`.
- P361A promotes the `lang/src` include-ban check from `tools/dev` to
  `tools/checks/lang_include_surface_guard.sh`, so quick gate owns the contract
  and the old dev path cannot quietly return.
- P362A archives the unused `tools/dev/enable_mirbuilder_dev_env.sh` shell
  helper. The active MirBuilder dev profile owner remains the
  `enable_mirbuilder_dev_env()` function in `tools/smokes/v2/lib/test_runner.sh`.
- P363A adds `tools/dev/README.md` and
  `tools/checks/tools_dev_surface_inventory_guard.sh`, locking the remaining
  active `tools/dev` surface so new helpers/probes cannot appear without
  classification and a removal reading.
- P364A promotes the remaining guard-candidate dev scripts to `tools/checks`:
  MIR builder layer dependency and LoopPatternContext zero-residue checks now
  belong to quick gate instead of the active dev helper surface.
- P365A promotes the phase29ca direct-verify dominance canary from `tools/dev`
  to `tools/checks`; it remains a release-binary guard and is intentionally not
  part of quick gate.
- P366A archives the docs/manual-only `bug_origin_triage.sh` helper from active
  `tools/dev`; historical route-triage evidence remains under
  `tools/archive/legacy-selfhost/engineering/`.
- P367A promotes the EXDEV-safe `cargo_check_safe.sh` wrapper and its paired
  C preload helper to `tools/checks`, leaving `tools/dev` for active
  source/probe helpers only.
- P381FA converts the remaining by-name ladders in
  `hako_llvmc_ffi_mir_call_need_policy.inc` and
  `hako_llvmc_ffi_mir_call_shell.inc` into table-driven shim consumers. The
  next Stage0 blocker remains owner cleanup or the uniform MIR emitter, not
  another ad-hoc matcher expansion.
- P101 refreshed the caller inventory.
- P102 moved `tools/selfhost_exe_stageb.sh` default to the MIR-first `direct`
  route. `stageb-delegate` remains available only as an explicit bridge
  compat capsule.
- P103 keeps that explicit bridge capsule backend-clean by normalizing
  `nyash.console.log` / `env.console.log` print calls to `mir_call Global print`
  in the shared Program(JSON)->MIR bridge output before ny-llvmc sees the MIR
  JSON.
- P104 archived the old standalone bridge-to-EXE dev probe after explicit
  `tools/selfhost_exe_stageb.sh` `stageb-delegate` replacement proof went green.
- P105 kept `phase29cg_stage2_bootstrap_phi_verify.sh` as a bridge keep but
  guarded it against the current reduced run-only `stage1-cli` artifact. The
  replacement remains `stage1_contract_exec_mode ... emit-mir` once an
  emit-capable Stage1 env artifact is green.
- P106 locked why that replacement is not ready: Stage-B mainline-only does
  not emit the full Stage1 env MIR yet, Rust direct MIR is diagnostic-only,
  pure-first stops on unplanned `env.get/1`, and the full Stage1 env direct EXE
  route still fails MIR dominance verification.
- P107 added MIR-owned `extern_call_routes` / `LoweringPlan` metadata for
  `env.get/1`.
- P108 consumes that `EnvGet` plan in ny-llvmc pure-first without adding a raw
  backend `env.get` matcher. Remaining replacement blockers are the
  emit-capable Stage1 env artifact and the direct EXE MIR dominance failure.
- P109 consumes canonical MIR `keepalive` as a pure-first no-op after P108
  moved the Stage1 env direct MIR stop-line from `env.get/1` to lifecycle
  intent. The next observed pure-first stop is
  `mir_call Global BuildBox.emit_program_json_v0/2`.
- P110 locks that `BuildBox.emit_program_json_v0/2` stop as a Stage1
  authority/route split issue, not a backend accept-shape target. The thin
  `entry/stage1_cli_env_entry.hako` remains a green run-only bootstrap entry;
  the full `stage1_cli_env.hako` remains the emit-capable authority cluster and
  must not be made green by adding a raw ny-llvmc `BuildBox` matcher.
- P111 restores full `stage1_cli_env.hako` `Main.main()` to the thin dispatcher
  shape described by the Stage1 env boxes. The source-to-Program authority stays
  in `Stage1SourceProgramAuthorityBox`, and the source-to-MIR authority stays in
  `Stage1SourceMirAuthorityBox`; `Main` no longer carries a stale inline
  `BuildBox.emit_program_json_v0/2` call. The next pure-first stop is now the
  typed user/global-call boundary at `Stage1ModeContractBox.resolve_mode/0`.
- P112 classifies that typed user/global-call boundary as
  `global_call_routes` / `LoweringPlan tier=Unsupported`. ny-llvmc still
  fail-fasts, but the reason moves from raw `mir_call_no_route` discovery to
  `lowering_plan_unsupported_global_call`.
- P113 enriches `global_call_routes` with MIR module target facts. The
  `Stage1ModeContractBox.resolve_mode/0` stop now reports
  `missing_multi_function_emitter`, which means the callee exists and arity
  matches, but generic pure still emits only the selected entry function.
- P114 makes the C generic pure program view module-shaped (`functions[]`,
  `function_count`, selected entry, `entry_index`) while preserving entry-only
  emission. This is the structural landing point for the next multi-function
  emitter card.
- P115 adds a C `LoweringPlanGlobalCallView` and routes the unsupported
  user/global-call diagnostic through that typed view. The stop-line remains
  `missing_multi_function_emitter`, but the backend failure site no longer
  hand-parses the global-call plan fields.
- P116 adds `target_symbol` for same-module `global_call_routes` and emits
  module function declarations in generic pure before the entry definition.
  `UserGlobalCall` is still unsupported; this only gives the next call-emitter
  card a typed symbol/declaration contract.
- P117 adds the C direct-target validator for plan-backed same-module global
  calls and traces `global_call_direct_target_pending` when a site is ready but
  still blocked on function-body emission.
- P118 adds the first narrow same-module global-call lowering slice:
  `numeric_i64_leaf` target functions are emitted as LLVM definitions and only
  then become `DirectAbi` `UserGlobalCall` targets. Non-leaf targets, including
  `Stage1ModeContractBox.resolve_mode/0`, remain on the
  `missing_multi_function_emitter` stop-line.
- P119 separates generic pure lowering into an explicit per-function state
  seam. P120 uses that seam for same-module `generic_pure_string_body`
  definitions, so `Stage1ModeContractBox.resolve_mode/0` no longer requires a
  raw backend matcher.
- P147-P148 tighten MIR-owned global-call classification for unknown-return
  string/void sentinel bodies and exact string return parameter passthrough.
  This keeps parameter inference narrow while advancing the source-execution
  route through the mode contract.
- P149 makes void-typed return-profile diagnostics propagate nested global-call
  blockers instead of hiding them behind sentinel metadata.
- P150 makes `BuildBox._resolve_parse_src/1` materialize fallback source text
  through an owner-local helper. The current pure-first stop is now the parser
  authority boundary:
  `BuildBox._parse_program_json/1 -> generic_string_unsupported_instruction`.
- P151 keeps that boundary non-lowerable but improves the MIR-owned diagnostic:
  the stop now propagates to
  `ParserBox.parse_program2 -> generic_string_unsupported_known_receiver_method`.
- P207a locks the Stage0 size guard for the remaining source-execution work:
  Stage0 may own generic MIR(JSON)->object/exe bootstrap and recovery plumbing,
  but it must not clone Stage1/selfhost parser, mirbuilder, normalizer, route,
  or canonical policy semantics. New blockers should prefer explicit MIR facts
  and a uniform MIR function emitter over new body-shape/C-shim semantics.
- P207b keeps that guard active for
  `LoopScanBox.find_loop_var_name/2`: the blocker is handled by source-flow
  cleanup that removes a mutable string/null PHI, not by expanding
  `generic_string_body` or ny-llvmc body-specific semantics. The source-exe
  probe now advances to `BoxTypeInspectorBox.is_map/1`.
- P207c applies the same guard to `BoxTypeInspectorBox.is_map/1`: the bool
  predicate no longer routes through `_describe/1` plus `MapBox.get`, so
  Stage0 does not need generic-i64 MapBox metadata-read semantics for that
  wrapper. The source-exe probe now advances to
  `LowerLoopLocalReturnVarBox.try_lower/1`.
- P207d keeps `LowerLoopLocalReturnVarBox.try_lower/1` on the source-cleanup
  path by splitting the combined null/empty varname guard. The goal is to keep
  void-sentinel control flow out of later string PHIs without adding
  `generic_string_body` semantics. The source-exe probe now advances to
  `JsonFragBox.read_bool_from/2`.
- P207e keeps `JsonFragBox.read_bool_from/2` on the existing scalar lane by
  inlining the final `t/f/null` return split. This avoids a void-typed
  `_to_bool10/1` call result without adding a JsonFrag bool-reader shape. The
  source-exe probe now reports a transitive
  `BoxTypeInspectorBox.is_map/1` target-shape blocker in a deeper MIR/JSON
  emit path.
- P207f applies the same direct scalar cleanup to
  `BoxTypeInspectorBox.is_array/1`, removing the sibling `_describe/1` plus
  `MapBox.get` wrapper from the JSON emit chain without adding Stage0
  map-read semantics. Route inventory now classifies
  `BoxHelpers.is_array/1 -> BoxTypeInspectorBox.is_array/1` as
  `DirectAbi generic_i64_body`; the source-exe probe still reports a
  transitive `BoxTypeInspectorBox.is_map/1` blocker in the deeper MIR/JSON
  emit path.
- P207g identifies that blocker as a MIR emitter ownership problem, not an
  `is_map` predicate problem: the MIR schema emitter and the generic
  `JSON.stringify` facade both define `JsonEmitBox`, so MIR module emit routes
  can be pulled into recursive generic stringify. The cleanup splits the MIR
  emitter owner to `MirJsonEmitBox` and keeps Stage0 from learning arbitrary
  MapBox/ArrayBox JSON semantics. The old transitive
  `BoxTypeInspectorBox.is_map/1` blocker is gone; the source-exe probe now
  stops later at `LowerIfCompareFoldVarIntBox._resolve_side/3` with
  `generic_string_return_not_string`.
- P207h keeps that next blocker on the source-flow path by making
  `LowerIfCompareFoldVarIntBox._resolve_side/3` an explicit i64/null numeric
  resolver. It coerces JsonFrag numeric-token strings at the resolver boundary
  instead of adding a new Stage0 body shape. The source-exe first blocker now
  advances to `BoxHelpers.array_len/1` inside the MIR JSON emitter path; a
  narrower `_resolve_side/3` ABI residual remains route-visible but is no
  longer the first blocker.
- P207i keeps the `BoxHelpers.array_len/1` blocker as a MIR emitter source
  contract issue: schema-owned MIR arrays in `MirJsonEmitBox` now use direct
  `.length()` reads instead of routing through the broad common helper. The
  source-exe first blocker advances to `BoxHelpers.value_i64/1`; Stage0 still
  does not learn unknown-receiver `.length()` semantics.
- P207j keeps the `BoxHelpers.value_i64/1` blocker inside the same MIR emitter
  owner: `_expect_i64/2` now unwraps MIR numeric fields locally instead of
  routing through the broad common helper. Backend wrapper semantics stay
  unchanged. The source-exe first blocker advances to owner-local
  `MirJsonEmitBox._expect_i64/2`.

注記(CD-1): `tools/dev/enable_mirbuilder_dev_env.sh`(`f9c0098ccc` で archive へ) は退役済み。

## Compat Capsule Rules

- A capsule must have a named entrypoint and a clear input/output boundary.
- A capsule may produce or consume Program(JSON v0) internally, but it must not
  be read as the day-to-day compiler route.
- `selfhost_build.sh` must stay MIR-first and must not source capsule routes as
  facade shortcuts.
- A capsule is deleted only after it has a MIR-first replacement or an archive
  owner.
- Passing a capsule probe proves the compat seam only; primary proof stays on
  MIR(JSON) mainline gates.

## Compat Capsule Buckets

1. Explicit Stage-B artifact diagnostic probe
   - archived: `tools/archive/legacy-selfhost/engineering/program_json_v0_stageb_artifact_probe.sh`
   - archived: `tools/archive/legacy-selfhost/engineering/program_json_v0_dev_stagea.sh`
   - archived: `tools/archive/legacy-selfhost/engineering/program_json_v0_dev_stageb.sh`
   - `tools/lib/program_json_v0_compat.sh`
   - The manual artifact/dev probes are archived. The shared raw emit helper
     remains live while Stage1/fixture keepers source it.
     `selfhost_build.sh` must not own or source this route.
2. Program(JSON)->MIR bridge capsule
   - `tools/selfhost/lib/stageb_program_json_capture.sh`
   - `tools/selfhost/lib/program_json_mir_bridge.sh`
   - `tools/selfhost_exe_stageb.sh` only when explicitly run with
     `HAKORUNE_STAGE1_EMIT_ROUTE=stageb-delegate`
   - `tools/dev/phase29cg_stage2_bootstrap_phi_verify.sh`
   - Kept for explicit compat conversion work only.
   - `tools/selfhost_exe_stageb.sh` defaults to `direct`; explicit
     `stageb-delegate` is a bridge capsule.
   - The old standalone bridge-to-EXE dev probe is archived at
     `tools/archive/legacy-selfhost/engineering/phase29ci_selfhost_build_exe_consumer_probe.sh`.
   - `tools/dev/phase29cg_stage2_bootstrap_phi_verify.sh` is now guarded so it
     cannot misread the reduced run-only `stage1-cli` artifact as an
     emit-capable Stage1 env artifact.
   - P108 proved the plan-backed `env.get/1` consumer and P109 removed
     `keepalive` as a backend blocker. P110 records the next full-env stop as
     `BuildBox.emit_program_json_v0/2`, which is Stage1 authority surface
     rather than a backend matcher target. This caller stays in the bridge
     capsule until an emit-capable Stage1 env artifact or narrower emit-MIR-only
     owner is green on the MIR-first replacement path.
   - This capsule is not a primary proof route and is not part of
     `selfhost_build.sh` mainline routing.
3. Stage1 contract keepers
   - `tools/selfhost/lib/stage1_contract.sh`
   - `tools/selfhost/compat/run_stage1_cli.sh`
   - `tools/dev/phase29ch_program_json_compat_route_probe.sh`
   - archived diagnostics-only probes:
     `tools/archive/legacy-selfhost/engineering/phase29ch_program_json_cold_compat_probe.sh`,
     `tools/archive/legacy-selfhost/engineering/phase29ch_program_json_explicit_mode_gate_probe.sh`,
     `tools/archive/legacy-selfhost/engineering/phase29ch_program_json_helper_exec_probe.sh`,
     `tools/archive/legacy-selfhost/engineering/phase29ch_program_json_text_only_probe.sh`,
     `tools/archive/legacy-selfhost/engineering/phase29ch_selfhost_program_json_helper_probe.sh`
   - Keep only for explicit contract/probe coverage.
   - Old root helpers `tools/stage1_debug.sh` and `tools/stage1_minimal.sh`
     are archived under `tools/archive/legacy-selfhost/stage1-cli/`.
4. JoinIR / MirBuilder fixture keepers
   - `tools/smokes/v2/lib/stageb_helpers.sh`
   - `tools/smokes/v2/profiles/integration/joinir/phase29bq_hako_program_json_contract_pin_vm.sh`
   - `tools/smokes/v2/profiles/integration/joinir/phase29bq_hako_mirbuilder_*`
   - Stage-B/Core smoke callers under `tools/smokes/v2/profiles/integration/stageb/`,
     `tools/smokes/v2/profiles/integration/core_direct/`, and related quick
     core fixture gates.
   - Keep while those tests explicitly assert the Program(JSON)->.hako
     MirBuilder or Stage-B/Core fixture contracts.
   - Stage-B stdout capture is shared through
     `tools/selfhost/lib/stageb_program_json_capture.sh`.
   - weaker phase2160 Stage-B shape canaries are archive-only after P35
5. Rust public compat delete-last surface
   - `--emit-program-json-v0`
   - `src/runtime/deprecations.rs`
   - `src/stage1/program_json_v0*`
   - `src/runner/stage1_bridge/**`
   - Delete only after every shell/test keeper has a replacement or an archive
     owner.

注記(CD-1): この一覧が名指す `tools/` 直下の debug・minimal script 2 本は、`84546f4b2b` で archive へ移り退役済み。

## Primary Proof Reading

- Mainline proof:
  - `selfhost_build.sh --mir`, `--run`, and `--exe`
  - `--emit-mir-json`
  - `--mir-json-file`
- Compat capsule proof:
  - Program(JSON v0) artifact capture
  - Program(JSON)->MIR bridge conversion
  - Stage1 contract compatibility
  - JoinIR / MirBuilder Program(JSON) fixture pins

Do not use a compat capsule PASS as evidence that Program(JSON v0) is still a
mainline artifact family.

## Non-goals

- Do not reintroduce mixed `--run` + Stage-B artifact execution. Use
  fail-fast and ask for either run or artifact diagnostics.
- Do not reintroduce mixed `--exe` + Stage-B artifact execution. Use direct
  EXE or artifact diagnostics.
- Do not reintroduce mixed `--mir` + Stage-B artifact output. Use direct MIR or
  artifact diagnostics.
- Do not reintroduce `selfhost_build.sh --keep-tmp` or
  `NYASH_SELFHOST_KEEP_RAW=1` as facade artifact routes. The old explicit
  artifact probe is archived under `tools/archive/legacy-selfhost/engineering/`.
- Do not expand ny-llvmc pure-first acceptance shapes here.
- Do not revive `--hako-emit-program-json` or other retired public aliases.
- Do not treat fixture-only Program(JSON) producers as day-to-day bootstrap
  route authority.

## Acceptance

Each card in this phase should keep this minimum proof bundle green unless the
card narrows it further:

```bash
bash tools/checks/current_state_pointer_guard.sh
SMOKES_ENABLE_SELFHOST=1 bash tools/smokes/v2/profiles/quick/selfhost/selfhost_build_exe_return.sh
git diff --check
```
