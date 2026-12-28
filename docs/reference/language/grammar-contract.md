# Hakorune Language v1 Grammar Contract

Status: SSOT
Decision: accepted
Date: 2026-09-05
Decision token: `LANGV1-GRAMMAR-CONTRACT-BASIS-001`

Related:

- `docs/reference/language/semantic-contract-charter.md`
- `docs/reference/language/semantic-kernel.md`
- `docs/reference/language/EBNF.md`
- `grammar/language-v1-registry.toml`
- `grammar/legacy/nyash-v1.1-codegen-input.toml`
- `docs/development/current/main/workstreams/language-v1-convergence-current.md`

## Contract Basis

```text
default profile = Canonical
legacy profile = explicit Compat2025 only
implicit compatibility retry = forbidden
grammar authority = registry row + profile
parser behavior = implementation evidence
parser conformance boundary = span-free ParseWitness
parser implementation count = 2 independent implementations
```

Canonical is the target default immediately. Until both parser migrations land,
any different runtime default is an explicit implementation gap, not a second
language contract.

## Nested If production-profile boundary

The language grammar admits an `if` statement whose bodies contain further
statements, including another `if`. Nesting depth and body shape are not
language restrictions (decision 2026-11-17): the language does not accept or
reject an `if` by its shape. Where the current builder still handles only a
narrower profile, that is an implementation state to be removed when the `if`
lowering is consolidated; it is not listed as a language rule or as a named
unsupported feature.

## Four-Family Status

The table is the accepted target contract. The registry, generated parser
projections, and both parser witnesses are still physically unsynchronized for
the Result/exception/cleanup/finalization rows after the accepted 2026-08-05 C′
Decision. That drift is tracked in `status-index.md` and is not permission to
treat a target row as live. EBNF/registry/corpus mutation belongs to the
post-implementation `LANGUAGE-RESULT-EXIT-C-PRIME0-DOC0` and Home closeout.

| Spelling | Canonical | Compat2025 | Normalization |
| --- | --- | --- | --- |
| `guard expr else { ... }` | canonical | canonical | `GuardElse` |
| `guard let PAT = EXPR else { ... }` | canonical | canonical | `GuardLetElse`; else requires `NoFallthrough` |
| postfix Result `?` | canonical target / pending sync | canonical target / pending sync | typed `Result<T,E>` inside `Result<U,E>` with exact `E`; no Option/custom Try/implicit conversion |
| postfix `catch` | accepted target over `Result` / production 0 | migration transport only | handles a `Result` error only ([ADR-004](../../development/adr/adr-004-failure-surface-catch-and-cleanup.md)); no `RecoverableFailure` language Outcome |
| standalone `cleanup {}` | canonical target / pending sync | canonical target / pending sync | `CleanupRegistrationV1` into one verified exit transaction |
| `cleanup` after a method or block | accepted target / production 0 | migration transport only | details decided when built ([ADR-004](../../development/adr/adr-004-failure-surface-catch-and-cleanup.md)) |
| `cleanup` after a local or expression | not planned / registry retirement pending | migration transport only | migrate to standalone cleanup |
| scope `fini` / `local ... fini` | rejected target / registry retirement pending | rejected target / migration transport only | not the Box-member hook |
| Box-member `fini {}` | canonical target / pending sync | canonical target / pending sync | non-callable terminal Home hook; direct `obj.fini()` rejected |
| statement `try` | reserved and rejected | reserved and rejected | none; historical migration reading is outside language grammar |
| `match` | canonical | canonical | `Match` |
| `peek` | rejected | compatibility_only | lossless closed subset aliases to `Match` |
| `delegate field exposes { ... }` | canonical | canonical | `DelegateExposes` |
| `box Child from Parent` | rejected | compatibility_only | migration transport only |
| `from Parent.method()` | rejected | compatibility_only | migration transport only |

Compatibility transport is not language execution acceptance. It may produce a
migration witness, but it has no semantic owner and cannot enter canonical MIR,
runtime, or backend lowering. Attempted semantic entry fails fast.

Historical source `try` is not a Compat2025 language row. If a migration tool
preserves it, the tool owns a non-semantic record outside both grammar profiles;
it cannot use a parser retry or a compatibility alias to reach canonical AST,
MIR, runtime, or backend lowering.

`panic(message)` is intentionally not a separate grammar-registry production.
It uses the ordinary `FunctionCall` production and remains an identifier token;
the semantic-kernel and call-evaluation owners reserve only the exact bare
`panic/1` spelling with a verified `String` argument. That semantic reservation
is an accepted target with production activation `0`, and must not be inferred
from a registry lookup, `name/arity` synthesis, or an `Extern` string. The
reserved panic target is a successorless Fault route, not `throw`, `catch`, or
an ordinary callable grammar row.

## Normalization Modes

```text
canonical_shape:
  canonical spelling and canonical semantic shape

compatibility_alias:
  explicit Compat2025 spelling that losslessly normalizes immediately

compatibility_transport:
  migration-tool syntax transport; canonical semantic entry forbidden

none:
  rejected or reserved spelling
```

`peek` is a compatibility alias only when its scrutinee, ordered arms, patterns,
guards, default behavior, binding behavior, evaluation order, and evaluation
count are observationally equivalent to `Match`. Other `peek` forms reject.

Neither accepted `from` form currently has a semantics-preserving proof to
explicit delegation. Both remain transport-only in Compat2025.

## Registry Row

The physical Language v1 source is `grammar/language-v1-registry.toml`. The
legacy codegen input is a separate non-authority file at
`grammar/legacy/nyash-v1.1-codegen-input.toml`; it must not carry v1 contract
rows. A source row owns both fixed profile contracts:

```text
row_id
family
spelling_id
production

canonical:
  status = canonical | compatibility_only | reserved | rejected
  normalization_mode
  normalized_shape
  semantic_owner
  stable_reject_tag
  positive_fixture_ids
  negative_fixture_ids

compat2025:
  same required fields
```

The loader rejects a source row missing either profile contract. Generated
Rust/Python projections expand the source row into `(row_id, profile)` entries
for consumer compatibility. Parser support is corpus evidence generated after
execution, never a field in the authority source.

## ParseWitness

```text
row_id
profile
accepted
normalized_form = recursive parser-neutral syntax tree
stable_reject_tag
```

Witnesses exclude spans, source paths, parser-internal node names, and test
counts. The typed form recursively carries only normalized node kinds and
children; its canonical serialization is comparison evidence, not an AST dump.
`accepted = true` on a compatibility transport row means syntactic migration
transport only; `normalized_form.kind = CompatibilityTransport` prevents
semantic admission.

Rust and Hako adapters are independent projections into this witness. Neither
adapter nor its source AST/JSON is grammar authority.

### Hako corpus execution

The Hako adapter may execute multiple shared-corpus rows in one process so the
merged parser module is compiled once. Batch rows carry explicit profile,
source, and inventory context by index and reuse the same single-row observation
function. The batch runner may select rows, but it must not rewrite source,
translate reject tags, or own grammar expectations; those remain in the shared
corpus. Batched raw ProgramJSON remains non-authority evidence.

## Stable Reject Tags

```text
parser/compat_profile_required
parser/try_reserved
parser/throw_reserved
parser/try_compat_not_normalizable
parser/peek_legacy_replaced_by_match
parser/peek_compat_not_normalizable
parser/match_expected_canonical
parser/hako_record_fields_expected_canonical
parser/enum_match_duplicate_variant
parser/enum_match_non_exhaustive
parser/enum_match_unit_binding
parser/from_inheritance_legacy
parser/from_call_legacy
parser/from_compat_transport_only
parser/guard_expected_canonical
parser/guard_let_no_fallthrough_required
parser/registry_row_missing
parser/witness_missing
parser/witness_drift
parser/stable_reject_tag_missing
parser/profile_mismatch
```

Missing registry rows, witnesses, reject tags, profile agreement, or normalized
shape agreement fail fast. Warn-only drift and Canonical-to-Compat retry are
forbidden.

## Separator, list, and precedence convergence queue

Decision: accepted target; implementation is queued behind the active
MirBuilder lane. This section owns the order but does not grant execution
permission while `CURRENT_STATE.toml` selects another workstream.

```text
Decision:
  completed statements end at newline, `;`, `}`, or EOF; `;` always separates.
Source authority + canonical issuer:
  grammar registry/this contract issue syntax; each independent parser emits AST.
Non-authority:
  current Rust acceptance, skipped trivia, formatter output, or legacy fixtures.
Fail-fast boundary:
  reject before AST publication when a required separator/comma or RHS is absent.
Smallest next slice:
  LANGV1-PARSER-STATEMENT-SEPARATOR-R0, then comma, precedence, and docs sync.
Non-claims:
  no MirBuilder/backend change, broad parser rewrite, or weak/share semantic change.
```

Canonical separator rule:

- The Rust parser keeps newlines outside expression groups when the previous
  token can end an expression or statement and the next token does not
  continue it. `(...)`, `[...]`, and `%{...}` elide newlines. Other braces
  use the outer rule, even inside a group.
- `.`, `else`, `=>`, and `:` continue across a newline. `catch` and `cleanup`
  do so after `}`. A required opening `{` permits a newline at its grammar
  entry. A semicolon cannot continue an expression or join `}` with `else`.
- `return\n42` is rejected. `return 1; -2` has two statements when semicolons
  are enabled. With semicolons disabled, `;` is a lexical error.
- A line-ending `>` or `>>` continues an expression. The type reader stops at
  the end of a complete type before the following declaration.

Execute these bounded rows serially:

1. `LANGV1-PARSER-STATEMENT-SEPARATOR-R0`: NL-1 classifies newlines once at the
   Rust parser entry. Token advancement consumes one token. NL-2 applies the
   same rules to the Hako parser and compares span-free ASTs.
2. `LANGV1-PARSER-COMMA-LISTS-R0`: require commas between array/map elements
   and call/new/method arguments; allow one trailing comma; reject `[1 2]`,
   `f(1 2)`, and `%{"a" => 1 "b" => 2}` before AST publication. Cover every
   expression-list owner in one finite inventory rather than fixing three
   examples independently.
3. `LANGV1-PARSER-PRECEDENCE-R0`: publish one high-to-low table and align both
   parsers and ParseWitness. Target order is unary, multiplicative, additive,
   shifts/range, relational, equality, bitwise AND/XOR/OR, `&&`, then `||`; all binary operators
   are left-associative except where a topic contract says otherwise, and
   comparison chaining is rejected. Remove the asymmetric `&&` RHS descent.
4. `LANGV1-PARSER-DOC-SYNC-R0`: in the same closeout as rows 1–3, reconcile
   `EBNF.md`, `statements.md`, and `quick-reference.md`; keep untyped `[]` as
   ordinary `AnyDefault` Array and describe compound assignment as one-time
   LHS evaluation, never textual `P = P + E` substitution.
5. `LANGV1-PARSER-PREFIX-PAREN-DIAGNOSTICS-R0`: after the grammar rows, keep
   intentional `weak x` versus `weak(x)` and future `share x` versus
   `share(x)` distinctions, but add stable targeted diagnostics, formatter
   rules, and paired examples. This row changes no ownership semantics.

Acceptance is measured by AST/ParseWitness shape, not runtime success. Each
implementation row updates its affected reference text in the same slice;
new per-example guards, compatibility aliases, or parser-global fallback are
forbidden.

## Authority Boundary

Authority:

```text
cross-cutting law = semantic-contract-charter.md
evaluation law = semantic-kernel.md
grammar contract = this document
structured grammar rows = grammar/language-v1-registry.toml after row admission
canonical production view = EBNF.md
```

Non-authority:

```text
Rust acceptance alone
Hako acceptance alone
both parsers agreeing without a registry row
legacy docs or training hints
source paths, use counts, route existence, or test counts
parser AST/JSON representation
```

## Rollout Order

1. Land the registry schema, four-family rows, ParseWitness schema, shared
   corpus, two adapters, and strict comparator without changing parser behavior.
2. Migrate Rust Canonical/Compat2025 acceptance to the accepted rows.
3. Migrate Hako Canonical/Compat2025 acceptance independently.
4. Enable strict live dual-parser conformance.
5. Expand the same registry exhaustively across the accepted v1 surface.
6. Generate reference/support views and close `LANGV1-GRAMMAR-001`.

Do not create one card per spelling, fixture, adapter, or rerun.

## Current Non-Claims

```text
grammar_registry_substrate = 1
ownership_grammar_rows = 3
canonical_default_activated = 0
compat2025_activated = 0
live_parse_witness_conformance = 0
parser_behavior_changed = 0
parser_sharing = 0
implicit_compat_fallback = 0
from_to_delegation_normalization = 0
runtime_backend_fallback = 0
type_contract_activation = 0
failure_model_change = 0
selfhost_claim = 0
```

`ownership_grammar_rows = 3` counts the `ownership` family rows in
`grammar/language-v1-registry.toml` as of 2026-11-05: `release_statement`,
`move_unary_expr` and `shared_constructor_expr` (rejected with
`parser/shared_constructor_retired` in both the Rust and the `.hako` parser).
`take`, `share`, `edit`, `copy` and `from` have no registry row.
`parser_sharing = 0` is unrelated to `Shared(...)`: it records that the Rust and
Hako parsers share no code.
