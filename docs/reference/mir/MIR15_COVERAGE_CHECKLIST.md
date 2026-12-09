# MIR Core (~15) Coverage Checklist

> Status: Historical. The Rust VM verification command is retired.

> **Historical(2026-11-17、メンテナ決定):** この文書は、古い設計か作業の記録である。**新しい作業を選ぶ根拠にしない。** MirBuilder(source → MIR)の設計は [MirBuilder の設計図](../../development/current/main/design/mirbuilder-blueprint.md) を読む。食い違う時は、設計図が勝つ。

Goal: Verify that the core MIR set executes correctly across VM and JIT (exe), then proceed to LLVM.

Target instructions (representative core):
- Basics: Const, UnaryOp, BinOp, Compare, TypeOp
- Memory: Load, Store
- Control: Branch, Jump, Return, Phi
- Box: NewBox, BoxCall, PluginInvoke
- Arrays: ArrayGet, ArraySet
- External: ExternCall

How to verify
- VM path
  - Run representative examples or unit snippets via `--backend vm`.
  - Enable VM stats for visibility: `NYASH_VM_STATS=1`

- LLVM EXE
  - Build: `make build-release`.
  - Run: `tools/smokes/v2/run.sh --profile integration --owner-profile integration --suite real-apps-exe-boundary`.
  - Phase 15's JIT and Cranelift checks are historical.

Suggested minimal scenarios
- Const/Return: function returns 0/1/42.
- BinOp/Compare: arithmetic and boolean conditions.
- Branch/Jump/Phi: single-diamond if/else with merging value.
- Load/Store: local slot store → load (VM) and JIT local slots (lower/core) coverage.
- TypeOp: `is`/`as` via builder emits TypeOp.
- NewBox/BoxCall: call basic methods (e.g., StringBox.length, IntegerBox.get via PluginInvoke where applicable).
- PluginInvoke/by-name: `nyash.handle.of` + invoke name path.
- Arrays: len/get/set/push hostcalls (JIT: handle-based externs wired).
- ExternCall: `env.console.log`, `env.debug.trace`, `env.runtime.checkpoint`.

Notes
- Debug/Safepoint/Future/Await are rewritable via env toggles; core stays focused on the above.
- JIT direct path is read-only; mutating ops should fallback or be whitelisted accordingly.

Once coverage is green on VM and JIT, proceed to LLVM feature work (inkwell-backed) following docs in execution-backends.
