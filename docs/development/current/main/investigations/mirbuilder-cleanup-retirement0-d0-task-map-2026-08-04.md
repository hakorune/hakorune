# MIRBUILDER-CLEANUP-RETIREMENT0-D0

Status: T1-D0 baseline and T1-S0 `drain_policy_p0` retirement are closed. The
If D0-D3 boundary is landed separately; this lane remains behavior-neutral and
must not alter Recipe, route, or PHI/SSA authority. T5 records the parked
post-cutover debt/governance cleanup. The 2026-08-20 architecture review is
taskized below as P0-P5 convergence order and does not preempt the active
MirBuilder design row.
Date: 2026-09-04

This card records the cleanup opportunities raised by the dead-code audit. It
is deliberately parked outside the row selected by `CURRENT_STATE.toml`. The
goal is to reduce duplicate shells and retire proven disconnected code without
changing route selection, Recipe semantics, SSA/PHI authority, or the JSON-v0
compatibility contract.

## Worker re-audit decision (2026-08-04)

The six-item cleanup request is accepted as one ordered program, not as a
5,300-line delete. The safe dependency order is:

```text
T1-D0  freeze evidence/lint/guard baseline (read-only; immediately allowed)
  ├─ T1-S0  proof-DAG serial: migrate evidence, retire one *_p0 row/commit
  ├─ T1-S1  after its affected rows: narrow one resolved-module mask/group
  ├─ T2-S0  route-neutral Recipe carrier dedup (disjoint branch)
  ├─ T2-S1  trivial analyzer policy-matrix dedup (disjoint branch)
  └─ T3-S0  facades/callable-result/naming (split into small branches)

T4-D0..R0  JSON-v0 bridge caller-zero retirement (separate late phase)
```

`T1-D0` is the only cleanup action to run during the active If
implementation. `T2-S0`, `T2-S1`, and the first T3 census may be parallel
only when their files and guards are disjoint from the If adapter/lowerer and
the worktree is clean. `T1-S0` remains proof-DAG serial (leaf to root), while
T1-S1 waits for each affected mask's evidence. T4 is a separate late phase
lane. No cleanup commit may be mixed with D0-D1/D0-D2 or with D0-D3 selected
old-edge cutover.

Every executable row follows the same reversible transaction:

```text
caller/owner census
  -> stable replacement evidence
  -> retarget guard and focused test
  -> buildable single-purpose commit
  -> delete/retire bounded old symbol
```

Rollback is the whole row commit (including guard retarget); a failed fast
gate leaves the row parked rather than adding a new fixture or fallback.

## Audit corrections

The headline estimate of “about 5,300 lines immediately deletable” is not a
safe deletion claim.

### Tier 1: `_p0` proof modules

The current path-scoped manifest is **26** `src/mir/compiler/*_p0.rs` modules
(the broader `src/mir` tree contains 54 `_p0.rs` files, which is a different
set). All 26 compiler rows are `#[cfg(test)]` modules with zero production
callers; they are test-only evidence, not compile-only production code. The
manifest contains 115 tests in total. Nineteen rows are referenced by exact
basename/symbol guards and seven have no exact guard, but every row still
needs evidence migration before deletion. The exact guard census spans 20
guard files (some guard multiple rows). The largest is 752 lines; all remain
below the 800-line boundary.

The first baseline is not entirely green: `raw_public_cutover_parity_success_p0`
currently has 2 passing and 4 failing snapshot/parity assertions, so it is a
red parked row, not a deletion candidate. The focused compiler suite is also
not a deletion gate (`369 passed / 14 failed`); use row-specific tests plus the
affected guard and `cargo check --lib`.

Safe rule:

```text
stable replacement fixture/manifest
  -> retarget guard and prove old symbol excluded
  -> focused gate green
  -> delete one bounded module/registration in a buildable commit
```

Deletion follows the proof dependency DAG (independent drain/session proofs,
then canonical leaf-to-root, then raw public leaf-to-root). There are four
test-only edges into `raw_root_finalization_p0` from raw postprocess,
publication, publication-adapter, and external-commit rows; migrate the
shared finalization evidence before those dependents. Do not append moved
tests to near-limit live owners (`raw_root_decl_access.rs` 767 lines,
`raw_root_eligibility.rs` 770, `source_bound_package.rs` 759,
`raw_root_source_facts.rs` 711); use dedicated contract-test modules instead.
Loop candidate abort and resolved DirectAccum hardening remain a separate
final lane after Loop production cutover. No `_p0` batch deletion is
authorized here.

### 2026-09-05 proof-DAG recheck

The remaining compiler-scoped `_p0` shells were rechecked at HEAD
`1a081dc17f`: no Promote/Delete candidate exists. Each remaining shell has a
live dependent, guard/manifest edge, missing equal-or-stronger owner-local
successor, near-limit owner, or the parked `raw_public_cutover_parity` red
baseline. Keep all 23 remaining shells `ParkedSealed`; do not create a third
pre-R7 proof-retirement row, batch-delete tests, rebaseline, or add a guard.
The next proof-DAG row requires one exact successor, inbound-zero proof, and
guard/manifest retarget before any source deletion.

## T1-D0 baseline closeout (2026-08-04)

The baseline is frozen before any deletion:

```text
compiler-scoped _p0 files: 26
whole src/mir _p0 inventory: 54 (separate, not a delete set)
compiler-scoped _p0 tests: 115
guard files with exact _p0 evidence: 20
red parked row: raw_public_cutover_parity_success_p0 (2 pass / 4 fail)
live exclusion: resolved_control_flow/source_coverage.rs
```

The first safe leaf is `src/mir/compiler/drain_policy_p0.rs` (73 lines, two
policy-only tests, no guard dependency). Its proof is a direct twin of the
production `module_invocation_policy` contract and can be moved without
changing any route, source, Builder, CFG, SSA, PHI, or publication behavior.
The four raw-root finalization dependents and all Loop-specific proof rows stay
parked until their evidence owners are separately closed.

## T1-S0 execution brief — `drain_policy_p0`

Change: move the two policy SSOT tests into the existing neutral
`module_invocation_policy` test owner, remove the test-only compiler module
registration and file, and keep the test names/coverage equivalent.

Contract: test evidence only; no production API, route policy, Recipe,
Builder/CFG/SSA/PHI, candidate, or JSON-v0 behavior may change.

Done: the policy tests run from their live owner, `drain_policy_p0` has zero
references, `cargo test --lib module_invocation_policy` and `cargo check --lib`
are green, the in-place/current-pointer guards remain green, and all touched
files stay below 800 lines.

Stop: if the live owner needs production imports, a new public facade, or any
semantic change to policy behavior, return to design and do not delete the
proof module.

### T1-S0 closeout (2026-08-04)

The two policy tests now live beside `module_invocation_policy` in
`module_invocation_policy_tests.rs`; the compiler-only registration and
`drain_policy_p0.rs` were removed. The replacement test owner preserves both
assertions and has no production caller or new guard. Focused tests, library
check, the reusable in-place guard, pointer guard, zero source references, and
the 800-line budget are green in commit `32f457e77e`.

### `source_coverage.rs` is live

`src/mir/resolved_control_flow/source_coverage.rs` is not dead. `if_control.rs`
uses its coverage types and verifier in the production canonical preflight path;
the dedicated tests cover its rejection and ownership branches. Any wording
claiming “production consumer zero” must be narrowed to “no direct lowering or
analyzer consumer”; the file must remain.

### Stale `dead_code` masks

The three resolved modules contain real production owners mixed with unused
accessors, fields, and staged schema/re-exports:

```text
resolved_control_flow  = live completion/If control + a small accessor/re-export tail
resolved_region_flow   = live flow/port analysis + unused accessor/re-export tail
resolved_semantics     = live resolver/catalog/forest + staged SA0/SA1 surface
```

Do not remove all module-level allows in one change. First make a caller/lint
baseline; then narrow only stale imports/re-exports, followed by one accessor
group per behavior-neutral series. `resolved_semantics` requires a separate
submodule ownership ledger before any allow relocation.

## Ordered work packages

## Worker-verified execution order

The worker census confirms that the headline deletion list is a cleanup
program, not a single delete commit. The following order is now the task
board order:

```text
T1-D0 proof/mask baseline
  -> T1-S0 one proof module at a time
  -> T1-S1 narrow resolved-module masks
  -> T2-S0 route-neutral recipe bundle dedup
  -> T2-S1 trivial policy-matrix dedup
  -> T3-S0 test-facade/callable-result/naming lanes
  -> T4-R0 JSON-v0 bridge caller-zero retirement
```

`T1-D0` is the only prerequisite for deletion. `T2` and `T3` may be
parallelized after the baseline is recorded, but must not change route policy,
Recipe semantics, or PHI/SSA ownership. `T4` remains an independent
caller-zero lane because the bridge has its own Program-JSON compatibility
contract and direct PHI bypasses.

The worker inventory fixes four audit boundaries:

- The compiler-scoped `_p0` set is 26 files/115 tests, not 28; the broader
  54-file `src/mir` inventory must not be silently folded into this card.
  Every row is test-only, but its tests and guards are evidence; migrate and
  retire leaf-to-root, never batch-delete.
- `source_coverage.rs` is a live production owner used by `if_control.rs`;
  it is excluded from the delete set. Only its “no direct lowering consumer”
  wording may be corrected.
- `resolved_control_flow` and `resolved_region_flow` can narrow stale masks
  after caller/lint baselines. `resolved_semantics` has staged live schema and
  needs its own ownership ledger before any module-level allow is removed.

The same audit also records the non-mechanical boundaries: `_for_test`
facades that forge brands or mutate Builder/SSA state stay owner-local, the
two `type_facts.rs` files are different domains until a naming decision is
written, and the JSON-v0 bridge is deleted only after its four caller families
are zero. These are explicit stop conditions, not implied cleanup work.

### T1-D0 — proof-module and mask census (design stop)

Freeze the 26-file compiler manifest (and separately record the 54-file
whole-`src/mir` inventory), 115-test count, 20 guard-file paths and their row
dependencies,
live-twin/proof-owner status, and the three resolved-module lint baseline.
Record `source_coverage.rs` as a live owner. Record
`raw_public_cutover_parity_success_p0` as a red baseline row requiring repair
or explicit parking. No deletion and no route/PHI changes.

### T1-S0 — proof migration and guarded `_p0` retirement

Work from leaf to root in small buildable commits. Start with independent,
guard-free rows (`drain_policy_p0`, `raw_root_body_p0`, `raw_root_drain_p0`)
only after their evidence is moved to stable owner-local contract tests. The
selected bounded row was
`MIRBUILDER-CLEANUP-T1-S0-RAW-ROOT-BODY-P0`.

T1-S0 is now landed at `f5b268e741`: the two existing proofs remain under
their owner-local modules, the old shell and registration are gone, and the
parent/current full-lib observation is unchanged at `7311/238/29` against the
immutable accepted receipt `7411/138/29`. This known baseline drift is not
reclassified by the cleanup row.

The next bounded shell row is
`MIRBUILDER-CLEANUP-T1-S0-RAW-ROOT-DRAIN-P0`: move the three existing drain
proofs into `raw_root_finalization_p0`, then delete only the old drain shell,
registration, and inventory paths.

The drain shell row landed at `ba9c8a1d4b`: all three owner-local drain
successors pass exactly, the old shell/registration are absent, and the
immutable accepted full-lib receipt is not rebaselined.

Defer the four finalization dependents until the shared finalization evidence
is migrated. Keep `raw_public_cutover_parity_success_p0` parked while its
2/6 baseline is red. For each row, retarget every guard, run the focused test
and guard, then delete only the now-redundant module registration/file.
Acceptance is caller-zero, guard-zero, twin/proof coverage, row gate green,
`cargo check --lib`, and pointer guard. Keep source coverage and Loop-specific
p0 proofs until their independent lanes close.

### T1-S1 — narrow stale-mask cleanup

After the relevant `_p0` rows are retired, remove stale re-exports/imports in
`resolved_control_flow` and `resolved_region_flow`, then retire accessor groups
only with caller-zero guards. Treat `resolved_semantics` as its own staged API
series; never use a global `force-warn` result as permission to delete schema.

#### Selected bounded row — `MIRBUILDER-CLEANUP-T1-S1-RRF-COVERAGE-REEXPORT-RETIRE-R0`

This row landed at `7ba0bf6a31`. Its implementation permission was limited to
the bounded source edit below; no semantic or production Call work was
implied.

```text
Decision:
  Remove only the four stale coverage re-exports from
  src/mir/resolved_region_flow/mod.rs.

Source authority + canonical issuer:
  Internal coverage products remain owned and issued by coverage.rs,
  analyzer.rs, if_flow.rs, and verifier.rs. The mod.rs re-export is not an
  authority and has no external callers.

Non-authority:
  module-level allow attributes, warning counts, test counts, broad
  dead-code scans, resolved_control_flow, resolved_semantics, and any
  Recipe/route/PHI/SSA/backend result.

Fail-fast boundary:
  Keep super::coverage and all eight manifest-listed internal users. Remove
  only FunctionFlowCoverageDraftV1, IfFlowCoverageDraftV1,
  VerifiedFunctionFlowCoverageV1, and VerifiedIfFlowCoverageV1 from the
  root re-export; any external caller or guard drift aborts the row.

Smallest next slice:
  One source edit in mod.rs, followed by the existing
  resolved_region_flow_r0_seam_guard.sh, an exact absence check for the
  four root re-exports, cargo check --lib, pointer guard, and diff check.

Non-claims:
  No coverage definition change, test move, semantic change, production
  switch, new receipt, new guard, resolved_semantics cleanup, or broad
  dead-code retirement.
```

Acceptance was met: the four root re-exports are caller-zero, internal
coverage ownership is unchanged, the existing resolved-region seam guard,
active-surface guard, pointer guard, and diff check are green, and all touched
source files remain below the 760-line trigger. The stale unrelated authority
guard was not expanded. A new external caller or any semantic/Recipe diff is
`NoSafeSlice`; do not open another D0 to force this row.

#### Next bounded row — `MIRBUILDER-CLEANUP-T1-S1-RCF-IFCONTROL-LOCATED-REEXPORT-RETIRE-R0`

```text
Decision:
  Remove only the stale VerifiedLocatedIfControlV1 re-export from
  src/mir/resolved_control_flow/if_control/mod.rs.

Source authority + canonical issuer:
  if_control/product.rs owns the product; analyzer.rs and use_ledger.rs
  already use super::product directly. The facade re-export is not an
  authority and has zero external callers.

Non-authority:
  allow attributes, warning/test counts, docs names, Builder/semantic
  routes, product fields, and accessor implementation.

Fail-fast boundary:
  Keep the private product definition and direct internal imports. Delete
  only the one facade line; any external caller or guard drift aborts.

Smallest next slice:
  One source edit in if_control/mod.rs, then the existing
  resolved_if_control_structure_r0_guard.sh, cargo check --profile quick
  --lib, pointer/active guards, and diff check.

Non-claims:
  No If semantics, production switch, test move, new receipt/guard,
  resolved_semantics cleanup, Call/backend/VM change, or broad mask cleanup.
```

The row landed at `4f3c238367`. Acceptance was met: the facade symbol is
caller-zero, product ownership is unchanged, all touched sources remain below
the 760-line trigger, and the existing structure, active-surface, pointer,
quick-check, exact-absence, and diff guards are green. The stale unrelated
authority guard was not expanded. An external caller, required guard
expansion, or semantic diff is `NoSafeSlice`; do not reopen this row to force
broader cleanup.

#### Next bounded row — `MIRBUILDER-CLEANUP-T1-S1-RCF-IFCONTROL-COVERAGE-USE-REEXPORT-RETIRE-R0`

```text
Decision:
  Remove only the caller-zero IfControlCoverageUseV1 facade re-export from
  src/mir/resolved_control_flow/if_control/mod.rs.

Source authority + canonical issuer:
  if_control/use_ledger.rs owns and issues the coverage-use product;
  if_control/product.rs imports it directly. The facade re-export is not an
  authority and has no external Rust caller.

Non-authority:
  coverage ledger fields, If semantics, Builder/SSA/PHI, allow attributes,
  warning/test counts, docs names, and all backend/Call routes.

Fail-fast boundary:
  Keep use_ledger.rs, product.rs, and existing tests unchanged. Delete only
  the one facade line; any external caller or guard drift aborts.

Smallest next slice:
  One source edit in if_control/mod.rs, then the existing
  resolved_if_control_structure_r0_guard.sh, cargo check --profile quick
  --lib, pointer/active guards, and diff check.

Non-claims:
  No If semantics, production switch, test move, new receipt/guard,
  resolved_semantics cleanup, Call/backend/VM change, or broad dead-code
  retirement.
```

The row landed at `77394b1c8b`. Acceptance was met: the facade symbol is
caller-zero, use_ledger/product ownership is unchanged, all touched sources
remain below the 760-line trigger, and the existing structure, active-surface,
pointer, quick-check, exact-absence, and diff guards are green. An external
caller, required guard expansion, or semantic diff is `NoSafeSlice`; do not
reopen this row to force broader cleanup.

#### Landed row — `MIRBUILDER-CLEANUP-T1-S1-RCF-IFCONTROL-ERROR-REEXPORT-RETIRE-R0`

```text
Decision:
  Remove only the caller-zero ResolvedFunctionIfControlContractErrorV1
  facade re-export from if_control/mod.rs.

Source authority + canonical issuer:
  if_control/analyzer.rs owns the error type and verifier return path.
  The facade re-export is not an authority and has no external Rust caller.

Non-authority:
  analyzer implementation, verifier behavior, allow attributes,
  warning/test counts, docs names, Builder/semantic routes, and all
  product/use-ledger fields.

Fail-fast boundary:
  Keep the private analyzer definition and direct internal return types.
  Delete only the one facade line; any external caller or guard drift aborts.

Smallest next slice:
  One source edit in if_control/mod.rs, then the existing
  resolved_if_control_structure_r0_guard.sh, exact absence check,
  cargo check --profile quick --lib, pointer/active guards, and diff check.

Non-claims:
  No If semantics, production switch, test move/deletion, new receipt/guard,
  resolved_region_flow/resolved_semantics cleanup, Call/backend/VM change,
  baseline refresh, fallback, retry, or broad facade cleanup.
```

The finite census is `if_control/mod.rs` error facade re-export -> repository
Rust references. It includes the single facade symbol and its analyzer owner;
it excludes the analyzer definition/returns, tests, stale historical guards,
and all semantic/Call routes. The worker audit found only the definition,
five analyzer-internal return uses, and the facade line, so the external
facade caller count is zero. The row is selected only after the pointer
change; no semantic receipt or new guard is permitted.

The row landed at `f4b0e5b667`. Acceptance was met: the facade re-export is
absent, analyzer.rs remains the sole definition/return owner, quick-lib check,
the existing If-control structure guard, pointer guard, active-surface guard,
exact-absence check, and diff check passed, and all touched source remains
below the 760-line trigger. No semantic or production behavior changed.

### T2-D0/S0 — route-neutral Recipe carrier dedup

The 11 route-specific `XRecipe { arena, root }` structs
(`AccumConstLoop`, `ArrayJoin`, `BoolPredicateScan`, `CharMap`, `IfPhiJoin`,
`LoopBreak`, `LoopContinueOnly`, `LoopSimpleWhile`, `LoopTrueEarlyExit`,
`ScanWithInit`, `SplitScan`) are structurally identical. Introduce one
`BuiltRecipeTree` (name provisional) with aliases, then migrate in at most
five refactor commits and delete the aliases. This is shape dedup only: the
builders still own route-specific Facts/AST reconstruction and contract
policy, and portable `LoopRecipeArtifactV1` remains a separate authority.
Guard old type names at zero and the new bundle at one shared definition.

T2-S0 series receipt (2026-08-11): `11b63d67db` introduced the single
builder-local `BuiltRecipeTree` definition and `ca61a0fd06` migrated all
builders, composers, and matcher consumers to it while deleting the eleven
compatibility aliases. The two commits are behavior-neutral: route-specific
Facts/AST reconstruction and contract policy remain in their existing owners,
and the portable Recipe artifact remains separate. The dedicated carrier
guard and focused RecipeTree tests are green. No portable Recipe, route,
JoinSig, physicalizer, fixture, fallback, or retry change was introduced.

### T2-D1/S1 — trivial canonical policy-matrix consolidation

The four `analyze_trivial_canonical_*` wrappers were policy-matrix delegators,
not strict byte-identical functions. The accepted cleanup introduced the
neutral `TrivialCanonicalAnalysisModeV1` (`ordinary/main × closed/finite-direct-call`),
migrated capability callers and tests to one analyzer entry, and removed the
four wrapper symbols. `main` role data remains explicit in the mode, and the
mode lives in the dedicated `analyzer_mode.rs` module so the analyzer stays
below the source budget.

T2-S1 closed fast row (2026-08-20): `ce1543e15e` consolidated the policy
modes and updated the dedicated
`tools/checks/trivial_canonical_analyzer_mode_guard.sh`. The four old entry
definitions/callers are zero, one mode entry owns the quadrants, focused
analyzer tests and `cargo check --lib` passed, and route/Recipe/SSA/PHI
behavior remained unchanged. The older design-stop wording is historical;
do not reopen this already-landed BoxShape row. Its detailed evidence remains
in `mirbuilder-cleanup-t2-s1-analyzer-mode-i0.md` and Git history.

注記(CD-1): `tools/checks/trivial_canonical_analyzer_mode_guard.sh`(`e75dffb406`) は退役済み。

#### Selected bounded row — `MIRBUILDER-CLEANUP-T3-S0-CANONICAL-SESSION-LIFECYCLE-OBSERVER-RETIRE-R0`

```text
Decision:
  Remove only CanonicalSsaFunctionSessionV2::lifecycle_state_for_test from
  the canonical session residence_lifecycle child; it is a caller-zero test
  observer and does not issue or consume semantic meaning.

Source authority + canonical issuer:
  residence_lifecycle.rs production Enter/Finish methods and the existing
  PinnedTextResidenceLifecycleStateV1 owner remain authoritative. The helper
  is not an issuer; no lifecycle product or state transition changes.

Non-authority:
  helper name, warning/test counts, broad dead-code scans, lifecycle state
  fields, MIR/backend behavior, Call routes, and historical guard wording.

Fail-fast boundary:
  The exact helper has one definition and zero repository callers. Keep the
  state type and Enter/Finish implementation unchanged; any caller or owner
  drift aborts before deletion.

Smallest next slice:
  Delete only the helper body from residence_lifecycle.rs, then reuse
  common_v2_s6c_structure_guard.sh plus pointer, active-surface, quick-check,
  exact-absence, and diff checks.

Non-claims:
  No lifecycle semantic change, test addition/move, receipt/guard creation,
  Call/backend/VM change, fallback/retry, or broad T3 facade census.
```

The row was selected by `CURRENT_STATE` in `fast` and landed at
`3f08d05ceb`. Its permission was bounded to this one `#[cfg(test)]` observer
deletion and existing checks. Acceptance was definition/caller zero,
unchanged residence ownership, all touched sources below the 760-line
trigger, and green existing structure/pointer guards. The common-v2 guard had
one stale path reference to the moved signature-loan owner; the row repaired
that path only, without changing guard logic or adding a guard. An external
caller, required guard expansion, or semantic diff remains `NoSafeSlice` for
this cleanup candidate.

### T3-D0..S3 — test facade and naming cleanup

First manifest every `_for_test` facade with cfg scope, owner, mutation class,
all callers, and candidate reachability. The broad inventory is 91 definition
mentions (the current regex census is 84 definitions/78 unique) and roughly
340 `MirBuilder` test-API call sites, not 91 deletions. `builder_test_api` is
already registered under `#[cfg(test)]`; do not create a redundant cfg-only
commit. Instead separate pure observers from sealed-brand forges,
Builder/SSA mutation, failure injection, reset, and lifecycle helpers, then
move/delete only confirmed USE=0 helpers in small buildable steps.
Move pure fixtures/observers into owner-local `#[cfg(test)] test_support`;
keep sealed-brand forges, failure injection, Builder/SSA mutation, reset, and
private lifecycle helpers owner-local. Normalize mixed re-exports only after
the owner boundary is guarded. Do not move PHI/SSA helpers in this lane.

#### Landed row — `MIRBUILDER-CLEANUP-T3-S0-LEXICAL-PUSH-TEST-FACADE-RETIRE-R0`

```text
Decision:
  Remove only the unused #[cfg(test)] push_lexical_scope_for_test wrapper
  from vars/lexical_scope.rs.

Source authority + canonical issuer:
  MirBuilder::push_lexical_scope and scope_ctx own lexical-scope meaning.
  The test wrapper is not an issuer; pop_lexical_scope_for_test remains in
  use by owner-local tests and test_guard.

Non-authority:
  wrapper name, warning/test counts, broad _for_test census, production
  lexical scope, binding state, test_guard ownership, and Call/backend/VM.

Fail-fast boundary:
  The exact wrapper must have one definition and zero repository callers.
  Preserve push_lexical_scope, pop_lexical_scope_for_test, and all tests;
  any caller or owner drift aborts before deletion.

Smallest next slice:
  Delete only the four-line wrapper, then reuse
  resolved_region_flow_r0_seam_guard.sh plus exact absence, quick-lib check,
  pointer/active guards, and diff check.

Non-claims:
  No lexical-scope semantics, test move/deletion, new receipt/guard,
  Call/backend/VM change, T5 cleanup, fallback, retry, or broad T3 census.
```

Finite census: `lexical_scope.rs::push_lexical_scope_for_test` definition ->
tracked Rust/docs references. The worker audit found one definition and zero
callers; `push_lexical_scope`, `pop_lexical_scope_for_test`, and `test_guard`
are explicitly outside the delete-set.

The row landed at `dfaa8c44ac`. Acceptance was met: the wrapper is absent,
production push/pop ownership and test_guard remain intact, quick-lib check,
existing resolved-region, pointer, active-surface, exact-absence, and diff
checks passed, and the touched source remains below the 760-line trigger. No
semantic or production behavior changed.

Callable-result exports get a separate C0→C1→C2 series: split direct
submodule/test-only imports first, then narrow the nine allows, and remove root
exports only after caller-zero proof. The census must distinguish the live Raw
emission path from `located_loop`, `emission_port`, and
`source_instance_result_contract`, whose direct execution callers are currently
zero or test-only despite production-module compilation. `has_scope_box_lineage`
remains a route-specific aggregation over a shared site primitive; do not
replace it with a global body-wide boolean. The two `type_facts.rs` files are
distinct domains; naming audit precedes any mechanical rename.

### T4-D0..R0 — JSON-v0 bridge retirement

This is a separate phase-29ci/29cj lane, not a unification of MIR lowering.
The earlier “eight direct call lines” headline is an incomplete lower bound,
not a caller-zero census: the current audit also finds multiple Stage-1,
selfhost, runtime/plugin, backend, and diagnostic utility surfaces. Freeze
the complete inventory by four caller families:
runtime direct/env provider, Stage-1 handoff/emit, selfhost
producer/consumer/fallback, and Program JSON-v0 compatibility loader/tools.
Do not authorize deletion from the old eight-line count alone.
The current `source_to_mir_json` host-provider path is still a live source/MIR
authority, so bridge retirement first needs a direct replacement or an
explicitly quarantined compatibility owner. Count public kernel exports and
plugin dispatch, the JSON artifact loader, runtime env provider, selfhost
fallbacks, and external integration tests in caller-zero. `maybe_dump_mir` is
a separate diagnostic utility and must be moved to a neutral MIR dump owner
before it stops pinning bridge modules.
Route direct loop PHI bypasses in `json_v0_bridge/lowering/loop_.rs` and
`loop_range.rs` through LoopForm or explicitly quarantine them before bridge
deletion; do not migrate them into the active If/Loop PHI lane here. Preserve
Program-specific import-bundle/trace behavior until all tools, probes, stage1
wrappers, and compat callers are zero. Do not delete
`src/stage1/program_json_v0*` merely because a CLI flag retires. Only then
hard-delete the bridge.

### T5-D0..R8 — post-cutover debt, governance, and whole-builder convergence

This is one parked cleanup program, not four new active cards. It records the
repository-wide debt reported after the Dynamic/AOT hardening series without
making that debt a blocker for the active MirBuilder row. Promotion requires
an explicit `CURRENT_STATE.toml` retarget after its named production gate
and a fresh integration census. A newly reproduced current-change regression
may still preempt under the normal red-classification policy; a historical or
grep-only concern may not.

Local taskization snapshot on 2026-08-14:

```text
docs total                          = 125 MiB / 17,255 files
archive-shaped docs directories    = about 42 MiB total
docs-prefixed commits in last 10   = 8
unique textual NYASH_* tokens      = 557 (not yet an env-reader census)
reported full lib test baseline    = branch 6,641 pass / 139 fail
reported comparison baseline       = main 143 fail
focused completion baseline        = 107 pass / 1 ReturnValueTypeMissing fail
```

The full-lib counts are an external report until the exact command, SHA, and
result are reproduced. The smaller completion result is already classified in
`CURRENT_STATE.toml`; neither result is permission to normalize a permanent
red baseline.

Fixed order:

```text
T5-D0  BASELINE-RED-DEBT-BUDGET-D0
  -> T5-R0  BASELINE-RED-BURNDOWN-R0 (bounded owner rows)

T5-D1  DOCS-AND-ARCHIVE-FOOTPRINT-D0
  -> T5-R1  CURRENT-DOC-COMPACTION-R0

T5-D2  DEVELOPMENT-CEREMONY-COST-D0
  -> T5-R2  CEREMONY-TIER-APPLICATION-R0

T5-D3  COMPATIBILITY-SURFACE-RETIREMENT-D0
  -> T5-R3  COMPATIBILITY-CALLER-ZERO-RETIREMENT-R0

T5-D4..D8  WHOLE-BUILDER-CONVERGENCE (parked; ordered after the active cutover)
```

#### T5-D0/R0 — red-baseline debt budget and burn-down

Reproduce branch and comparison baselines with the same command and record each
failure by test, owner, first known SHA, comparison result, reachability, and
named repair/retirement row. `mir::builder` and `mir::compiler` are categories,
not owners; each red needs the smallest responsible module. From D0 onward,
new failures are zero-budget and an existing failure cannot be carried merely
as “known baseline” without a stable reproducer and disposition. R0 burns the
manifest down in bounded owner rows. The finish line is a green required suite,
not a smaller undocumented baseline. This program must not fold the current
S6C positive/negative evidence into unrelated Return-value repair.

#### T5-D1/R1 — docs and archive footprint

Inventory current pointers, active contracts, historical receipts, generated
evidence, and duplicate mirrors before moving or deleting anything. Fix one
retention policy: live restart docs stay compact; stable reference contracts
remain searchable; completed narrative moves to one archive owner or git
history; generated/reproducible evidence is regenerated rather than copied.
R1 works in bounded directory groups with link/pointer validation and a
before/after byte/file census. No semantic contract is shortened merely to hit
a byte target, and no archive deletion is authorized without an exact retained
source and restore path.

#### T5-D2/R2 — ceremony-cost consolidation

Apply the existing T0/T1/T2 policy instead of inventing another governance
layer. Durable private renames/splits/accessor narrowing with complete caller
census use T0 and the owning commit; bounded existing-owner changes use T1;
authority, accepted shape, ABI, failure owner, publication, or cutover changes
remain T2. R2 removes stale duplicate task pointers and obsolete CURRENT
mirrors, forbids a new card/guard for a one-line T0 change, and retains one
serial `current_execution_row`. Read-only worker audits may remain parallel;
implementation authority stays serial unless the durable agent policy changes.

#### T5-D3/R3 — compatibility surface census and retirement

Build one source-backed census for four distinct families: `nyash` naming and
`NYASH_*` environment readers; Python/llvmlite compatibility; legacy VM routes;
legacy facades/adapters. Text occurrences and deprecated names are not caller
evidence. Each row records production, explicit compat/oracle, test, docs, and
unreachable dispositions plus its replacement owner. Reuse the existing
llvmlite graduation/archive task for that family rather than duplicating it.
R3 retires one caller-zero family at a time only after native/Boundary coverage,
fallback/retry zero, focused replacement evidence, and a restore/archive path.
Broad `nyash -> hakorune` renaming, ABI spelling changes, and source deletion
require separate accepted authority decisions and are not implied by this row.

#### T5-D4/R4 — whole-builder convergence and operational SSOT (parked)

The 2026-08-15 whole-builder audit found a clean selected/S6C semantic spine,
but also confirmed that repository-wide migration is not complete. These rows
are taskized here so they cannot be mistaken for the current physical-header
D0 or silently reopened as a hardening tail:

```text
T5-D4  MIRBUILDER-BRANCH-INTEGRATION-CLOSEOUT-R0
  main remains the canonical integration target; the current work branch is
  an evidence/implementation branch, not a second code SSOT. Merge only after
  exact-HEAD integration evidence, pointer sync, and old-edge census.

T5-D5  MIRBUILDER-WHOLE-BUILDER-TYPED-INGRESS-D0
  replace root/ordinary source_ast()->raw AST work-plan descent with one
  source-backed typed root/program loan. Keep RawCompatibility as one explicit
  adapter boundary; no by-name classifier, AST re-expansion, or fallback.

T5-D6  MIRBUILDER-COMMON-FINISH-CONVERGENCE-D0
  converge Canonical/Legacy/SelectedDynamic finish schedules behind the
  canonical session/DraftSeal owner only after caller-zero proof. Do not merge
  schedules by spelling or create a second Return/publication writer.

T5-D7  MIRBUILDER-WARNING-SURFACE-CENSUS-R0
  A/mechanical unused import or re-export rows batch under cargo check, then
  run the reusable guard once. B/dead code owned by a named retirement stays
  with that retirement. C/live dead_code or private-interface rows require one
  semantic owner decision and the full focused ceremony. Record exact-HEAD
  diagnostics; blanket allow removal and warning-driven semantic edits remain
  forbidden.
  I0/MIRBUILDER-WARNING-BASELINE-REFRESH-I0 refreshes the current
  nyash-rust/plugins/quick lib and lib-test surfaces separately. The observed
  2026-09-12 values are lib=1793 and lib-test=523 (255 duplicates); they are
  evidence to reconcile, not a zero-warning target. Classify each diagnostic by
  lint code, file:line, owner, and production/test/compat/generated role before
  selecting one caller-zero unused-import cohort. No suppression, bulk
  #[allow] change, visibility widening, or semantic deletion is authorized.

T5-D8  MIRBUILDER-PHYSICAL-STRUCTURE-CLEANUP-D0
  after cutover, compact stale docs/mirrors/archive and split near-limit
  modules by owner. Preserve the authority graph, keep the 760-line design
  trigger/800-line hard stop, and validate links/guards before deletion.
```

### Worker-audited executable cleanup queue (2026-09-04)

The Call frontier has no eligible `Promote`, `Stop`, or `Delete`: JSON v0,
active MIR-to-JoinIR readers, and selected-C/Hako compatibility retain shared
callers or lack an exclusive delete-set. They stay family-local `ParkedSealed`.
The scheduler therefore selects the following existing T3/T5 net-negative
queue without claiming R6/R7 progress.

#### 1. `MIRBUILDER-ROUTE-SELECTION-TEST-FACADE-R0` — selected next

```text
Change:
  Delete only RecipeFirstRouteSelectionV1::selection_for_test from
  control_flow/joinir/route_entry/registry/selection.rs.
Contract:
  The cfg(test), pub(crate) helper has one definition and zero tracked callers.
  Production selection, tests, route semantics, and visibility do not change.
Done:
  Exact absence; focused registry tests and quick lib-tests check green;
  existing in-place, pointer, and active-surface guards green; src delta < 0.
Stop:
  Any caller, semantic/test-path change, visibility repair, new test, guard,
  receipt, adapter, or non-negative source delta parks this candidate.
```

#### 2. `MIRBUILDER-PLAN-CANON-FACADE-RETIRE-R0` — next after 1

Delete the private caller-zero `control_flow/plan/canon/**` forwarding shelf
(eight files, 70 lines) and its `plan/mod.rs` registration, then retarget only
the live owner references to `control_flow/generic_loop_canon/**`: the facts
comment, plan REGISTRY/README, control-flow FOLDERIZATION_MAP, canonical-owner
README, and condition-observation SSOT. Recheck the exact caller census
immediately before deletion. Any unseen Rust/tool caller, semantic change,
compatibility adapter, or visibility widening parks it. Use quick lib/lib-tests,
focused generic-loop tests, existing guards, exact old-path absence, and
`git diff --check`; add no row-specific guard or receipt.

#### 3. `MIRBUILDER-CALL-EMIT-GLOBAL-FACADE-RETIRE-R0` — M8 only

The public caller-zero `MirBuilder::emit_global_call` remains post-R7 M8 work.
Its API disposition and delete-set are owned by
`mir-root-facade-contract-ssot.md`; do not pull it into this pre-R7 T0 queue.

No obsolete guard/doc candidate currently has an equal-or-stronger proven
successor. Do not manufacture a third pre-R7 item. Each selected cleanup is one
implementation-coupled commit and must finish before the next is activated.

## Architecture-convergence queue (2026-08-20)

The external architecture review is accepted as a convergence audit, not as
permission for a broad rewrite. Most concerns already have owners: Script
cutover belongs to its owning Script cards, canonical Call belongs to
`mir-canonical-callsite-lane-ssot.md`, physical representation/ABI belongs to
`value-repr-and-abi-manifest-ssot.md`, and optimization selection belongs to
`perf-owner-first-optimization-ssot.md`. This card owns only the ordered debt
queue and retirement finish lines.

Historical read-only snapshot at `2cd880295c`:

```text
src/mir/builder.rs                                      = 815 lines
builder.rs #[allow(dead_code)] module masks             = 40
MirInstruction::Call { callee: None } source mentions = 25
current branch relative to main                       = 0 behind / 954 ahead
main...HEAD changed surface                           = 857 files
ordinary PR min-gate                                  = cargo check + ABI + semantic manifest
pointer/in-place/real-object structural gates         = not all required in min-gate
```

These are census facts, not deletion or merge permission. In particular,
`callee: None` includes tests, compatibility loaders, canonicalizer inputs,
and diagnostics; each production family must be classified before retirement.

The docs-only closeout also reran
`bash tools/checks/mirbuilder_inplace_replacement_guard.sh` at both the edited
tree and its clean parent `2cd880295c0a5de0017d0de6a0cd476541879c2d`. Both
failed identically at `selected normal lifecycle caller must be exactly one`
with the same structural census. This is a known parent-baseline failure, not
evidence produced by this documentation change and not a waiver for P4.

注記(CD-1): `tools/checks/mirbuilder_inplace_replacement_guard.sh`(`e75dffb406`) は退役済み。

### Fixed priority

```text
P0  close the Script direct-static family finish line (blocked; not current)
      selected-normal bridge
        -> canonical Script input
        -> canonical physical consumer
        -> production cutover
        -> raw/compat caller zero and old-edge retirement

P1  retire the dual Call target representation
P2  inventory metadata consumers and compress caller-zero proof surfaces
P3  converge backend physical-type input from the existing four authorities
P4  add required structural CI gates
P5  main integration closed; branch protection remains external/parked
```

No other Script call BoxCount, general optimizer pass, SIMD leaf, or metadata
family activation may bypass P0 once its canonical consumer exists. A measured owner may still reopen one
bounded perf row under the perf SSOT; this queue does not manufacture one.

### `MIRBUILDER-ROOT-TEST-TAIL-SPLIT-P0` — T5-D8 closed prerequisite

The builder test-home split is closed: `src/mir/builder.rs` is 741 lines at
the 2026-08-25 census, below the 760-line design trigger. Broader barrel/module
cleanup and semantic `dead_code` decisions remain separate parked rows; this
closed BoxShape cannot authorize either one.

The barrel row uses this finite physical state inventory:

| state | owner / meaning | pre-effect behavior | continuation | fallback |
|---|---|---|---|---|
| `LiveRegistration` | `builder.rs` module/re-export surface is still canonical | no deletion or re-export rewrite | T5-D4/T5-D7 census | never infer caller-zero from text |
| `TestTailPendingSplit` | owner-local `#[cfg(test)]` tail identified, but prerequisites are open | no production change | bounded child-module split | no broad topology rewrite |
| `CallerZeroRetireEligible` | exact owner/mask census and production cutover prove tail can move | split tests only, preserve privacy/filtering | `Retired` after focused gate | no module-mask deletion in this row |
| `CompatibilityKeep` | a compatibility/test caller still requires the surface | preserve the registration and document owner | later named retirement row | never delete by `allow(dead_code)` |
| `Retired` | child module owns the moved tests and the root is below the line budget | no old tail or duplicate owner | topology cleanup may continue separately | no reintroduction without a new owner decision |

This table is historical evidence for the closed split. It does not reopen a
barrel, module-mask, or warning-retirement row.

### `SCRIPT-DIRECT-STATIC-SEMANTIC-PACKAGE-COSEAL-D0` — parked type cleanup

This is a later, behavior-neutral cleanup for the selected-normal direct-static
bridge. The current lowering input/state carries five parallel `Option`
products (result bundle, publication owner, Recipe, Join handoff, and required
argument proof), even though the selected lifecycle already creates them as one
coherent set. No implementation is authorized while the canonical Source-only
A observation row is active.

```text
Decision: Park a BoxShape package-co-seal; aggregate the five existing sealed
  products without issuing new semantic meaning or changing the selected route.
Source authority + canonical issuer: the existing five verified products and
  their selected lifecycle are the only authorities; one new package constructor
  may co-seal them, but may not re-resolve AST, names, ValueIds, or MirTypes.
Non-authority: parallel Option presence, attach order, tuple shape, Builder/
  comp_ctx, the canonical A issuer, compatibility/raw routes, and finalization.
Fail-fast boundary: before Builder/body effects, require one complete package;
  partial, foreign, duplicate, or contradictory products reject with no retry.
Smallest next slice: after Script production cutover, add a focused package
  owner with `NotApplicable | Absent | Incomplete | Complete(package) |
  IntegrityInvalid | Consumed | Discarded` at the lowering boundary and
  remove the five partial attach path only in that same behavior-neutral row.
Non-claims: no A/source admission, Recipe/Join meaning change, physical Call,
  publication policy, raw retirement, compatibility repair, or performance.
```

The finite package state inventory is:

| state | owner / meaning | pre-effect behavior | continuation | fallback |
|---|---|---|---|---|
| `NotApplicable` | lane admission says this selected family is not present | no package lookup | existing non-direct-static owner | never fabricate `Absent` |
| `Absent` | selected lifecycle completed a clean zero-row direct-static observation | no package lookup/effect | existing non-direct-static owner | never treat incomplete inputs as absence |
| `Incomplete` | selected lifecycle has not co-sealed all five products | stop before lowering | remain in lifecycle or design stop | never enter Builder with partial `Option`s |
| `Complete(package)` | one lifecycle co-seal owns all five exact products | move the package once | selected lowering consumer | no re-pair/retry |
| `IntegrityInvalid` | a product is foreign, duplicate, stale, or contradictory | reject before effects | discard candidate/session | no repair/default/empty package |
| `Consumed` | future lowering session owns the moved package | reject a second take | completion or candidate discard | no reinsertion/rollback |
| `Discarded` | candidate/session failed after package ownership began | no further effect or publication | terminal cleanup | no reinsertion/retry |

`Incomplete` is the deliberate neither-selected-nor-rejected state. The
future row must prove that `Complete` cannot be constructed from five unrelated
`Some` values, that `Absent` is a complete zero-row result rather than a
missing product, and that `NotApplicable` is not the same as either one.
This card is `CleanupParked` rather than an active blocker; the current pointer
must not retarget to it until the selected-normal production edge is explicitly
reopened.

### `ROUTING-CLASSIFICATION-COMPLETENESS-GUARD-P2` — parked guard expansion

The landed P1 guard checks the active card's first finite table. A later
tooling-only P2 should extend that proof to every phase table and transition
without scanning compiler semantics or issuing a state. It is parked because
the current A observation row is still the active design stop.

```text
Decision: extend the existing classification guard to prove phase-qualified
  state and transition coverage; do not add a second compiler classifier.
Source authority + canonical issuer: CURRENT_STATE.latest_card_path selects
  the card; the card author owns vocabulary/issuer prose; the guard only
  verifies the finite inventory and transition references.
Non-authority: compiler enums, historical cards, token presence, empty/default
  rows, and guard success cannot issue a route or semantic package.
Fail-fast boundary: before guard success; missing phase/state/transition,
  bare `Transported`/`CanonicalSourceBacked`, or A reissuance of upstream
  states fails the guard with zero compiler effects.
Smallest next slice: one focused guard/tooling row plus temporary-card
  positive/negative fixtures, after the active source-observation D0 closes.
Non-claims: no parser/source, A, Recipe/Join, physical, fallback, production,
  ABI/backend, or performance change.
```

The P2 state inventory is:

| state | owner / meaning | pre-effect behavior | continuation | fallback |
|---|---|---|---|---|
| `CardSelected` | current pointer resolves one active card | read only | parse phase tables | never scan history |
| `PhaseInventoryComplete` | every phase table has a finite header and data row | no compiler effect | inspect transitions | no first-table-only success |
| `TransitionInventoryComplete` | every listed state has a phase-qualified edge | no compiler effect | alias/reissue checks | no wildcard/None acceptance |
| `UnqualifiedAliasRejected` | bare `Transported`/`CanonicalSourceBacked` or upstream reissue found | fail before success | diagnostic terminal | no normalization/default |
| `GuardFailure` | missing/duplicate/foreign state or edge | fail before success | tooling terminal | no compiler fallback |
| `GuardPass` | complete card-only proof | report review evidence | active card continues | never claim semantic/production success |

This is a reusable guard follow-up, not permission to widen the current
source-A observation or to treat a local guard pass as an implementation gate.

### `SCRIPT-STATIC-PRODUCTION-CONVERGENCE-R0` — P0 family finish line

The selected-normal bridge and detached canonical physical input are
intermediate evidence, not production closure. The canonical physical consumer
has production caller zero, so this finish line is blocked and not current.
It closes only after a named consumer, one production cutover, raw/compat
caller-zero retirement, one physical owner, and fallback/retry/reselection
zero. Another receipt or candidate-only green is not replacement progress.

### `MIR-CALL-LEGACY-TARGET-RETIREMENT-D0/R0` — P1

Extend the existing canonical-callsite SSOT rather than creating another Call
authority. D0 classifies every remaining `callee: None` producer and consumer
as canonicalizer input, explicit compatibility, test, diagnostic, or
unreachable. First guard the selected native/canonical corridor at
`callee.is_some() == 100%`; then choose exactly one end state for core MIR:

```text
canonical Call { dst, callee: Callee, args, effects }
or
an explicitly quarantined LegacyCall input outside canonical MIR
```

R0 removes `func`/`Option<Callee>` only after loader, optimizer, interpreter,
backend, printer/JSON, fixture, and reference callers are migrated together.
No sentinel/default Callee and no backend fallback are permitted.

### `MIR-METADATA-CONSUMER-MANIFEST-I0` — P2 census owner

Add one observation-only, machine-readable inventory of `FunctionMetadata`
families. Each row records family, producer owner/count, production consumer
owner/count, backend consumer owner/count, exact observed revision, and
`retire_when`. The tool reports but does not infer semantic authority or
activate a backend. Missing/duplicate family rows and a field present in code
but absent from the inventory reject. Long-lived producer-only rows become
explicit retirement debt; they do not become speed keepers.

### `MIRBUILDER-PROOF-SURFACE-COMPRESSION-R0` — P2 retirement

After the owning production cutover, classify each temporary receipt/module as
durable authority boundary, transaction-internal state, test canary, or dead
migration shell. Preserve dedicated types at source-authority transfer,
physical-effect start, commit/publication eligibility, publication transfer,
and lifecycle close. Fold validation-only stages into their transaction and
retire canaries only after named consumer/guard migration and caller-zero.
This is a bounded owner-by-owner series, never a bulk `allow(dead_code)` purge.

### `MIR-PHYSICAL-TYPE-INPUT-D0` — P3

Use the existing value-representation/ABI SSOT to define one backend input
that consumes semantic type, physical representation, ABI passing class, and
storage layout without re-inference. Start with one already-exact scalar
corridor. Do not widen `MirType`, add a general layout system, or change an ABI
in this row; unsupported combinations reject before backend effects.

### `MIRBUILDER-PR-STRUCTURAL-GATES-I0` — P4

Promote deterministic, bounded checks into the ordinary pull-request gate in
two steps. First require current-state pointer integrity, the reusable
in-place-replacement guard, and a canonical-Call/fallback structural census.
Then separately qualify one real LLVM object smoke with pinned dependencies
and a stable time budget before making it required. Performance ratios remain
outside per-PR CI; helper/indirect/allocation/RC/fallback/legacy-Call counts may
be required only when their owning corridor supplies a stable manifest.

### `MIRBUILDER-MAIN-INTEGRATION-R0` — P5

T5-D4/main integration is closed at merge commit `aafda19d86`; do not open a
second integration task. Branch protection remains an external parked action
requiring explicit GitHub authorization and named stable checks. Documentation
cannot claim that external mutation complete.

## Chronic measurement and retirement hygiene queue (docs-only, parked)

`CHRONIC-MEASUREMENT-REFRESH-D0` is the single refresh gate for four observations;
the two hygiene rows below are separate parked owners, not a production cleanup lane. Evidence is HEAD
`3a894650901547abd3848de4efc6e4bf72601371`; counts are upper bounds until
ownership/cfg is classified. No code, allow removal, parser/bridge behavior, or
fallback change is authorized during the D1B design stop; do not copy these
bullets into `CURRENT_STATE.toml` or create one card per file.

Required order: `PANIC-SURFACE-CENSUS-D0` and `DEAD-CODE-REMEASURE-D0` first;
pin one expectation TSV only after they are reproducible (334 is observation,
not a production baseline). Retirement hygiene
(`RETIREMENT-SENTINEL-NON-GROWTH-D0`) and ledger execution
(`LEDGER-EXECUTION-INDEX-D0`) stay parked until owners/evidence are registered.
The future evidence artifact is one refreshed TSV owned by this queue; do not use stale R1
card `f659d3f941` or its panic partition. It is measurement output, not a semantic receipt
or implementation gate.

- `PANIC-SURFACE-CENSUS-D0` — finite boundary is `src/mir/builder.rs` plus
  `src/mir/builder/**/*.rs`, from roots to each panic/unwrap/expect/todo owner.
  Observation is 358/2798/2976/0 and exact `#[allow(dead_code)]` is 95;
  fixture/generated/compat/debug/nonselected paths are separate states, and the
  disagreeing 251+84+24 partition is not a production claim.
- `DEAD-CODE-REMEASURE-D0` — finite boundary is crate/module registration
  (`src/lib.rs`, MIR roots, included `module_registry.in.rs`) through each
  allowance to its caller/consumer or retirement owner. Current exact
  observation is 334 lines/111 files (compound-inclusive 351/126; `src/mir`
  266; selected Builder 95; registry 79). A production-live count is not
  established; stale 210/239 baselines cannot authorize deletion.
- `EXTERN-NAME-PARSE-SINGLE-OWNER-D0` — finite boundary is explicit extern
  source/legacy ingress and JSON-v0 `externcall`/program-call input through
  canonical `(iface, method)` / `Callee::Extern` issuance, MIR Call, and the
  provider/unknown terminal. The four raw dot parse/split sites and three
  arity/name-normalization families must distinguish the source parser
  candidate (`extern_calls.rs::split_explicit_extern_name`), compatibility
  readers, route normalizers, and trace observers; no single owner exists yet.
- `STRING-PLUS-BRIDGE-OWNER-D0` — use five finite families rather than one
  broad rewrite: C1 RequiredArgumentProof consumption, C2 ClaimCompletion
  transport, C3 ArgumentDescent, C4 constructor demand issue/validate, and C5
  constructor loan consume/complete. C1/C4/C5 are bounded candidates; C2
  needs a transport-owner split and C3 a producer/partial-effect census.
  Existing String variants remain explicit boundaries; typed errors must not be
  silently stringified.
- `RETIREMENT-SENTINEL-NON-GROWTH-D0` (A④) — census production fixed `ValueId`
  writes before deletion: JoinIR tail IDs `99991/99992` and Rust VM singleton
  IDs `999999999/999999998`; test-only fixtures wait for caller proof. The
  retirement guard proves selected `src` LOC/dead_code do not grow, then
  replaces each live sentinel with an owner-issued ID or typed terminal.
- `LEDGER-EXECUTION-INDEX-D0` (D) — one owner validates `guard_rows.toml`, the
  public check index, and every referenced path before a row is landed. Four
  missing compatibility names are currently observed:
  `k2_wide_phase296x_perf_userbox_startup_executable_ret0_bucket_nyash_kernel_runtime_build_registry_exact_top_symbol_variability_guard.sh`,
  `k2_wide_phase296x_perf_userbox_startup_executable_ret0_bucket_nyash_kernel_runtime_registry_create_default_registry_rebuild_cache_exact_top_symbol_variability_guard.sh`,
  `rust_lifecycle_mirbuilder_loop_feature_facts_parity_gate.sh`, and
  `rust_lifecycle_mirbuilder_loop_feature_facts_token_snapshot_hako_adoption_decision_guard.sh`.
  Resolve or tombstone them explicitly, register the guard in CI, and keep
  dead-link detection fail-closed; this row does not repair links implicitly.

Each child remains `ParkedSealed` behind its D0 until owner, include/exclude,
evidence path, and reopen trigger are reproducible. The TSV/guard may report
drift, but cannot activate a route or prove semantic retirement.

### Legacy guard retirement rule (parked, one bounded lane)

`GUARD-LEGACY-SURFACE-RETIRE-D0` is a cleanup policy, not a reason to preempt
the active MirBuilder row. A guard is not deletable because it is old, pilot-only,
red, or inconvenient. First classify the finite check as `Keep`, `Rehome`,
`SupersededDelete`, or `Unresolved` and record its actual invocation/profile.

Deletion is permitted only for `SupersededDelete`: the guarded source/edge is
caller-zero **or** an equal/stronger named successor owns the same invariant,
and a focused negative/positive proof plus an observable reopen trigger exists.
Delete the checker, its direct tests/imports, registry/index entry, and output
claim together in one bounded BoxShape commit. Never delete a live invariant
just to make a profile green, and never replace a missing owner with a warning.

The type-fact guard is the current example: one stale whole-writer overlay was
deleted in the landed S0; nine checks remain `Keep` and five were `Rehome`d to
current owners. Those live checks, the immutable historical fixture, and the
five anchor sweep are not legacy delete candidates. `rewrite/known`, physical
thunk, and other MirBuilder family guards remain separate design blockers until
their owner/terminal census is closed. No per-file guard cards or whole-repo
refresh is allowed.

```text
legacy guard -> finite invocation census -> fate + successor/reopen proof
             -> one bounded delete/rehome commit -> focused gate -> closeout
```

### Non-claims and stop conditions

- This queue does not change the current MirBuilder design row or authorize a
  cleanup implementation while that row is active.
- It does not turn `builder.rs` text hits into delete candidates.
- It does not treat metadata production as backend consumption.
- It does not add optimizer, SIMD, SROA, GVN, LICM, or inlining work without
  owner-first attribution.
- It does not claim C parity, canonical production, or branch protection from
  documentation alone.
- Any row that requires a new source authority, accepted source form, ABI, or
  behavior change returns to its own D0; BoxShape cleanup cannot absorb it.

## Cross-lane rules and acceptance

- This card never authorizes If/Loop production wiring or PHI owner adoption.
- Semantic PHI/SSA SSOT exists (`BindingSsaBuilderV1`/`PhiTxn` and the LoopForm
  owner), but exclusive production physicalization is not yet complete.
- Every refactor series is behavior-neutral, buildable, and below 800 lines;
  BoxCount and BoxShape changes are not mixed.
- T5 remains parked while another row is selected. Its census may be refreshed
  read-only, but implementation requires an explicit pointer
  retarget and must not become another hardening tail.
- Each deletion has a stable replacement proof, caller/guard census, focused
  gate, and explicit rollback boundary.
- `phi_input_materializer.rs` and route-local PHI repair remain outside T1–T5;
  their size/authority split is a separate behavior-neutral SSA lane.
- This cleanup card is parked behind active If D0-D1/D0-D2 implementation;
  only read-only audit/design may run until promotion at a clean boundary.
  T3/T4 must not move/delete `BindingSsaBuilderV1`, `PhiTxn`,
  `CanonicalCfgSessionV1`, Loop/JoinIR PHI writers, or change route/Recipe
  semantics; exclusive production writer retirement is a later lane.
