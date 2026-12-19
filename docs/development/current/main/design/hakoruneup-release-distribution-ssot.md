---
Status: SSOT
Decision: provisional
Date: 2026-03-23
Scope: `hakoruneup` を入口にした self-contained release bundle 配布形と、その上に package manager を載せる順序を固定する。
Related:
  - CURRENT_TASK.md
  - docs/development/current/main/10-Now.md
  - docs/development/current/main/design/execution-lanes-and-axis-separation-ssot.md
  - docs/development/current/main/design/de-rust-full-rust-zero-roadmap-ssot.md
  - docs/development/current/main/design/de-rust-backend-zero-boundary-lock-ssot.md
  - docs/development/current/main/design/hako-fullstack-host-abi-completion-ssot.md
  - docs/development/current/main/design/backend-legacy-preservation-and-archive-ssot.md
  - docs/development/current/main/design/de-rust-stage-and-owner-axis-ssot.md
---

# Hakoruneup Self-Contained Release Distribution (SSOT)

## Purpose

- 配布の本命を `hakoruneup + self-contained release bundle` に固定する。
- package manager はその上に乗る層として扱い、配布の本体に toolchain semantics を埋め込まない。
- LLVM は一般ユーザー向けには同梱物として隠し、別インストール要求を原則なくす。
- system LLVM は開発者向けの explicit opt-in モードとしてだけ残す。
- 既存の kernel migration / thin backend / de-rust lanes と矛盾しない配布形を先に固定する。
- this doc assumes the parent reading that stage1 artifacts are proof/snapshot only and stage2-mainline is the daily distribution lane while stage2+ stays the final distribution umbrella/target.
- under the `K-axis` reading, `K0/K1` remain binary stages and `K2` is the bundle stage.

## Final Shape

| layer | owner | responsibility | default posture |
| --- | --- | --- | --- |
| `hakoruneup` | launcher / bootstrapper | bundle discovery, install, update, channel selection | default entry |
| self-contained release bundle | distribution unit | compiler, runtime, bundled LLVM, checksums, release metadata | user-visible artifact |
| package manager | top layer | bundle selection, update coordination, integrity verification | above the bundle |
| system LLVM dev mode | explicit opt-in | developer-only host LLVM selection for debugging / advanced workflows | non-default |

## Bundle Contract

- current repo reality still includes `target/release/hakorune`, `target/selfhost/hakorune`, and `lang/bin/hakorune`.
- target contract is:
  - `target/k0/hakorune`
  - `target/k1/hakorune`
  - `artifacts/k0/hakorune`
  - `artifacts/k1/hakorune`
  - `dist/k2/<channel>/<triple>/bundle/`
- `dist/k2/<channel>/<triple>/bundle/` is the intended distribution truth; the current binary paths are input realities, not the final `K2` packaging truth.

- default user path:
  - `hakoruneup` launches against a self-contained release bundle.
  - the bundle carries the LLVM toolchain artifacts needed for normal use.
  - the user does not install LLVM separately.
- package manager path:
  - package manager selects / installs / updates bundles.
  - it does not own compiler semantics.
  - it does not become the distribution truth for toolchain behavior.
- dev-only path:
  - system LLVM remains available as an explicit advanced mode.
  - the default path must not silently fall back to host LLVM.
  - host LLVM use must be visible in docs and smoke output.

## What Belongs in the Bundle

- `hakoruneup` launcher binary or launcher payload
- runtime binaries / shared runtime assets needed by the release
- compiler binaries or compiler-side executable payloads needed for local execution
- bundled LLVM toolchain artifacts used by the default route
- release manifest
- checksums / provenance metadata
- update-channel metadata if the package manager consumes the bundle directly

## Per-Target Bundle Inventory (runtime next to the compiler)

Each `dist/k2/<channel>/<triple>/bundle/` carries, in the same directory as the
`hakorune` compiler binary, the files below. The release manifest records the
SHA-256 fingerprint of every one of them for that triple.

| file | role | fingerprint |
|---|---|---|
| `hakorune` | the compiler | SHA-256 in the release manifest |
| `libnyash_lifecycle_kernel.a` | runtime archive linked by V4 executables, physical programs and lifecycle objects | SHA-256 in the release manifest |
| `libnyash_kernel.a` | runtime archive linked by compatibility and static-v2 executables | SHA-256 in the release manifest |
| `ny-llvmc` | backend driver of the live compatibility executable route | SHA-256 in the release manifest |
| `libhako_llvmc_ffi.so` (Linux), `libhako_llvmc_ffi.dylib` (macOS), `hako_llvmc_ffi.dll` (Windows) | backend FFI library of the live V4 route | SHA-256 in the release manifest |

Runtime directory rule (2026-12-18, RT-1b): an artifact links the runtime
directory named with `--emit-exe-nyrt DIR` (a relative `DIR` is made absolute
when received), else the directory of the running `hakorune`
(`current_exe()`); with neither, an output that needs a runtime archive refuses
and asks for an explicit directory. The runner resolves the directory once; the
selected output chooses the archive it needs. No environment variable, project
root, working directory or parent directory is searched, and a named directory
that lacks the archive is refused where it points. A runtime named elsewhere
does not move the host tools: `ny-llvmc` and the FFI library stay next to the
compiler.

Host tool rule (2026-12-19, RT-1d): `hakorune` takes `ny-llvmc` from
`NYASH_NY_LLVM_COMPILER` and the FFI library from `HAKO_AOT_FFI_LIB` when the
developer names them (a relative path is made absolute when received), else
the file with the official name above in the directory of the running
`hakorune`; with neither, an output that needs the tool refuses. The runner
resolves both once. A named file that does not exist is refused where it
points; `PATH`, the working directory (`target/release`, `lib`) and project
roots are not searched. A child `ny-llvmc` is given the FFI library the parent
resolved, as an absolute `HAKO_AOT_FFI_LIB`, so parent and child never open
different libraries. A standalone `ny-llvmc` takes `HAKO_AOT_FFI_LIB`, else
the FFI library next to itself. The C entry points a C program calls directly
(`hako_aot_*`, `hako_llvmc_compile_json_compat_harness`) keep their older
lookup; it is listed in `lang/c-abi/shims/README.md` as the legacy C
compatibility remainder.

Output owner rule (2026-12-19, RT-1c2): the compiler chooses the owner once, on
the finished MIR. A program the whole-program Fit makes `Ready` is built by V4
for every output (physical program, executable and standalone object, whether
or not a runtime was named); V4 opens `libnyash_lifecycle_kernel.a` and checks
it before writing. A standalone object that stays with static-v2 is written
without a runtime archive. Only static-v2 executables and physical programs
check that `libnyash_kernel.a` exists; the compatibility object keeps its own
conditions. A V4 object must be linked with an ABI-compatible lifecycle
archive, not the legacy one.

The two runtime archives come from feature-exclusive builds of
`nyash_kernel` (`legacy-entry`, the default, and `lifecycle-core`, which
`nyash_lifecycle_kernel` enables); one build invocation cannot hold both. Build
each in its own output directory and copy only the finished archives next to
the compiler, so a `lifecycle-core` build cannot overwrite the legacy
`libnyash_kernel.a`:

```bash
cargo build --release -p nyash_kernel --target-dir <work>/legacy
cargo build --release -p nyash_lifecycle_kernel --target-dir <work>/lifecycle
cp <work>/legacy/release/libnyash_kernel.a <bundle>/
cp <work>/lifecycle/release/libnyash_lifecycle_kernel.a <bundle>/
```

## What Stays Out of the Default Bundle Contract

- silent host LLVM discovery as a general-user requirement
- package manager semantics inside the compiler/runtime owner docs
- backend behavior changes that belong to kernel migration or backend-zero
- fallback ladders that make host LLVM appear as the implicit default

## Implementation Order

1. bundle inventory lock
   - enumerate what a release bundle contains
   - freeze the manifest shape and checksum/provenance rows
2. `hakoruneup` bootstrap contract
   - define how the launcher discovers and selects the bundle
   - keep the launcher path thin and explicit
3. bundled LLVM default route
   - make the bundled LLVM the normal path
   - keep host LLVM out of the default user experience
4. package manager integration
   - define how the package manager installs, updates, and pins bundles
   - ensure it sits on top of the bundle, not under it
5. system LLVM dev mode
   - add explicit advanced-mode selection for host LLVM
   - keep it opt-in and docs-visible
6. verification / release smoke
   - pin one smoke for default bundled LLVM
   - pin one smoke for explicit system LLVM dev mode
   - pin integrity / checksum validation for bundle resolution

## Non-Goals

- requiring a separate LLVM install for ordinary users
- making package manager the owner of compiler/runtime semantics
- hiding host LLVM fallback behind silent heuristics
- using bundle packaging as a shortcut to bypass kernel migration or backend boundary work
- changing current kernel capability ladder order

## Relation to Kernel Migration

- current `.hako` kernel migration is compatible with this distribution shape.
- the more the native keep shrinks, the easier it is to ship one bundle with a predictable toolchain surface.
- the distribution contract is about packaging and resolution, not about moving backend/runtime ownership in this doc.

## Acceptance

- the default user story is: install `hakoruneup`, fetch a self-contained release bundle, run without separate LLVM installation.
- the advanced user story is: explicitly opt into system LLVM and see that choice in docs / smoke evidence.
- the package manager story is: manage bundles above the bundle contract, without becoming a competing compiler owner.
- the docs story is: this repo can point to one SSOT for distribution shape without reusing backend-zero or kernel-lane docs as packaging policy.
