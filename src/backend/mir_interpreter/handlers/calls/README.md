# handlers/calls — Call Handling Layer

The MIR interpreter dispatches canonical calls through per-callee handlers.

Do not import sibling handler modules directly from here (keep boundaries tight).
Use `super::*` only and call through the interpreter methods.

Files
- `mod.rs`: handler module declarations
- `global.rs`: structural global targets (Callee::Global) and the separate
  legacy Method(None) compatibility entry point
- `method.rs`: instance/static method calls (Callee::Method)
- `externs.rs`: extern calls (Callee::Extern)

Extern SSOT
- `externs.rs` is the runtime SSOT for provider dispatch. Provider names must
  arrive as `Callee::Extern`; the structural Global consumer does not repair a
  provider call from text.

Structural Global consumer
- `Callee::Global` is consumed by its `CanonicalGlobalTargetV1` variant. The
  supported `Builtin(Print)` route requires exactly `print/1`; same-module
  targets use their sealed arity for one-way function-table lookup. Missing or
  unsupported structural entries fail without name parsing, arity completion,
  prefix matching, or retry. Provider routing belongs to `Callee::Extern`.

Layer Guard
- Use the canonical call handlers for dispatch.
- Use helpers under `super::super::utils::*` for shared concerns (e.g., `normalize_arity_suffix`).
