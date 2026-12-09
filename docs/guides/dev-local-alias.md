# Dev Sugar: @name = expr as local declaration

> The Rust VM invocation shown below is historical. Use the MIR and EXE routes for current CLI runs.

Status: dev-only, pre-expand sugar (no spec change)

Goal
- Speed up local declarations during development without impacting readability in shared code.

Syntax (dev sugar)
- Line-head only:
  - `@name = expr` → `local name = expr`
  - `@name: Type = expr` → `local name: Type = expr`

Rules
- Valid only at line start (leading spaces allowed). Inside expressions it is ignored.
- Declaration-only: not allowed for reassignments; use `name = expr` for assignments.
- Semantics are identical to `local` (scope/cleanup unchanged). Zero runtime cost.

Enablement
- Use the provided pre-expander script for dev:
  `bash tools/dev/at_local_preexpand.sh`.
- Example:
  - `bash tools/dev/at_local_preexpand.sh apps/tests/dev_sugar/at_local_basic.hako > /tmp/out.hako`
  - `./target/release/hakorune --backend vm /tmp/out.hako`
  - Historical parity route: `bash tools/historical/pyvm/pyvm_vs_llvmlite.sh /tmp/out.hako`

Style
- Shared/committed code: prefer explicit `local` (nyfmt may normalize @ to `local`).
- Dev/repl/prototype: `@` is acceptable to reduce noise.

Notes
- This is a text pre-expansion; it does not change the parser or MIR.
- The pattern is conservative to avoid collisions with comments and inline usages.
