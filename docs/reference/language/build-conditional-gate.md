# Build Conditional `gate`

Status: Provisional reference
Decision: accepted-for-implementation-slices
Date: 2026-06-01

## Purpose

Hakorune uses AST-level build conditionals instead of C-style token
preprocessing.

Accepted direction:

```hako
gate Build.test {
    import "HakoTest"

    test resetToFresh_smoke() {
        ...
    }
} else {
    import "HakoReleaseHooks"
}
```

Rejected direction:

```text
#if / #else / #endif
#define
token paste
conditional partial syntax
```

`gate` is a build-time selector. It is not a runtime `if`, not a macro, and
not a Rune metadata row.

`gate` is a parser-contextual keyword. It is recognized only at build
conditional item heads, so existing ordinary identifiers named `gate` remain
valid in expressions and local bindings.

## Meaning

```text
if:
  runtime value branch

gate:
  build configuration branch
```

Inactive `gate` branches:

- are parsed
- may be formatted and inspected by tooling
- are not resolved
- are not typechecked
- do not produce MIR
- do not reach lowering

Syntax errors in inactive branches are still errors. Missing imports, missing
types, or backend-only names in inactive branches are not errors.

## Predicate Surface

`gate` predicates are a small build-configuration DSL. They are not ordinary
`.hako` expressions.

Accepted v0 predicate atoms:

```text
Build.test
Build.debug
Build.release
Feature("name")
Target.os == linux
Target.arch == x86_64
Backend.kind == c
```

Accepted combinators:

```text
not(...)
all(...)
any(...)
```

Policy:

- runtime values are not readable from `gate`
- function calls are not allowed, except the built-in predicate form
  `Feature("name")`
- environment variables are not read directly from source
- unknown features are compile errors, not silent false

Default parser configuration:

```text
Build.release=1
Build.test=0
Build.debug=0
Target.os=current host OS
Target.arch=current host arch
Backend.kind=unknown
known_features=[]
enabled_features=[]
```

Tooling/CLI integration may pass an explicit build config. Source files do not
read environment variables directly.

## Slice Order

### LANG-CFG-001: item/import level

Owner: parser + build-cfg prune before resolution.

Scope:

```text
program item
import / using
box declaration
static const table
test declaration when present
```

Acceptance:

```text
inactive_branch_mir_count=0
inactive_branch_lowering_count=0
unknown_feature_is_error=1
inactive_import_not_resolved=1
```

### LANG-CFG-002: member level

Scope:

```text
box member declarations
method declarations
stored fields
```

Constraint:

Public ABI/layout changes behind `gate` are rejected by default unless the
branch pair preserves the same public signature. In v0, member-level `gate`
is only accepted inside box bodies for declaration members, and paired
branches must match on declaration surface before the selected branch is
merged into the box layout.

Example:

```hako
box ChoiceBox {
    gate Build.test {
        value: i64
        choose() { return 1 }
    } else {
        value: i64
        choose() { return 2 }
    }
}
```

The branch bodies above are allowed because their declaration signatures are
identical. Bodies may differ; field/method surface may not.

Static box bodies ([ADR-006](../../development/adr/adr-006-static-box-holds-only-static-methods.md), maintainer decision 2026-11-26): a static box holds
only static methods, so a member-level `gate` there can only select methods.
ADR-006 records that form as a later extension; its exact rule is undecided.
The proposal is to share this LANG-CFG-002 rule: check both branches as
syntax, require a same-signature pair for a non-empty public surface, and
register the selected method. It is not built: the current parser rejects a
member-level `gate` inside a static box body (today reported as
`decl/static-box-state`). Top-level `gate` items are unchanged.

### LANG-CFG-005: statement level

Scope:

```text
method body statement blocks
```

Use case:

```hako
resetToFresh() {
    ...

    gate Build.test {
        me.test_reset_count = me.test_reset_count + 1
    }
}
```

Statement-level `gate` is intentionally later than item/member level because
it touches MIR construction and control-flow shape.

### LANG-CFG-006: optional Rune sugar

`@rune Gate(...)` is accepted as single-declaration sugar only on top-level
declarations:

```hako
@rune Gate(Build.test)
test resetToFresh_smoke() {
    ...
}
```

It desugars to:

```hako
gate Build.test {
    test resetToFresh_smoke() {
        ...
    }
}
```

`gate` remains the semantic owner. This sugar is parser-local and does not
become a stored rune metadata family. It is intentionally not accepted on box
members or ordinary statements.

## Style Rules

- Prefer separate test modules for large test-only code.
- Use `gate Build.test { ... }` for small grouped test-only declarations.
- Do not put test-only fields in allocator hot-core boxes unless a dedicated
  layout row accepts the public/private layout change.
- Do not use `gate` to hide production behavior changes inside hot paths.
- Do not use `gate` as an optimization knob. Fast paths must still be selected
  by facts/plans/proofs, not by source branch names.
- Observer counters may use `gate` only after their role is classified:
  proof/test payloads may move behind `Build.test`, diagnostic-only payloads may
  move behind a declared feature predicate, and public semantics must remain
  available in production builds. In particular, `gate` must not silently remove
  a public stats accessor or change a hot-core box layout.

## Predicate decision and inactive-subtree diagnostics

Decision: accepted for the I0-C parser postpass boundary (2026-08-09).

For the postpass-visible AST `gate` family, the parser creates one private
structural decision row for every AST `BuildGate` and evaluates each predicate
exactly once before pruning. This includes a predicate inside a structurally
inactive branch. An unknown feature or unsupported predicate key is therefore
a compile error even when its branch is not selected; it is never silently
treated as false.

The same decision rows feed AST pruning, top-level source-path survival, and
the explain projection. Explain counters retain the v0 compatibility view and
count only reachable rows, while inactive rows remain available for complete
coverage and diagnostics. No consumer evaluates a predicate a second time.

This postpass decision set does not include member-level gate groups: those
are selected during Box member parsing and remain governed by the existing
same-public-signature rule. It also does not change the separate grammar-
evidence parser demand.

I0-C-S0 implementation receipt (2026-08-09): parser-private decision-set
issuance is landed and does not change the public language surface. Every
postpass-visible AST gate is aligned with one parser-issued observation; nested
predicate configuration is validated even under inactive branches, and each
top-level predicate is evaluated once.

Projection I0 receipt (2026-08-09): one parser-private structural walker now
consumes the shared decision set for prune, top-level source-path survival, and
explain capture. It validates brand, coordinate, predicate/span, reachability,
and source-record identity; traverses inactive branches for coverage; and never
re-evaluates a predicate. The public explain wrapper uses the same postpass
coordinator. No language surface or member-level gate rule changes here.

Structural statement-level gates inside method/function bodies are covered by
the same decision rows but are not top-level source-ledger entries. They carry
no top-level source identity and therefore produce no source selection receipt;
only `TopLevelItem` observations can produce resolver-grade receipts. This
scope correction keeps AST decision coverage separate from source authority and
is covered by the 12-case BuildCfg regression gate.

The broad postpass FINAL row is a caller-zero retirement proof. Grammar
evidence remains a separate demand, and the explicit AST-only compatibility arm
is not a fallback. A top-level no-else source gate still needs an explicit
typed receipt decision; it must never be silently represented as `Else`.

FINAL D0 typed receipt decision (2026-08-09): the semantic decision outcome
`BuildGateSelectionOutcomeV1::{Then, Else, NoElse}` is the receipt's selected
outcome. `SourceBuildGateBranchV1::{Then, Else}` remains the source/Box path
segment type. A top-level no-else gate emits one source record and one
`NoElse` receipt, but no child path; source-seal survival accepts only exact
Then/Then or Else/Else path/selection matches. Receipt omission, registration
delay, `Option<Then|Else>`, and `NoElse -> Else` conversion are forbidden.
Decision evaluation and explain semantics remain unchanged.

## Explain Report

Build conditional pruning should expose a compact report:

```text
output_contract=hakorune-build-cfg-explain-v0
build_mode=test
target_os=linux
target_arch=x86_64
backend=c

conditional_group_count=...
active_branch_count=...
inactive_branch_count=...
inactive_branch_mir_count=0
summary=ok
```
