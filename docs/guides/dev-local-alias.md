# Dev Sugar: @name = expr as local declaration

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
- The compiler expands it before parsing. No option is needed:
  - `target/quick/hakorune --backend mir --emit-exe out program.hako`
- To see the expanded text, use the script:
  - `bash tools/dev/at_local_preexpand.sh program.hako`

Style
- Shared/committed code: prefer explicit `local` (nyfmt may normalize @ to `local`).
- Dev/repl/prototype: `@` is acceptable to reduce noise.

Notes
- This is a text pre-expansion; it does not change the parser or MIR.
- The pattern is conservative to avoid collisions with comments and inline usages.
