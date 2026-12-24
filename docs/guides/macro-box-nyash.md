# MacroBox in Nyash (Design Draft)

> Historical: a design draft. User macros do not compile to an executable today: the compiler stops with an error when a user macro is registered. Current page: [ADR-006](../development/adr/adr-006-static-box-holds-only-static-methods.md) for how a macro is written.

Status: Design draft (Phase 16+). This document specifies the Nyash-side API for user-extensible macros that execute during compilation (pre-MIR). Rust prototype exists; this spec focuses on the Nyash interface and constraints.

Philosophy
- Box Independence (loose coupling): macro expands against public interfaces only; avoid coupling to private internals.
- Deterministic, side-effect free: no IO, no randomness, no time/env dependence.
- Safety and staging: runs in a sandbox before MIR generation; never observes runtime state.

API (Nyash)
```nyash
static box MacroBoxSpec {
  // Required entry. Receives AST JSON and returns transformed AST JSON.
  expand(json, ctx) { /* pure transform over JSON string */ }

  // Optional metadata.
  name() { return "MyMacro" }
}
```
- Write the macro as methods of `static box MacroBoxSpec` ([ADR-006](../development/adr/adr-006-static-box-holds-only-static-methods.md), maintainer
  decision 2026-11-26). A static box method is already static, so there is no
  `static function` member. A Box-less `static function MacroBoxSpec.expand`
  is the ADR-005 file-level compile error, and the
  `NYASH_MACRO_TOPLEVEL_ALLOW` / `--macro-top-level-allow` exception retires.
  Implementation pending (ADR-006 step 3); older examples may still show the
  previous spelling.

Registration
- Declared in `nyash.toml` (planned):
```
[macros]
paths = [
  "apps/macros/my_macro.hako",
  "apps/macros/json_lints.hako"
]
```
- Loading policy: register via `NYASH_MACRO_PATHS=path1,path2`（推奨）。
- Runner route is default（self‑hosting優先）。内部子ルートは非推奨（`NYASH_MACRO_BOX_CHILD_RUNNER=0` 強制時のみ）。
- Isolation: loaded in a dedicated interpreter with IO disabled; only AST utilities and safe helpers exposed.
 - Interim mapping (prototype): `name()` may map to built-in MacroBoxes for effects (e.g., `"UppercasePrintMacro"`). Otherwise, identity transform.

Execution Order
- Built-in (Rust) macro passes
- User MacroBoxes (Nyash) in registration order
- Test harness injection
- Stop on fixed point, or when reaching the pass/cycle guard limits.

Guards
- Max passes: `NYASH_MACRO_MAX_PASSES` (default 32)
- Cycle window: `NYASH_MACRO_CYCLE_WINDOW` (default 8)

Constraints
- Pure transform: no external calls (FFI/hostcall) and no global writes.
- Public-only policy for derives: when generating methods like `equals` or `toString`, operate on public fields only.
- Diagnostics: write via `NYASH_MACRO_TRACE=1` (compiler-owned), not via print in user code.

Future Work
- Packaging: macro crates with versioning; integrity checks.
- Capability tokens: opt-in capabilities for limited read-only context (e.g., box names list).
- Attribute-style hooks: `@derive`, `@rewrite`, `@lint` as MacroBox conventions.
