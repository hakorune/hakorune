# llvm_codegen

Thin Rust bridge for backend object emission.

## Runtime descriptor and opaque Map layout

`runtime_abi_descriptor.rs` reads the target's 236-byte descriptor V2 from its
selected regular archive through sequential member traversal, without per-member
subprocesses. GNU/BSD object members are supported; thin archives reject.
Missing/old/duplicate/malformed records reject before artifact creation. `runtime_map_symbols.rs` requires each of the twelve opaque Map entries
as one external function definition, including explicit scalar Value install. The invocation passes all Map/key/outcome
layout triples through C session revision2; it never recomputes Rust layout.
C validates geometry before target admission. Actual Map operation placement and
source cutover remain subsequent consumers of this session input.

## Responsibility split

- `route.rs`
  - legacy compare/archive selection only
  - does not re-decide MIR acceptance
- `ll_emit_compare_source.rs`
  - archive-later compare source rendering
  - MIR(JSON) to compare-driver `.hako` source rendering only; temp-path file materialization is handled by `transport_paths.rs` / `transport_io.rs` and orchestration stays in the driver
- `ll_emit_compare_driver.rs`
  - archive-later compare/debug orchestration only
  - owns VM spawn plus stdout/LL extraction local
- `provider_keep.rs`
  - archive-later explicit provider keep lanes
  - explicit `llvmlite` path resolution and object emission helper only
- `mir_json_text_object.rs`
  - explicit `MIR(JSON text) -> object path` backend boundary
  - Rust-side text object emission chokepoint for monitor-only proof lanes
  - normalizes input once, then delegates route selection without owning MIR acceptance
- `host_tools.rs`
  - the runner's one resolution of `ny-llvmc` and the FFI library: the
    developer's explicit path (`NYASH_NY_LLVM_COMPILER`, `HAKO_AOT_FFI_LIB`),
    else the official name next to the running `hakorune`, else a refusal
  - a named file that does not exist is refused where it points; `PATH` and
    the working directory are never searched
- `capi_transport.rs`
  - explicit CAPI helper split from the legacy transport helper surface
  - compile/link CAPI helpers only; they open the FFI library the runner
    resolved and never search for one
  - the published Static V2 caller builds one invocation-owned physical-options
    contract and passes it to `hako_llvmc_static_open_v2_with_options`; it does
    not mutate or restore process environment settings
- `runtime_abi_descriptor.rs`
  - reads the target-compiled Fault/status ABI descriptor from the selected
    `libnyash_kernel.a` ELF member section
  - validates fixed-width wire structure, target/layout agreement and requirements
    when the lifecycle invocation binds its issued input
  - no physical input requires NativeArray since SR-1m (the Script typed-array
    root is refused in Resolve); the native-array symbol inventory reader stays
    under test for the fixed C inputs. Typed-object Pair does not require Array
    symbols.
- `lifecycle_invocation.rs`
  - owns the issued physical input and borrows the selected runtime session once
  - binding precedes serialization or artifact creation; source meaning remains
    with the retained compiler product
  - CAPI derives JSON and target row from this bound input, owns temporary JSON
    lifetime, and returns the same archive to the EXE linker
- `transport_paths.rs`
  - compare-source and object-output path resolution helpers only
- `transport_io.rs`
  - invocation-owned MIR JSON input (`TempDir` plus closed JSON file)
  - each provider/CAPI consumer borrows the path while retaining its owner
    through synchronous consumption and artifact validation
  - owner drop performs best-effort cleanup on success and every early return;
    the primary compile error is preserved
- `ll_tool_driver.rs`
  - thin LLVM tool seam
  - `.ll` text or file -> verifier -> `llc` -> `.o`
- daily object emit owner is `ny-llvmc --emit obj`
  - current mainline object emit does not require `tools/llvmlite_harness.py`
- llvmlite object emit is explicit compat/probe keep only
  - compat helper writes a temp MIR JSON file and spawns `tools/llvmlite_harness.py --in <mir.json> --out <obj.o>`
  - no Rust-side MIR JSON reparse or legacy front-door round-trip
- `normalize.rs`
  - backend input validation / JSON normalization
- `defaults.rs`
  - transport defaults only

## Current policy

The CAPI loader, including lifecycle V4, is compiled only with the Cargo
`plugins` feature. Without it, each transport entry retains its signature and
returns `capi not available (plugins feature disabled)` before loading or
writing an artifact. This is compiler transport availability, not a claim that
the generated program requires dynamically loaded runtime plugins.

- Selected MIR/LLVM runners use `prepare_normal_source_with_imports`: main,
  preludes and final parser input retain Local declarations and annotations.
  Both discovery and merge resolve only explicit using dependencies; implicit
  VM OperatorBox observation cannot add selected source declarations.
  Compatibility/minimal preparation has a separate explicit caller entry.
- `published_mir_object` consumes one borrowed final view for typed rows and
  CanonicalV1 body projection. Selected OBJ/EXE capability checks validate
  retained contracts without cloning, refreshing or repairing the module.
  Nonleading Phi, missing/stale contracts and mixed legacy/Extern ingress
  reject before C emission; explicit compatibility retains its separate owner.
  Conditional Named Array obligations stay in the borrowed finalized view.
  Internal body projection checks source/marker/physical correspondence; public
  raw/JSON exits cannot export those obligations. Static V2 then matches the
  exact allocation site against its existing C query on the same document and
  compile options. Only the Array consumer satisfies this Text append contract;
  missing/foreign observations or DirectArray reject before compile. Lifecycle
  transport does not inherit this permission. This capability check does not
  prove Text lifetime or checked mutation-Fault propagation.
  Module-only typed lifecycle admission remains fenced. Real OBJ and EXE
  callers pass the runner's resolved runtime directory (`--emit-exe-nyrt`, else
  the running compiler's directory) into one runtime session selecting
  `libnyash_lifecycle_kernel.a`. CLI EXE uses `--backend mir --emit-exe`;
  OBJ uses `--backend llvm` and `NYASH_LLVM_OBJ_OUT`. A `Ready` program goes to
  V4 for both, whether or not the directory was named; both refuse a lifecycle
  input when the resolved directory lacks the archive. A static-v2 OBJ needs
  no archive.
  The same archive traversal also imports an optional unique target-compiled
  `.nyash.object_field_abi.v1` record. Target-session revision3 preserves the
  revision2 prefix and transports field value, opaque outcome and End descriptor
  geometry. C checks version/absence, host C and LLVM target layout before use;
  this physical extension grants no source or Dynamic execution permission.
  Retained Script admission uses its
  completed input; the callable view route remains separate. The session OBJ
  entry issues one completed physical input, checks its retained exact numeric
  obligations against the same borrowed module. Native Array additionally matches
  every typed carrier to the retained root's exact claim id/value/spec, rejecting
  extra contracts and nonselected functions. All other capability gates remain.
  It then serializes that input for
  the V4 consumer. EXE delegates to this checked entry. Other published,
  ownership, storage and route checks remain mandatory; names do not establish
  input identity. V2 frames, companion generic lifecycle JSON, their Rust
  wrappers, and pending C V2/V3 exports are retired. The selected lifecycle
  input is the completed physical-program.v2 contract consumed by V4;
  the standalone physical-v2 parser remains structural validation only.
  The focused host test uses the same common source materialization as the
  normal CLI, with default macro policy and normal optimization. Pair exits30
  through EXE and independent session OBJ/link; either Bool argument produces
  Fault103/exit70. The existing C runtime probe links that actual host object:
  success releases Home once; failure reclaims the unpublished object before
  reporting; disposal follows reporting and runs once. The unchanged Pair
  application also passes the separately rebuilt normal CLI. These tests do
  not claim V2/V3 retirement or support for another source family.

- mainline owner is being cut over shape-by-shape from legacy C `.inc` to `.hako ll emitter`
- route policy ownership lives in `BackendRecipeBox` and the LLVM boundary-lock SSOT; `llvm_codegen` stays transport-only and must not be read as the daily policy owner
- compare lane is explicit bridge evidence, not a permanent default route; the proof smoke now runs from `phase29x-derust-archive.txt`
- canonical seam stays MIR; do not reopen `AST -> LLVM` direct lowering here
- current tool seam is now `.ll` text
- `compile_json_path` has been retired from code; flipped `.hako ll emitter` daily profiles stop at `ll_text_to_object(...)`
- launcher/mainline transport cut is landed; `route.rs` is now compare/archive-only; `transport_paths.rs` and `transport_io.rs` own the remaining temp-path helpers; `provider_keep.rs` owns the explicit llvmlite provider keep lane; `capi_transport.rs` owns explicit CAPI helpers
- compare/debug residue is now split: `ll_emit_compare_source.rs` owns source rendering, `ll_emit_compare_driver.rs` owns orchestration plus VM spawn and stdout/LL extraction, `provider_keep.rs` owns the explicit llvmlite provider keep lane, and the separate `hako_ll_driver.rs` / `ll_emit_bridge.rs` helpers have been retired
- explicit legacy helper deletion is landed; the root facade stays thin and daily code only stops at `compile_ll_text(...)` / `ll_text_to_object(...)`
- mainline object emit now goes through `ny-llvmc --emit obj`; the llvmlite keep lane stays explicit only
- direct runtime caller retirement for the file-based `mir_json_file_to_object(...)` front door is landed; remaining text object emission is carried by `mir_json_text_object.rs`
- the Rust compat chokepoint and compiled-stage1 surrogate both use the shared MIR JSON text object boundary; there is no remaining explicit legacy helper module
