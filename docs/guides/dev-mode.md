Dev Mode and Defaults (Plan)

> Historical: a plan for direct runs (`hakorune script.hako`), which no longer exist. Current page: [Getting Started](getting-started.md).

Overview
- Goal: make Hakorune simple to run like other languages. Defaults should be obvious; experiments should be opt‑in.
- Two modes:
  - Production (default): quiet, stable; only stable features on.
  - Development (`--dev`): safe dev defaults on; experiments enabled in observe mode; helpful diagnostics.

Current
- Use `--dev` to enable development defaults:
  - `hakorune --dev script.hako`
  - Enables AST using + Operator Boxes (observe) by default. Output remains stable.
- Dev shortcuts remain available:
  - JSON roundtrip and nested inputs are in `apps/tests/corpus/manifest.json`.
  - `./tools/opbox-quick.sh` – Quick suite with Operator Boxes
- Using guard:
  - Duplicate `using` (same file imported twice or alias rebound) is a hard error with file:line hints.
  - Fix by removing/consolidating duplicates.

Defaults mapping
- Production (default)
  - using: ON (SSOT). AST merge only when hako.toml defines the module (no implicit; `nyash.toml` is compat only).
  - Operator Boxes: OFF (no behavior change from legacy).
  - Traces: OFF.
- Development (`--dev`)
  - using: AST merge ON (SSOT + AST prelude enabled by default).
  - Operator Boxes: observe ON (stringify/compare/add calls visible; results not adopted → output is stable).
  - Traces: OFF by default; can enable selectively via legacy flags.
  - Duplicate `using`: error (with line numbers).

hako.toml profiles (long‑term)
- Example:
  [profiles.json-dev]
  operator_boxes = ["stringify", "compare", "add"]
  using_ast = true
  trace = []

  [profiles.debug]
  operator_boxes = "all"
  trace = ["vm", "box", "if", "loop"]
  verbose = true

Priority
- CLI `--profile` > explicit env > hako.toml defaults > built‑in defaults.

Acceptance
- `hakorune script.hako` runs with stable defaults.
- `hakorune --dev script.hako` enables AST using + Operator Boxes (observe) and passes JSON Roundtrip/Nested.
- Smokes use `--dev` path when appropriate; profiles remain as a convenience.
