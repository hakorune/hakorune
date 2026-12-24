# Hakorune vs Other Languages — Feature Comparison

Perspective
- Hakorune keeps the source language small and makes boundaries explicit. It compiles to a native executable through LLVM.
- This page describes the design. See [Status](../../../README.md#status) for what works today.

Axes
- Control Flow & SSA
- Hakorune: explicit observability (hints), PHI hygiene invariants.
  - Rust/Swift/Kotlin: SSA is internal; limited direct observability.
- Failure and cleanup
- Hakorune: `Result<T,E>`, exact Result-only postfix `?`, `guard`/`match`, and
  standalone lexical `cleanup`; no exceptions and no `throw`. The trailing `catch` form is reserved (ADR-004).
  `?`, `cleanup` and trailing `catch` are not built yet.
  - Rust: Result/? idiom (no ordinary exceptions). Swift/Kotlin: try/catch/finally.
- Macros
- Hakorune: AST JSON v0, hygienic by construction, isolated child with capabilities.
  - C: text macro. Rust: macro_rules!/proc‑macros. Lisp/Julia: homoiconic AST.
- Scope
- Hakorune: ScopeBox (compile‑time metadata); disappears at runtime.
  - Go/Rust/Swift: lexical scopes (no explicit observability layer).
- Backends
- Hakorune: one route, LLVM to a native executable. WASM is an unmaintained experiment.
  - Others: vary (native, VM or JIT).

Takeaways
- Hakorune’s differentiator is “observability without cost” and macro safety by default.
- Where trade‑offs exist (e.g., temporary hygiene valves), they’re gated and documented.
