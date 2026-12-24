# Hakorune Language Reference – Index

This index leads to Hakorune's language contracts and implementation information;
it is the current Hakorune language reference entry point.
Status: Current navigation index; the reference includes planned features.

- **Language meaning:** use the topic pages below. Their contracts describe
  what each construct means; an example alone does not establish executable
  support.
- **Implementation information:** the [feature status index](status-index.md)
  distinguishes grammar and implementation progress. Parser acceptance does not
  establish that a program compiles and runs on a particular backend.
- **Writing a runnable program:** the [quick reference](quick-reference.md)
  is currently a mixed syntax/target summary, not a verified EXE tutorial.
  A tested guide with a named build/profile, commands and fixture-backed examples
  is [queued here](../../development/current/main/workstreams/language-v1-convergence-current.md#7-langv1-conformance-closeout-001).
  Until it lands, this index does not claim a general supported EXE subset.

Current canonical surface:

- Semantic contract charter: [semantic-contract-charter.md](semantic-contract-charter.md)
- Semantic kernel: [semantic-kernel.md](semantic-kernel.md)
- Function exit, Script result, and entry/process-result boundaries:
  [function-exit-and-entry-result.md](function-exit-and-entry-result.md)
- Grammar contract: [grammar-contract.md](grammar-contract.md)
- Minimal surface policy: [language-minimal-surface-ssot.md](../../development/current/main/design/language-minimal-surface-ssot.md)
- Grammar and accepted rows: [EBNF.md](EBNF.md)
- Bootstrap / phase-1 usable surface profiles: see the profile manual below.
- Feature status: [status-index.md](status-index.md)
- Syntax summary (includes planned features): [quick-reference.md](quick-reference.md)
- Ownership / aliasing / explicit Shared boundary:
  [ownership.md](ownership.md)
- Type and enum surface: [types.md](types.md)
- Brand declarations: [brands.md](brands.md)
- Function calls, `print` and display: [function-call-evaluation.md](function-call-evaluation.md)
- Block expressions and Map literals:
  [block-expressions-and-map-literals.md](block-expressions-and-map-literals.md)
- Strings, text and bytes: [strings.md](strings.md)
- Record vs Box / Object Storage: [types.md](types.md) “Record vs Box”,
  [record-box-two-surface-one-substrate-ssot.md](../../development/current/main/design/record-box-two-surface-one-substrate-ssot.md),
  and [object-storage-plan-boundary-ssot.md](../../development/current/main/design/object-storage-plan-boundary-ssot.md)
- Option / Result enum prelude: [option.md](option.md)
- Failure/Outcome relations: [failure-outcome-relations.md](failure-outcome-relations.md)
- Selector-independent Dynamic invocation contract:
  [dynamic-invocation.md](dynamic-invocation.md)
- Profile-neutral Dynamic operator contracts:
  [dynamic-operators.md](dynamic-operators.md)
- Rune declaration metadata: [runes.md](runes.md)
- Declared whole-call query contracts: [callable-contracts.md](callable-contracts.md)
- Build conditional `gate`: [build-conditional-gate.md](build-conditional-gate.md)
- Low-level language surface: [low-level-capabilities.md](low-level-capabilities.md)
- Concurrency / Thread Boundary: [semantics.md](../concurrency/semantics.md),
  [boundary-model.md](../concurrency/boundary-model.md), and
  [threading.md](../runtime/threading.md)
- Delegation and no-inheritance rule: [field-visibility-and-delegation.md](field-visibility-and-delegation.md)
- Language v1 execution order:
  [language-v1-convergence-current.md](../../development/current/main/workstreams/language-v1-convergence-current.md)

Historical references:

- [LANGUAGE_REFERENCE_2025.md](LANGUAGE_REFERENCE_2025.md) is a historical snapshot. It is
  useful for old Phase 12/15 context, but it is not the current canonical source
  when it conflicts with the files above.
- [syntax-cheatsheet.md](../../quick-reference/syntax-cheatsheet.md) is a historical stub that redirects to
  [quick-reference.md](quick-reference.md).
- [language-guide.md](../../guides/language-guide.md) and [language-core-and-sugar.md](../../guides/language-core-and-sugar.md) are historical
  stubs. They are not permission to use legacy sugar or inheritance surfaces.
- Phase 12.7 Grammar Specs (ternary, sugar; peek → match に統合):
  - Overview: [grammar-specs/README.md](../../archive/roadmap/phases/phase-12.7/grammar-specs/README.md)
  - Token/Grammar: [ANCP-Token-Specification-v1.md](../../archive/roadmap/phases/phase-12.7/ancp-specs/ANCP-Token-Specification-v1.md)
- Legacy sugar notes (?., ??, |> and friends): `src/parser/sugar.rs` (source) and [NYFMT_POC_ROADMAP.md](../../tools/nyfmt/NYFMT_POC_ROADMAP.md).
  These are not permission to add new canonical surfaces.
- Match Expression (pattern matching): see [EBNF.md](EBNF.md) (peek was replaced by match). Design notes on guard chains: [match-guards.md](match-guards.md)

Statement separation and semicolons
- See: [statements.md](statements.md) — newline as primary separator; semicolons optional for multiple statements on one line; minimal ASI rules.

Imports and namespaces
- See: [using.md](using.md) — `using` syntax, runner resolution, and style guidance.

Variables and scope
- See: [variables-and-scope.md](variables-and-scope.md) — Block-scoped locals,
  assignment resolution, parameters, and Home/handle/weak binding guidance.
- See: [ownership.md](ownership.md) — SSOT for Home slots/tokens, ordinary
  handles, declaration `take`, prefix `share`, result relations,
  canonical whole-root statement `release root`, and callable Home ABI.
  Generic/composite release remains provisional; accepted target spellings
  become parser-live only when their Rust/Hako implementation rows land.
- See: [lifecycle.md](lifecycle.md) — terminal Home finalization, weak-only
  tombstones, non-callable Box `fini {}` hooks, and structural drop SSOT.
- See: [constructor-birth-new-lifecycle-ssot.md](../../development/current/main/design/constructor-birth-new-lifecycle-ssot.md) — `new` / field initializer / `birth` construction order, direct `birth` call rejection, and explicit reuse method policy.
- See: [scope-exit-semantics.md](scope-exit-semantics.md) — SSOT for one
  standalone `cleanup {}`, Result-only `?` exit ordering, terminal Home
  release, and accepted Home-transfer/`share` terminology. Scope-`fini`,
  the old exception `catch`, and local cleanup are retirement input. Trailing
  `catch`/`cleanup` stay as forms over `Result`, not built yet
  ([ADR-004](../../development/adr/adr-004-failure-surface-catch-and-cleanup.md)).
  Parser-live status remains owned by EBNF/grammar rows.
- See: [repl.md, File Mode](repl.md#file-mode-a-file-holds-declarations-only) — the file rule: a
  file holds declarations only. The rest of that page describes the retired
  REPL, reserved until after self-hosting. Earlier implementation records:
  [vm-active-lane-retirement-ssot.md](../../development/current/main/design/vm-active-lane-retirement-ssot.md) and
  [repl-mir-interpreter-interactive-session-ssot.md](../../development/current/main/design/repl-mir-interpreter-interactive-session-ssot.md).

Type system (SSOT)
- See: [types.md](types.md) — runtime truthiness, `+`/compare/equality semantics, and the role/limits of MIR type facts.
- See: [option.md](option.md) — current `Option<T>` / `Result<T,E>`
  enum prelude surface and why bootstrap compiler helper no-match must not use
  Option.
- Static const table declarations, reads, and narrow integer initializer const expressions are live for the M11b `u16[]` row. Const fn remains reserved. See [types.md](types.md) “Static Const Tables (M11b live)” and [static-const-table-syntax-ssot.md](../../development/current/main/design/static-const-table-syntax-ssot.md).
- Low-level allocator-grade `.hako` code uses explicit capability modules,
  static tables, and Rune metadata rather than broad `unsafe` blocks. See:
  [low-level-capabilities.md](low-level-capabilities.md) and [runes.md](runes.md).
- Build-time conditional code uses `gate Build... { ... }`, not C-style
  token preprocessing. Member-level `gate` is accepted inside box bodies for
  paired declaration branches with the same public signature, and
  statement-level `gate` is accepted inside method bodies as a build-time
  branch selector. `@rune Gate(...)` is accepted as top-level single-
  declaration sugar only. See [build-conditional-gate.md](build-conditional-gate.md).

Grammar (EBNF)
- See: [EBNF.md](EBNF.md) — living grammar reference used by parser
  implementations.
- See: [stage-profiles.md](stage-profiles.md) — practical support manual for
  what bootstrap readers may carry and what phase-1/selfhost code may rely on.
  It is not a second grammar.
- Box members: the accepted target is field-or-method only. Stored fields use
  `name`, `name: Type`, and optional `= expr`; weak fields remain a separate
  non-owning storage relation. Computation is an ordinary `name()` method.
  Production still accepts legacy computed/once/birth_once Property forms
  until the parked retirement pack lands; do not add new uses. See
  [EBNF.md](EBNF.md) “Box Members” and the
  [retirement SSOT](../../development/current/main/design/box-member-field-method-surface-ssot.md).
- **Maintainer decisions 2026-11-17** (recorded in
  `docs/development/current/main/design/mirbuilder-blueprint.md`, decisions 8-11;
  they apply when the Resolve responsibility is consolidated; current acceptance
  is unchanged until that round): `birth_once` leaves the language; a stored field cannot hold a
  value of a different declared type; an explicit result annotation rejects a
  value of a different type (`: i64` with `return true` or `return 1.5`), with
  no implicit conversion; calling a parameter or local value as a function is
  a named rejection until the closure form is decided.

Failure, cleanup, and finalization
- Recoverable failure is `Result<T,E>`; typed Result-only postfix `?` is the
  accepted unchanged-propagation target. Option `?`, exceptions, and
  `RecoverableFailure` are rejected in v1. Trailing `catch` stays as a handler
  of a `Result` error, not built yet
  ([ADR-004](../../development/adr/adr-004-failure-surface-catch-and-cleanup.md)).
- standalone `cleanup {}` is the basic lexical cleanup form. Box-member
  `fini {}` is a non-callable terminal Home hook; direct `obj.fini()` retires.
  `release root` is the sole early whole-root Home-end target; ordinary
  `release(value)` has no Home authority and `drop` is not an alias.
  Current handler-tail/TryCatch/legacy QMark paths are migration evidence, not
  a profile owner, and production activation remains 0.

Related implementation notes
- Frontend AST schema: crates/hakorune_frontend_ast/src/
- Tokenizer: src/tokenizer/
- Parser (expressions/statements): src/parser/expr/, src/parser/statements/
- MIR Lowering (expressions): src/mir/builder/ (for example raw_expression_dispatch/)

Navigation tips
- Use EBNF + topic pages as the canonical reference.
- Use LANGUAGE_REFERENCE_2025 only as a historical snapshot.
- Phase 12.7 files capture old sugar/history; current canonical additions are
  tracked by current design SSOTs and the EBNF page.
