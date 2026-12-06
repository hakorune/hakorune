# Compiler C ABI, C LLVM backend, and runtime shims

Responsibility
- Provide a portable, minimal C ABI surface used by the LLVM line.
- Read‑only GC externs first (`hako_gc_stats`, `hako_gc_roots_snapshot`), plus memory/console/time/local-env helpers.
- selected-C compiler transport と、LLVM IR/object を生成する C backend の実装も含む。
- C ABI 自体は LLVM driver/provider の selector ではない。実際の route は
  `ny-llvmc --driver`、CAPI recipe/replay、または明示 provider が選ぶ。
- generic `hako_aot` は互換 ingress として残り、daily Boundary と同一視しない。

Inputs/Outputs
- In: Extern calls from Hakorune code compiled to LLVM; the selected
  `ny-llvmc`/CAPI route may be Boundary or an explicitly named compat lane.
- Out: Simple values (i64) or newly allocated `char*` (caller frees with `hako_mem_free`).

Contracts
- Ownership: `char*` returns are callee-owned; free via `hako_mem_free()`.
- Alignment: pointers from `hako_mem_alloc/realloc` satisfy `max_align_t`.
- Thread-safety: memory API and read-only helpers are thread-safe.
- Diagnostics: use short, stable messages (NOT_FOUND/UNSUPPORTED/VALIDATION) via TLS `hako_last_error` when applicable.
  - Missing env key: `hako_env_local_get` returns NULL and sets `NOT_FOUND`.
  - LLVM lowering emits a short warn (stderr) on missing; return handle remains `0`.

Layout
- `include/` — public headers
  - `hako_hostbridge.h` — broader C ABI surface
  - `hako_aot.h` — canonical AOT compile/link header
- `shims/hako_llvmc_*` — compiler transport and physical LLVM backend
- `shims/hako_aot_generic_ffi_compile.inc` — AOT Generic FFI transport through the versioned physical-options entry
- `shims/hako_aot_child_process.inc` — direct-harness child environment/process boundary; Windows uses an explicit environment block so unset and empty values remain distinct
- `hako_llvmc_ffi_invocation.inc` owns compile-execution selectors. `NYASH_LLVM_FAST` is sampled once per compile and consumed by the existing string lowering helpers; it is not a public ABI field.
- `shims/hako_kernel.c` — libc-backed canary; not the production Rust kernel
- `shims/hako_forward_registry_shared_impl.inc` — callback registry currently
  included by both the Rust kernel's C translation unit and the separate canary
- `hako_aot.c` — AOT compile/link helper boundary の first cutover target
  - `hako_diag_mem_shared_impl.inc` — TLS diagnostics / libc memory の shared source truth
  - `hako_aot_shared_impl.inc` — AOT compile/link の shared source truth
  - public path-owner names are `mir_json_path` / `obj_path` / `exe_path` under `hako_aot.h`

Windows direct-harness child-env verification
- Use native Git Bash and native MinGW-w64 GCC (verified with w64devkit GCC
  14.2.0), plus native Windows Python (verified with 3.11.8). Keep Git's
  `/usr/bin` ahead of w64devkit utilities; its `bash` must run these scripts.
- Run `bash tools/build_hako_llvmc_ffi.sh` then
  `bash tools/checks/llvm_hako_aot_ffi_admission_smoke.sh child-env`.
  `CC` selects the compiler executable; `PYTHON` optionally selects Python.
  Git Bash defaults to `python`, avoiding the WindowsApps `python3` alias.
- The artifact is `target/release/hako_llvmc_ffi.dll`. WSL/Linux `.so` evidence
  cannot close Windows validation. No MSVC C port or UCRT linker override is
  required for this bounded test; Rust's MSVC toolchain is independent.
- Each Windows DLL caller inherits its test environment at process birth;
  this preserves empty values without mutating independent CRT caches.
  A native C child emits null for absent and an empty string for present-empty.
  The test compares parent Win32/MSVCRT/UCRT option snapshots across the call.
  This proves serial invocation behavior, not concurrent environment mutation.

Pinned-Text carrier ingress and lowering fixture
- C reads `hako.pinned_text_residence_carrier@1` and its backend-frame contract
  from directly supplied MIR JSON. Rust has no carrier issuer. The selected C
  compiler and the fixture use the direct Residence Enter normal/trap branch
  and success-only Finish before explicit returns.
- `hako_llvmc_emit_pinned_text_residence_carrier_fixture` is a test/inspection
  helper, not a production compiler entry. It does not open the TargetMachine,
  publish an object, infer lane meaning, or select a fallback route. Missing,
  foreign, stale, duplicate, or trap Finish carrier data rejects before the
  output file is opened.

Intrinsic allocation transport
- The existing published frame supports kind8 `IntrinsicArrayNew`, with an exact
  site and required dst, plus an explicit intrinsic body tag. It reuses the
  selected Array allocation ABI. Named construction retains its legacy encoding.
- Consumer acceptance does not activate literal source producers; raw/typed/Core
  source cutover is separately gated by the construction design and source tests.

Physical definition plan
- `shims/hako_llvmc_ffi_physical_definition_plan.inc` owns planned leaf and
  same-module memberships and their entry-metadata reader. Both memberships
  may hold one symbol; actual body eligibility and emitted-state remain separate.
  Existing declaration, membership and ordered definition consumers read this
  owner. Capacity, duplicate count and partial-error behavior are unchanged.
  The reader now retains its result and borrowed overflow detail without
  invoking the compile diagnostic owner. The sole generic prescan consumer
  reports that detail before the existing generic plan error, at the same late
  stage. First-error precedence is unchanged.
  The owner unit test deliberately provides no diagnostic callback.
- Focused tests: compile/run `tests/physical_definition_plan_test.c` with yyjson;
  run `python3 lang/c-abi/tests/physical_definition_emission_test.py` after the
  selected C build. Its optional library path compares the same22 physical
  role/metadata/capacity cases with the parent. Named allocation's60 cases and
  the existing selected Dynamic provenance producer cover the adjacent emitters.
  Synthetic physical cases do not establish source-family admission.

Pure-first invocation ownership
- The public `hako_llvmc_compile_json` compatibility ABI captures its effective
  Generic profile-0 physical options through the existing versioned options
  entry, then transfers its parsed document into the private
  `HakoLlvmcInvocation`. The adapter preserves the legacy recipe/alias/replay
  admission, tool fallback, first-character opt-level behavior, and effective
  llc flags; it does not create a second semantic authority.
- The retained legacy `HAKO_CAPI_TM` probe is admitted only after the existing
  root/profile/pinned-census gates. Its selector and HAKO-first/NYASH-fallback
  opt level are copied into private invocation scalars; the emitter does not
  reread ambient environment state. Contract-bound and published-row lanes
  bypass this compatibility capture, while probe failure keeps the existing
  opt/llc fallback.
- The selected `hako_llvmc_compile_json_pure_first` entry continues to use the
  Boundary profile helper. Both entries initialize the invocation at its final
  address; do not copy it because outcomes borrows its config.
  Core borrows these products, without independent program/plan/config copies.
  Program and plan readers stay at their original positions; mutable function
  cursors remain local. No readiness or public query state is implied.
- One invocation destroy releases outcomes before the document after core return.
  Validator, pinned census, route readers and generic
  emitters borrow that document; they do not free it. The standalone file
  validator keeps its public ABI and uses the same private validator.
- Validation order, late definition-plan reading and non-document cleanup
  are preserved.
  Downstream legacy exact-seed/replay file readers and other ABI entrypoints
  are outside this parse-once boundary; selected typed rows reject those routes.

Pure-first ingress profiles
- The selected `hako_llvmc_compile_json_pure_first` entry and typed Static V2
  invocation stamp the existing invocation with a strict physical profile.
  Before the shared lowering walk, that profile rejects an instruction whose
  top-level `op` is the legacy `call` form with the named terminal
  `[freeze:contract][pure-first/legacy-op-call]`. The check reads only the
  parsed `functions[*].blocks[*].instructions[*].op` fields; it does not scan
  raw JSON text or metadata/nested values containing `call`.
- The public `hako_llvmc_compile_json` export remains the generic compatibility
  ABI and now reaches the existing invocation-owned options owner through a
  private profile-0 adapter. The external symbol, legacy compatibility
  terminal, and explicit `HAKO_CAPI_TM` probe remain retained; this is not a
  public ABI or shared-core retirement claim.
- The focused physical proof is part of
  `tests/published_rows_preartifact_test.c`. After the selected C build,
  compile/run it with the yyjson implementation. The proof covers a strict
  legacy-call rejection with no object, a structured-callee
  `Global/print` generic compatibility success with `rc == 0` and an object,
  and a nested metadata `call` string that is accepted by the strict profile.
- Build the ownership instrument with ASan, then run the seven physical cases:

```bash
cc -fsanitize=address -fno-omit-frame-pointer -g \
  -Iplugins/nyash-json-plugin/c/yyjson \
  lang/c-abi/tests/pure_document_lifetime_driver.c \
  lang/c-abi/shims/hako_aot.c lang/c-abi/shims/hako_json_v1.c \
  plugins/nyash-json-plugin/c/yyjson/yyjson.c -ldl \
  -o /tmp/hako-document-lifetime
python3 lang/c-abi/tests/pure_document_lifetime_test.py /tmp/hako-document-lifetime
```

- An optional second argument to the Python runner is an existing source-issued
  selected Dynamic JSON body, adding its eighth case. Counters require one read,
  one free per successful parse and no live document at return; ASan checks
  invalid access/double free. LeakSanitizer is disabled because unrelated LLVM
  and global allocations are outside this test. These cases prove document
  lifetime, not source admission, Map cutover or concurrent compilation.

Allocation configuration ownership
- File ingress captures `HAKO_TYPED_OBJECT_STORE`, `HAKO_ARRAY_SLOT_STORE` and
  `HAKO_TYPED_OBJECT_EXACT_SLOT_HELPER` once through the private common owner.
  The borrowed core receives runtime flags and an independent helper boolean.
  Nested Named/field/method emitters and runtime requirements use this value.
  Runtime bits remain1/2; single-thread exact helper selection is not a new bit.
- `generic_method_lowering.inc` keeps dispatch; direct Array emission and fused
  String slot stores are included at their original lexical positions from
  `generic_direct_array_emit.inc` and `generic_array_string_slot_store.inc`.
  This is physical size separation, not new semantic authority.
- Build `tests/allocation_config_capture_driver.c` with the same C dependencies
  as the document driver above (ASan optional), then run:
  `python3 lang/c-abi/tests/allocation_config_capture_test.py DRIVER`.
  Its16 physical cases cover12 input classes plus unset/unknown/nonexact values.
  After capture the driver changes ambient settings; both walkers' allocation,
  typed field get/set, Array get and generated runtime requirements must still
  follow the capture. No atomic environment snapshot or concurrency claim.

Named allocation emission
- `shims/hako_llvmc_ffi_named_allocation_select.inc` selects the existing physical
  consumer for the generic and same-module emitters. Document root, walker and array-store
  choice are explicit inputs; typed-plan reads remain lazy after builtin/alias
  precedence. Materialization, register facts and diagnostics stay in emitters.
- `typed_object_root_lookup.inc` is the shared explicit-root lookup for this
  selector and existing layout readers. First matching plan wins; there is no
  query-specific lookup or nested root capture. Compile/run
  `tests/typed_object_root_lookup_test.c` with yyjson for duplicate-plan and
  independent-document evidence. The selector test retains mocked lazy-read
  counters; actual emitter comparison remains Named60.
- Conditional selection states what an actual walker would consume. It does
  not prove execution, admission or a bypass. Retained observations are
  separate from required frame-row coverage; optimizer matchers are not copied
  into this lookup layer.
- `named_allocation_outcomes.inc` scans the owned document once and retains both
  walker conditions by function/instruction identity. Both actual emitters use
  indexed immutable lookup; neither reselects or marks frame rows used. All
  target-member instructions remain with the intrinsic consumer, before lookup.
  Invalid/unsupported outcomes and incomplete storage fail only on actual demand.
  The wrapper frees this storage before the document, including early returns.
- Compile/run `tests/named_allocation_outcomes_test.c` with yyjson for identity,
  repeated reads, target exclusion and deferred allocation failure. The ASan
  document driver also checks table destruction before document release. Its
  six injected OOM cases cover first/growth failure, schema rejection and both
  Named dispatchers. The script runs 21 cases, including six empty-V2 cases
  and two copied-Bool branches. The optional Dynamic input adds one case.
  Same-module dispatch is boolean: lookup failure returns 0.
- Private `hako_llvmc_ffi_named_query.inc` projects unique function/block/ordinal
  coordinates from the same invocation. Program observation is cached once;
  unavailable program/storage and unaddressable/unobserved sites remain distinct.
  Query neither activates typed rows nor reruns allocation selection. The retained
  compile entry uses shared V2 rows begin/finish/end. The static host owns the
  complete open/query/frame/compile/close lifetime; public V1 is retired.
- `tests/named_query_driver.c` is a temporary live subprocess bridge to the actual
  Rust `MapBodyIndex` planner. Build like the document-lifetime driver, adding
  `-finstrument-functions -fsanitize=address -fno-omit-frame-pointer -g`.
  Run `tests/named_query_test.py DRIVER [DYNAMIC_JSON]` for coordinate/error cases.
  Set `HAKO_NAMED_QUERY_TEST_DRIVER=DRIVER` and run the ignored Rust library test
  `map_literal_actual_c_query` with the quick profile and `RUST_MIN_STACK=16777216`. The driver retains its
  document across Rust planning; non-Map input compiles after its file is removed,
  while Map/planner rejection cancels. Retire this driver/protocol when public
  V2 host tests cover the connection. These are dependency witnesses, not source
  admission or Map object/executable evidence.
- Published-call activity is explicit in the existing row owner. V1 requires
  nonempty rows; private V2 allows NULL/0 without enabling legacy Global/Extern,
  exact-seed routes or failure retry. `published_rows_preartifact_test.c` covers
  empty/invalid pairs, failed same-owner activation preserving the ledger, and
  distinct-owner overlap isolation. The borrowed ledger is private state in
  `HakoLlvmcInvocation`; its owner is passed explicitly through prepass,
  emission, and residual checks. These are call-activity tests, not a complete
  V2 frame/Map consumer, and do not claim general backend/process concurrency.
- This extraction changes no language or public ABI contract. Prescan is still
  a separate observer; it does not provide allocation admission for the Map frame.
- Focused reproduction after `bash tools/build_hako_llvmc_ffi.sh`:
  `cc -Wall -Wextra lang/c-abi/tests/named_allocation_select_test.c -o /tmp/hako-named-select`
  then `/tmp/hako-named-select` and
  `python3 lang/c-abi/tests/named_allocation_emission_test.py`.
  The latter accepts an optional parent library path for the same 60 physical
  cases. It checks emitted symbols, alias execution and rejection before object;
  its machine-code/relocation digests exclude temporary object path headers.
  Whole-program layout/prepass rejection is dependency evidence, not proof that
  an unreachable emitter branch ran. No source-family or Map cutover claim.

Map literal runtime boundary

The selected static V2 value projection separates result kind from finite
physical operation selection (integer/Bool/String comparison, String concat,
integer binary and integer/Bool Not). Body opcode and operands remain the sole
instruction graph. Retained V2 compilation binds an invocation-owned
index and publishes staged output only after both ledgers finish. Both walkers
consume ExactBits, selected integer/Bool/String operations, host-backed allocation,
canonical Static/Free Call results and boxed Tag/Integer/Bool/String projections.
Integer comparison bypasses dynamic kind dispatch; Bool payload normalization
preserves existing i1 producers. String concat uses proved payloads directly.
Operation input closure checks demanded rows against the retained body. Direct
array/typed-store tokens cannot escape as host handles; boxed Make/general handle
escape and selected boxed Unit comparison remain explicit unsupported. The static host and raw/Core literal issuers now use V2. Callable generic/checked
consumer selection and natural mixed-formal acceptance remain open. Both typed Static/Free
callers share `emit_published_i64_call` for argument output and result consumption;
one invocation-owned expanded index now supplies that owner and the existing
signature owner. Demanded Formal parameters receive kind/payload and only when
needed an original i64 lane. Exact incoming calls participate in the same demand
and domain closure, including recursion and mixed caller kinds. Expanded targets
use internal linkage and bypass old numeric-leaf emission; original definition
plan membership is retained. First-match old-ABI ingress, internal/entry symbol
collisions and root Formal expansion reject before artifact publication.

Copy/NamedAlias forward both Map lanes through the shared formatter. Map-only
transfers omit the old producer; original-required transfers retain it and consume
the row after success. NamedAlias requires the retained walker outcome, never a
StringBox name exception. Missing/cyclic source rows and original-demand gaps
reject. CopyOwned remains explicit unsupported.

Phi/Select emit kind and payload lanes in the existing PHI/condition owners.
Seeded loops are supported; unresolved inputs and incompatible whole operand
domains reject (String remains distinct from other Handle). PHI overflow rejects
before truncation. Shared mapped/nonmapped i64 PHIs consume stable original
references issued by successful flags1 producers, including original-only Copy
chains. Original values/types stay unchanged; producer-side add/zext handles
boxed aliases and future Select widths without recovering originals from Map
payloads. Compatible i1 PHIs retain their existing path; pending aliases/widths
reject for mapped and nonmapped destinations. Each walker normalizes emitted
selected i1 originals after the complete PHI group; shared i64 inputs use those
fixed references, including backedges. Original i1 values remain available.
Select shares one normalized condition with both Map lanes. No normalization
enters a PHI group.

String constants keep byte length in their existing record/global/owned storage;
V2 materializes length-aware handles at the instruction and traps on zero.
Map write checks i32 status0 and traps otherwise. String/Map and boxed continuations use the existing
checked status tail/PHI owner, including nondemanded boxed sites and backedges. V1 retains its prior String projection.

For the private physical execution proof, build `tests/static_v2_execution_driver.c`
with the same whole-C/yyjson sources as the document driver and ASan. Run
`python3 lang/c-abi/tests/static_v2_execution_test.py DRIVER KERNEL_ARCHIVE`.
The suite links `static_v2_runtime_probe.c` against the current kernel for actual
readback and injects returned statuses to verify traps. Its JSON frame reader is
only a fixture, not a new production transport or source acceptance proof.
- The [v1 runtime contract](../../docs/reference/abi/nyrt_c_abi_v0.md#selected-map-literal-store-v1)
  fixes explicit value kinds, OK/InvalidContract and length-aware String input.
  Kernel exports and the bounded private value consumers are tested; the complete
  compiler/host/source cutover remains pending.
  Existing static C rows
  cannot be silently reinterpreted; formal-domain and input projection remain
  gated by the Map owner. Legacy Any Map entrypoints keep their current contract.

Lifecycle invocation ownership
- `hako_lts_open` retains the selected LLVM library, TargetMachine, TargetData,
  triple and data-layout in one private call-local session. `hako_lts_close`
  releases it and clears the owner; failed open leaves no retained resources.
  Target-session revision3 retains the revision2 prefix and adds an optional
  target-compiled object-field ABI. Revision2 never reads the tail; missing
  extension is all zero. Value/End geometry must match C and LLVM target layouts;
  opaque outcome storage retains transported size/alignment. Dynamic activation
  additionally requires the extension and complete source/End coverage.
- The selected Rust host now uses V4 and retains the target session through
  `.ll` verification, LLVM18 object generation and atomic output publication.
  V2/V3 pending exports, frame ABI and exclusive validators/tests are retired;
  V4 is the sole selected lifecycle object consumer. Physical-v2 validation,
  target/session core and runtime descriptors remain shared owners.
- V4 accepts only `hako.published-lifecycle-physical-program.v2`. The v2 parser
  replaces v1; it checks structure/SSA, then V4 checks type and cohort coverage.
  Parser success alone does not prove executable input. Receiver is explicit,
  Birth formals use kind/payload lanes, and Bool constants keep their own kind.
- Ordinary Bool lifecycle results pair `"result":"bool"` with `ordinary_bool`
  and the independent `LV4_BOOL` value kind. Native status/out-slot ABI uses i64
  storage for 0/1, preserving Bool semantics; Integer or tagged payload Return is
  rejected. A scalar Normal result creates no owned storage lease. Instance
  borrowed formals keep their receiver/domain checks. The existing nested-call
  ABI fixture verifies Bool calls/returns and rejects result/role drift. Physical
  ABI support alone grants no source or package admission.
- Indexed V4 admission and emission share one invocation-owned function/block/
  value/layout index. The earlier fixed Pair function/layout counts are removed;
  supplied Birth targets and exact object layouts select physical calls. Map,
  prepared key and detached outcome use descriptor-sized opaque regions with
  exact-origin consumption checks, including Fault joins and complete cleanup.
  Live allocation never issues source Home or NoBirth authority. Parser SSA and
  dominance checks remain separate; this is not a claim that all scans are gone.
  The Map physical test command and source-cutover limits are in
  [the shim README](shims/README.md). Indexed Unit roots remain unsupported.
- NativeArray uses the same parser/V4 consumer with an explicit ABI1 requirement,
  one root and no object profile/layout. Its finite admission validates live
  allocation identities through Copies/CFG, claim-before-append, exact primitive
  lanes, Normal-only out loads and complete release before normal/Fault terminal.
  Fault merges compare live identities; claim capability is unusable there.
  LLVM emission preserves Float bits, narrows proved Bool only at its i32 ABI,
  and disposes Unit roots before exit0. Source/Recipe still owns cleanup order.
  Rust's real OBJ/EXE callers bind the explicit runtime session and admit exact
  retained Script carrier/claim coverage; generic and unselected Stops remain.
- Native consumer reproduction: after rebuilding C and the lifecycle archive,
  run the ignored Rust test `retained_script_inputs_reach_native_c_and_reject_physical_mutations`.
  It supplies real retained Script JSON to `published_native_array_physical_test.py`;
  the V4 driver checks physical mutations while the runtime probe links actual
  production host objects and observes mutation/release/report/dispose calls.
  It covers final-result range Fault after cleanup and test-injected returned
  allocation Fault at the first/second allocation, including skipped successors.
  Injection proves generated Fault control, not recovery from fatal OOM. Physical
  mutations grant no source acceptance; keep Pair and untyped regressions.
- Birth validates all kind/payload pairs, including unused arguments. Integer
  reaches the raw i64 store; valid Bool records FieldTypeMismatch (103) at the
  existing FieldSet site and follows its Fault edge. Invalid kind/payload is
  InvalidContract. Tagged Copy preserves both lanes; HANDLE is never scalar.
- `process_result_site` remains distinct from checked-operation sites; programs
  without checked operations retain the required epilogue site (issuer ordinal0).
  Missing/duplicate checked sites and collisions still reject before artifacts.
  Out-of-range I64 returns record reason102 after Home cleanup. Runtime frame/descriptor
  revisions remain unchanged. The selected session host has source-backed
  EXE/independent OBJ acceptance; generic session-less OBJ stays rejected.
- Physical field storage uses `HAKO_LLVMC_LIFECYCLE_STORAGE_I64=1` in the
  shared header, parser and V4 admission, mirrored by Rust physical input.
  This tag does not classify source values; unknown storage tags still reject.
- Focused reproduction: build with `bash tools/build_hako_llvmc_ffi.sh`; run the
  existing physical parser preartifact C test and `published_lifecycle_v4_execution_test.py`
  with `CC='cc -fuse-ld=lld'` on the Linux development host (the Map physical
  execution test honors the same `CC` driver/flags), and the three JSON paths
  captured by the Rust physical_program_json tests
  (`/tmp/hako-issued-physical-v2.json`, and `...-bool-0.json`, `...-bool-1.json`).
- Receiver identity R0 reproduction: after rebuilding the C shim, compile
  `lang/c-abi/tests/published_lifecycle_v4_receiver_identity_test.c` against
  `target/release/libhako_llvmc_ffi.so`. The fixture first accepts the same-typed
  receiver with valid normal/fault cleanup, then mutates only `receiver_object`
  and requires the named `published-lifecycle-v4/receiver-object-mismatch`
  rejection with no artifact. This proves V4 test discrimination; it does not
  add a second identity verifier or an OBJ/EXE claim.
  The Map physical proof reuses its valid normal/fault graph, mutates only the
  layout `fields` member, and asserts the parser-owned named
  `published-lifecycle-physical-parser/abi-layout` rejection before artifact
  publication.
  The Python test links the actual lifecycle kernel; temporary LLVM mutation
  probes only test dynamic ABI rejection and grant no new source acceptance.
  `published_mir_object_tests.rs` separately links the same runtime probe against
  actual normal-source host objects. Its DISPOSE observation reports prior Home,
  reclaim and report calls, so totals alone are not mistaken for ordering proof.

Boundary ownership and queued cleanup (2026-09-06)

Source/Facts/Recipe decides meaning; MirBuilder atomically publishes MIR and
definition relations. The selected C LLVM backend chooses physical instructions,
ABI placement and object output. Generated code calls the Rust runtime through
C ABI exports; C ABI does not require an additional C wrapper at runtime.
JSON may transport already-decided operands; it is not a second source resolver.

| Boundary | Owner / responsibility |
| --- | --- |
| Compiler C ABI | `capi_transport.rs` and exported C entry: arguments, borrowing, errors |
| C LLVM backend | `shims/hako_llvmc_*`: physical lowering and LLVM output |
| Runtime C ABI | `nyash_kernel` exports: generated code's calling contract |
| Runtime implementation | Rust value, handle, array, string and OS owners |
| Compatibility | Explicit ingress and libc canary, with their own selection |

The Rust view retains Call and LegacyCallV0 readers. Typed malformed rows reject;
published Global absence now rejects at shared peek before legacy classification.
All canonical Global targets (Print/FreeFunction/StaticBoxMethod) already have
Rust-issued rows; same-module prepass/emitter and entry dispatch share that check.
Published Extern now rejects with or without a row, matching Rust host rejection. Generic
Extern remains separate. Rowless runtime Method helpers retain explicit
compatibility; Call-carried Constructor/Math has no newly admitted canonical
issuer. Map literal construction/write remains an open intrinsic cutover in the
[collection owner](../../docs/development/current/main/design/collection-literal-construction-ssot.md#map-literal-selected-construction-design).
Its canonical set lacks the legacy-only plan consumed by C; allocation alone
does not prove populated Map execution. The constructor V4
execution/retirement receipt above supersedes the old lifecycle-pending review.

Ordered tasks are owned by the current
[workstream](../../docs/development/current/main/workstreams/mirbuilder-inplace-replacement-current.md#backendruntime-feedback-and-task-order-2026-09-06).
Each selected slice must retire its own replaced production edge:

1. Close constructor source/result handoff, physical consumer and actual typed
   EXE/OBJ acceptance before starting runtime reorganization.
2. Separate canonical selection from explicit compatibility at published view /
   same-module consumer. A selected canonical site without required data stops
   before artifact; remove that site's JSON name-dispatch edge. Acceptance covers
   valid, missing, malformed, duplicate and unconsumed rows plus explicit compat.
3. Replace compile-global row pointers/count/used marks and temporary environment
   mutation with call-owned physical state/options in transport and C consumer.
   Include all compile ingress that shares those globals; prove the entry/caller
   inventory before selecting a delete-set. The inventory explicitly includes the
   two C `setenv`/restore helpers in `hako_llvmc_ffi_route.inc`, alongside Rust
   transport environment mutation. Verify overlapping calls with distinct
   rows/options, failure cleanup and environment preservation. No lock was found
   in the inspected Rust llvm_codegen owner; global serialization and actual races
   are unproven. Do not claim concurrent compilation support before this closes.

4. Unify kernel hook registration in `hako_forward_bridge.rs`. Rust dot-name
   exports currently write Rust atomics and C globals; underscore C registration
   writes only C globals, so Rust dispatch does not observe that registration.
   Preserve both export spellings and C try ABI using one Rust storage owner.
   Include future dispatch, string dispatch and both raw-accessor consumers.
   Delete kernel-only C TU/build recipe/cc dependency and double writes together;
   retain the shared C implementation for the independent canary. Audit the string
   dispatch cache before deletion so no independent responsibility is removed.
   Verify cross-entry registration/dispatch, replacement, NULL unregister,
   null-out/no-call and linked ABI symbols. Define callback lifetime and in-flight
   unregister behavior before implementation; atomic storage alone is insufficient.
5. Later, shrink kernel's dependency on root `nyash-rust` along actual config,
   Box and handle consumers. Measure build dependencies and retained symbols;
   the Cargo dependency alone does not prove compiler code is in the final EXE.

The first bounded sub-slice of Task 3 is now selected as
`MIR-CALL-LINK-DIRECT-SEAM-I0`: the two FFI link wrappers no longer need to
mutate `HAKO_AOT_USE_FFI`; they call the existing single AOT link body via one
hidden invocation-mode seam. This closes only link-route state. Compile
recipe/replay/opt-level ownership remains a separate I1 design dependency,
and public v1/v2 AOT compatibility remains retained.

Runtime inventory boundary: tracked hook declarations/definitions/direct symbol
references -> callback invocation, including kernel, canary, headers, tests and
build/guard owners. External consumers and dynamically constructed symbol names
are excluded and unknown. C try exports have no discovered direct repository
callers, which does not authorize public ABI deletion. The existing
`phase29cc_hako_forward_registry_guard.sh`, called by `dev_gate.sh`, still expects
C try calls in the Rust bridge; update that owner invariant in task 4. This is a
static contract mismatch, not an observed test failure. No build, runtime or
concurrency tests were run for this design review. Queue entries are not a closed
whole-repository census or implementation permission for an unclosed mapping.

Replay admission
- `hako_aot_compile_json` is the generic AOT entry and rejects inherited
  harness replay, the retired `HAKO_CAPI_PURE` alias, and non-`pure-first`
  recipes before FFI lookup, child spawn, or object creation. Its FFI branch
  passes the existing versioned physical-options contract with Generic profile
  0; it does not dlsym the public three-argument compile symbol.
- `hako_aot_compile_json_compat_harness` is the versioned, explicit
  compatibility/oracle keep entry. It is not a production fallback and must
  remain separately censused for the staged llvmlite G1/G2/G3 retirement.
  Its direct named-harness child receives the captured opt-level pair through a
  command-scoped environment prefix; the parent process is not mutated, while
  missing values still reach the child as `0`.

Physical compile-options admission
- `hako_llvmc_compile_json_with_options_v1` accepts Generic profile 0 for the
  AOT Generic FFI caller and Boundary profile 1 for the selected Boundary
  caller. It maps the validated profile into the existing invocation; it does
  not infer or repair MIR meaning.
- Static profile 2 remains owned by
  `hako_llvmc_static_open_v2_with_options`; Explicit Harness profile 3 is
  rejected by the physical-options contract. AOT Generic carries effective
  opt/llc tools, opt level, and llc flags in the borrowed contract, which C
  deep-copies before JSON reading or lowering.

Guards
- No Rust modules or cargo manifests under `lang/`.
- Backend code may decode transport JSON and emit LLVM. It must not reconstruct
  source targets or receiver meaning from names when published authority is missing.
- Do not turn this into a third canonical ABI. Runtime/plugin canonical ABI remains Core C ABI / TypeBox ABI v2.

Build (canary example; not the selected compiler or production Rust kernel)
```
cc -I../../include -shared -fPIC -o libhako_kernel_shim.so shims/hako_kernel.c
```

Link (LLVM canary)
- Use rpath + `-L` to locate `libhako_kernel_shim.so` at runtime.
- Example flags: `-L$ROOT/target/release -Wl,-rpath,$ROOT/target/release -lhako_kernel_shim`

APIs (Phase 20.9)
- Memory: `hako_mem_alloc/realloc/free`
- GC (read‑only): `hako_gc_stats`, `hako_gc_roots_snapshot`
- Console: `hako_console_log/warn/error` (void side‑effect; returns 0)
- Time: `hako_time_now_ms`
- Local env: `hako_env_local_get` (caller frees via `hako_mem_free`)

Notes
- Future control hooks (`hako_gc_collect/start/stop`) are defined but gated; do not silently succeed.
 - Platform CRT note: Only `hako_mem_free()` may be used to free memory obtained from any `hako_*` API to avoid CRT boundary issues (Windows msvcrt/ucrt, macOS libc).

Static V2 host verification uses `tests/static_v2_session_test.py LIBRARY`,
which runs the explicit Static V2 contract lifecycle with fake tool propagation
and skips only the legacy object portion when LLVM18 is unavailable. It also
uses the migrated Named/row/document/query proofs above, and the ignored Rust
`static_map_source_v2_direct_and_linked_objects` test. Build the quick kernel
archive for that test; existing Array source regression uses the release archive.
Both must include `nyash.box.from_i8_string_const_len_v1`. Old archives are not a
reason to downgrade String emission. The Script test owns a32MiB test thread.
The private Rust/query bridge remains for its cancellation and counter boundary;
its Map-only fixture is not an executable root-result contract.

The published lifecycle V4 borrowed parameter schema requires
`value/representation/object_view`. A null view admits the existing unconstrained
opaque domain; a uint view names one canonical class/null domain and requires its
unique layout. Incoming known objects and forwarded Copy roots must corroborate
that class; nullable spelling cannot erase a known class and still requires a
live acquired lease. For acquired results without producer-class evidence, the
callee prologue checks tag/null shape and `nyash.object.type_id_h` against the
layout's runtime type ID before body effects. Object ordinals are not runtime
type IDs. This check creates no retain, release or ownership authority.

### Borrowed stored-child ordinary receiver index

The physical V4 index lends a child HANDLE/class for an `ordinary_i64` field
read only from the published `owned_object_residences` tuple and the original
borrowed receiver (or its exact Copy root). The parent class, ordinal and known
child layout must agree; child object ID zero is valid. Existing sibling
store/release rows must corroborate the same child. This does not allocate a
lease or permit argument handoff, returned ownership or borrowed release.
Birth store/Fault-discharge markers remain independently checked. Source-issued
JSON must carry the constructor's prior-field Fault cleanup; metadata cannot
repair a missing cleanup edge. Focused acceptance is
`tests/published_lifecycle_v4_stored_child_receiver_test.py <capture-directory>`.

The indexed store path enforces the same reservation on the write side. A
scalar `field_set` or `object_field_set` never lands in a metadata-reserved
slot: an `owned_residences` (array) slot accepts only the exact `array_new`
lease for its declared tuple, and an `owned_object_residences` slot accepts
only the canonical child — class, slot, object identity plus borrowed
typed-live provenance from the original receiver or its exact Copy root.
Rejects carry the stable `published-lifecycle-v4/unsupported-cohort`
diagnostic. This grants no new scalar or foreign-object write; an
unattributed store still fails at the pre-existing residence checks.

### Birth committed owned-slot consumer

The indexed consumer borrows source-issued `owned_residences` and
`owned_object_residences`. Each successful Birth store marks its original
block ordinal in the existing lease state. Fault cleanup consumes only the
exact committed receiver/slot/child; Normal return requires the complete
inventory, and Fault return requires no remaining markers. Owned-base teardown
retains its existing behavior. Birth stores must be Invoke terminators with
explicit cleanup landings; scalar instruction stores in Birth reject before
emission because their runtime Fault cannot traverse that issued cleanup.

Reproduce with the Rust test
`birth_owned_slot_consumer_publishes_original_provider_only_graph`, then run
`tests/published_lifecycle_v4_owned_slot_consumer_test.py` and
`tests/published_lifecycle_v4_owned_slot_consumer_execution_test.py` with its
false/true source captures. The latter links the actual lifecycle archive and
injects every object/Array allocation and field store Fault, plus Faults after
successful Home consumption. The per-layout `hako_lifecycle_end_<id>` owns
reverse marked contents and outer Home together. A child Fault retains the
first diagnostic and continues remaining marks and outer reclaim; status 2
remains an unrecoverable contract violation. `object_field_release` calls this
owner once; root `home_release` stays outer-only after explicit field cleanup.
The same test globalizes that internal symbol in a test object copy to execute
recursive End directly against the source-captured layout. It checks all five
Array releases, reverse child/parent order, one consumption per object, primary
retention and suppressed order under single and multiple End Faults. Production
symbol visibility and source admission remain unchanged. This does not connect
owning object Array slots or grant Unit calls, ordinary Array-local release or
borrowed-child reads.
## Borrowed/null physical comparison

The published lifecycle `borrowed_null_compare` row accepts `eq` and `ne`
with exactly one `const_null` operand. Tagged carriers compare the kind lane;
handle carriers compare the payload with zero. I64 and Bool carriers are
non-null even when their value is zero: equality produces false and inequality
produces true. This wire contract does not issue source-language field or
formal authority. The source issuer and V4 availability/type checks remain
separate owners.

The focused physical regression builds a temporary current-source shim without
replacing the shared library:

```bash
python3 lang/c-abi/tests/published_lifecycle_v4_null_compare_scalar_test.py \
  /tmp/hako-issued-null-compare-hi.json \
  target/lifecycle-kernel/release/libnyash_lifecycle_kernel.a
```

Its JSON input comes from `null_compare_publishes_the_dedicated_physical_row`;
the test replaces the carrier at the physical boundary and covers both
predicates and operand orders. It does not authorize new source shapes.

## Receiver-free ordinary I64 borrowed formals

A published `ordinary_i64` Static function may use the existing
`borrowed_kind_payload_v1` formal with both `receiver` and `receiver_object`
explicitly null. The same pair prologue, incoming argument checks and indexed
flow verify it; no receiver is manufactured. Receiver-free nullable-result or
map-result borrowed formals remain unsupported. Missing fields, inconsistent
receiver geometry and receiver/argument/formal drift are rejected.

Reproduce the source capture with
`borrowed_static_local_original_cohort_publishes_receiver_free_and_forwarded_calls`,
then run `tests/published_lifecycle_v4_static_borrowed_local_execution_test.py`
with `/tmp/hako-issued-borrowed-static-local-cohort.json` and the lifecycle kernel
archive. It builds a private current-source shim, compiles and executes unchanged
source-issued JSON, and rejects fourteen external ABI mutations without artifacts.
This tiny program does not prove full mimalloc or MirBuilder migration completion.

An optional `integer_view: true` on a borrowed formal retains the same pair ABI
and requires a null object view and no Text view. An incoming is either tag1
with an independently checked I64 value, or the same original opaque borrowed
pair with null object view. The latter preserves its tag and checks kind1 at
the exact Call, taking the caller's MIR Fault cleanup edge on mismatch. An
already projected I64 cannot be forged as a tagged pair. The function prologue
also checks kind1 before any body effect, and the
indexed body then uses I64 through Copy/Phi. This is an entry projection, not a
mixed-domain coercion. Rust must supply the original finite-domain/use proof
before emitting the marker, and guarded forwards retain their original
per-use guard/dominance proof; C support alone grants no source permission.
The same signed entry read spells tag1 at Birth even for a generic receiving
pair. A usize write can borrow that exact projected formal/Copy while retaining
the original object class, slot and runtime sign/range checks.
The existing borrowed-ingress execution matrix covers Static/Instance Copy/Phi,
Normal/Fault cleanup and domain/producer mutations without replacing artifacts.

An ordinary borrowed actual can also spell `borrowed_carrier` when its exact
caller-owned Dynamic token is live. The emitter prepares the original pair
before the call and preserves its existing caller-owned End. A caller's
`integer_view` check still precedes callee entry. Tag 4 may point to a Text
operand of kind 1 (static), 2 (owned) or 5 (the caller's carrier token). The
kernel's checked Text reader verifies the descriptor before reading bytes.
A Dynamic carrier with an unsupported Box or Weak payload returns
`InvalidContract` before entering the callee.

### V4 Return emission owner

`hako_llvmc_ffi_lifecycle_v4_emit.inc` calls the private
`hako_llvmc_ffi_lifecycle_v4_return_emit.inc` helper once for an admitted Return.
The child keeps existing Birth/Map/ordinary/root output and Fault order; it
issues no role, source permission, or lease. Final stream errors remain with
the function emitter. Indexed Return admission is a separate existing owner.

For an `ordinary_i64` Return only, the indexed owner admits an exact borrowed
kind/payload formal or its original Copy root. Instance geometry requires the
explicit receiver/object; Static geometry requires both fields explicitly null.
The emitter checks kind 1 before storing the payload. Copy retains both lanes;
no Handle/Nullable/Map/Unit result, ownership transfer or implicit receiver is
introduced. Rust source and both final physical scans retain the exact Return
and its original dominating Compare independently of this C input check.
The existing checked-compare execution family accepts `integer-return` as its
second argument for the source-issued formal/alias captures in both finishing
modes, plus external zero/Bool/null actual probes. Those mutations test the C
input/runtime boundary and do not supply new source-language authority.

String code point counting is the frame-free ordinary row
`{"op":"string_length","dst":D,"value":Text}` in physical program v2.
It calls `nyash.string.code_point_count_v1(value,out)` without a frame or site:
status 0 writes I64; status 2 leaves out unchanged and takes the invalid exit.
It acquires, transfers and consumes no owner and has no source Fault edge.
Checked expression String keeps the V4 Invoke consumer for `string_add`,
`string_print`, `string_end`, `string_substring`, and `string_index_of` in indexed
and native cohorts. One schema owner classifies their results and operand roles.
Exact inline UTF-8 or typed owned/borrowed Text are separate from NormalInteger;
only Add's right operand and Print accept Integer. Substring takes proven I64
bounds. IndexOf returns scalar I64; Add and Substring publish the same
distinct two-word Normal result. Core operations fix CodePoint semantics, never
legacy env/byte indexing: reverse/equal slices empty, empty needle0 and miss-1. Shared emission calls the checked kernel ABI; old console/concat helpers
are excluded. Each existing per-origin state carries String acquisition rank,
so borrow liveness, reverse End and all Fault prefixes are checked without a
second resource table. Static byte globals and ABI declarations precede native
module emission. The physical runtime test owner supports `--checked-string`
with `HAKO_TEST_LIFECYCLE_ARCHIVE` selecting the actual archive. This is physical
ABI evidence only; source frame activation/final correspondence remain required.
`string_compare` carries exact `comparison` spelling (`eq/ne/lt/le/gt/ge`) and
two Text-only operands. Shared result classification retains Bool separately
from I64 through both admission/flow cohorts and Normal output loading. The
checked kernel validates descriptors/generation tokens and publishes 0/1 only
on Normal. Source admission is unchanged; the physical test owner also checks
Unicode scalar ordering, conditional Bool use, invalid wire/type combinations,
InvalidContract out preservation and original paired End on comparison Fault.


Checked owned-object Array uses the existing indexed V4 consumer only:
`array_owned_claim`, `array_owned_append`, `array_owned_get`, `array_owned_end`.
The immutable `(canonical child object, nullable)` descriptor includes the
published storage profile/runtime type and the existing complete child End
thunk. Only successful append transfers the candidate; Fault retains its
cleanup obligation. Get borrows from the live holder, using the existing
nullable typed-object argument wire, and never acquires a child Home. End
consumes the holder on both outcomes and continues reverse child cleanup.
The no-layout native cohort refuses these operations.

The existing physical test owner supports `--owned-array`, with
`HAKO_TEST_FFI_DIR` and `HAKO_TEST_LIFECYCLE_ARCHIVE` selecting the actual shim
and archive containing the checked owned-slot exports. Its independent graphs
exercise real runtime release and injected append/child-End Faults, including
pending-candidate primary/suppressed cleanup. They do not prove source Recipe,
compiler admission, root Home/final correspondence, or app acceptance; those
connections remain required before source execution gates can open.

## Ordinary Unit physical calls

The `ordinary_unit` role uses the same receiver, borrowed frame, ordered actuals
and Fault status as other ordinary calls. Its LLVM ABI returns status `i32`
without a result pointer, load/store, result carrier or Normal lease. The wire
call result is `unit`; `InvokeNormalResult` is rejected. Normal Return accepts
a genuine bare null Return or an available `const_unit`, after all owned leases
are discharged. It does not use Birth completion semantics.

The existing Rust borrowed-formal discard fixture writes six unchanged source
outputs to `/tmp/hako-issued-borrowed-unit-{0..5}.json`. Execute these with:

```bash
HAKO_TEST_LIFECYCLE_ARCHIVE=target/quick/libnyash_lifecycle_kernel.a \
  python3 lang/c-abi/tests/published_lifecycle_v4_borrowed_source_execution_test.py /tmp --unit-only
```

Capturing for the V4 Python tests: the Rust tests write `hako-issued-*.json` under
`std::env::temp_dir()`, so give each run its own fresh `TMPDIR` (a stale directory,
for example `/tmp` with captures from older commits, lets a test pass against old
input). Run `TMPDIR=<empty dir> RUST_MIN_STACK=67108864 <lib test binary>
published_backend_view --test-threads=4`, then pass that directory (or the named
capture files) to each `published_lifecycle_v4_*_test.py` with
`HAKO_TEST_LIFECYCLE_ARCHIVE=<archive>`. Run at most four tests at a time, and not
beside a cargo build: each links with `cc`. The tests share
`tests/published_lifecycle_v4_test_support.py`, which links with mold when it is
installed (`HAKO_AOT_FUSE_LD=default` keeps the compiler default,
`HAKO_AOT_FUSE_LD=<name>` picks that linker, as the product AOT does). Build the C
shims once with `python3 lang/c-abi/tests/published_lifecycle_v4_test_support.py
build-shims <dir>` and set `HAKO_TEST_LLVMC_SHIM_DIR=<dir>` to skip the per-test
shim build. With the default `ld`, `declared_borrow` and `borrowed_source` take 10
to 20 minutes alone.

This checks actual effects, allocation/release accounting, callee Print/New/Home
Fault cleanup and role/result/value/projection refusals. The runtime archive must
match the selected runtime source. Constructor committed-field and borrowed-self
source admission remain separate obligations; this ABI support grants neither.

The indexed physical cohort also supports checked received-object scalar
`field_get`: exactly `kind`, `object_id`, `field_ordinal`, `base`, and `site`.
Its Normal result is I64; Fault retains the receiver and follows the supplied
cleanup graph. The field must be an unreserved I64 slot. Nullable Call receipts
require the same known object and live acquisition; Mixed receipts additionally
require their original support ordinal and live Forward anchor. NewBox, direct
Null, tagged values, and the native no-layout cohort cannot supply this read.
Emission calls `nyash.object.checked_field_get_fallible_i64_v1` and loads the
out-slot only on Normal. The independent borrowed-ingress execution family
checks the real lifecycle archive, nonzero readback, null Fault, remaining Home
cleanup, and malformed field/result/cleanup rejection. This physical support
does not establish compiler source admission or finalized source correspondence.

Physical-v2 `string_residence_install` has exactly `op` and `value`, plus an
optional `replaces` u32 for an owned rebind. Both values must be SSA-available
and distinct. The event emits no runtime instruction. Indexed/native admission
moves only the newest String temporary to Home, and replacement requires the
exact old live Home. One pending old/new relation travels in the existing
per-origin state through copies/joins. After temporary cleanup, Normal may End
only that displaced old; Fault may End newest new and resume ordinary unwind.
Attempted End clears the target and partner flag before both successors. Further
effects/installs while pending, stale/temporary old, and Normal new-first End
refuse. This wire event supplies no source grant.
