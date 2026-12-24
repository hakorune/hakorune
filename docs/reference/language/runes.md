# Rune Declaration Metadata

Status: current language reference.

`@rune` attaches declaration-local metadata to boxes, methods, functions,
constructors, interface methods, extern declarations, and other supported
declaration targets. Runes are not a second language and not a backend command
surface. They are source metadata transported into AST/MIR facts, where
verifiers, planners, diagnostics, and later backend-facing routes may consume
the derived facts.

## Basic Form

```hako
@rune Name
@rune Name(value)
@rune Name("string value")
```

Examples:

```hako
static box FastMath {
    @rune Inline(prefer)
    @rune Hint(hot)
    add1(x: i64): i64 {
        return x + 1
    }
}
```

```hako
static box AllocLeaf {
    @rune Inline(required)
    fastPath(size: i64): i64 {
        return size + 16
    }
}
```

Rune metadata is standard parser surface. Historical scripts may still set
`NYASH_FEATURES=rune`, but that flag is now a compatibility no-op rather than a
required gate. New examples should show `@rune`, not the legacy annotation
aliases.

## Canonical Families

| Family | Accepted values | Current meaning |
| --- | --- | --- |
| `Public` / `Internal` | no argument | Declaration visibility metadata. |
| `Inline(...)` | `prefer`, `avoid`, `required` | Canonical inline request family. |
| `Hint(...)` | `hot`, `cold` | Advisory tuning metadata. |
| `Contract(...)` | `pure`, `readonly`, `no_alloc`, `no_safepoint` | Verifier-backed or reserved contract metadata. |
| `CallableContract(...)` | accepted target: `query` | Non-repeatable whole-call behavioral obligation. Parser/resolver production 0. |
| `IntrinsicCandidate("...")` | non-empty string | Candidate intrinsic replacement identity. |
| `Profile(...)` | reserved names such as `allocator.fast` | Reserved/compat bundle names. New source should prefer primitive runes. |
| ABI/export rows | `FfiSafe`, `Symbol("...")`, `CallConv("c")`, `ReturnsOwned`, `FreeWith("...")` | ABI-facing metadata where supported by the target declaration. |

Source-level parameter/result ownership is defined by
`docs/reference/language/ownership.md`. `@rune Ownership(...)` must not replace
the callable Home ABI or explicit `share` contract, and `ReturnsOwned` is
foreign/core ABI metadata rather than the default Hakorune source-return
spelling.

`@rune Capability(...)` is not accepted parser surface yet. Capability facts
currently come from metadata-only `uses ...` rows where the relevant design card
explicitly owns them. Profile-derived capability bundles are parked unless a
future row reopens them.

`CallableContract(query)` is an accepted language target but is not parser-live
yet. It declares an exact receiver query: receiver reads are allowed, while
writes, Home transfer/escape, allocation, IO/FFI, Fault, suspension, and
non-local control are forbidden. Parameter/result types remain owned by the
method signature, and physical ABI remains downstream. See
[`callable-contracts.md`](callable-contracts.md).

## Inline Requests

Use `Inline(...)` for inline policy:

```hako
@rune Inline(prefer)    // best effort; unsupported shapes keep the call
@rune Inline(avoid)     // avoid soft inline
@rune Inline(required)  // fail fast unless verifier accepts the required shape
```

No rune means normal compiler policy. A future default automatic leaf inliner
is accepted with production activation 0; no `Inline(auto)` spelling is added.
`prefer` and `avoid` bias that policy, while `required` is the strict family.

`Inline(required)` is not just an optimization hint. It records a fail-fast
request and is checked against a narrow leaf-inline verifier shape:

```text
request=required
fallback=fail_fast
```

Current verification proves only the supported narrow callee shape. The parked
C-speed completion rows add an owner-branded exact callsite plan, run bounded
post-inline simplification after expansion, and then reject publication if an
admitted direct `Call` remains. Exported callee body presence is separate from
residual direct-call count.

Each implementation row must update this reference and the MIR/reference
support matrix in the same commit; `INLINE-REFERENCE-CLOSEOUT0-DOC0` is a final
parity audit, not deferred documentation work.

For supported small leaf bodies, the verifier may infer `no_alloc` /
`no_safepoint` from the MIR shape instead of
requiring source-visible `Contract(...)` rows. If verification fails, the
compiler must fail fast instead of silently keeping the call.

Supported v0 required-inline shapes are intentionally narrow. A small helper
that only writes fields on one stable receiver base may be accepted after body
verification. A mixed-base helper is not accepted just because it looks small:

```hako
helper(index, page, kind) {
    me.last_selected_index = index
    me.last_selected_page_id = page.page_id
    me.last_selected_kind = kind
    me.last_selected_page = page
    return 1
}
```

This shape reads a foreign object, writes receiver state, and may publish a
foreign handle. It belongs to a future publication recipe, not the generic
`Inline(required)` leaf verifier. The compiler now emits metadata-only
`EffectSummary` rows for this surface: receiver reads/writes, foreign
reads/writes, handle publications, nested calls, allocations, safepoints,
branches, and foreign-base count are classified before a narrow
`ReceiverSnapshotPublicationPlanV0` can be considered. This summary is
diagnostic only; it does not authorize inline or backend route changes.
`ReceiverSnapshotPublicationPlanV0` v0 is also diagnostic only. It accepts
scalar snapshot publication and the narrow foreign-handle publication shape
when the current user-box field store route needs no runtime barrier. Lowering
consumers remain disabled until a later row explicitly selects them.

## Contracts

`Contract(no_alloc)` and `Contract(no_safepoint)` are live narrow verifier rows.
They populate MIR `effect_plans`; the verifier consumes those plans rather than
letting a backend infer behavior from raw rune strings.

Multiple distinct `Contract(...)` runes may appear on the same declaration:

```hako
@rune Contract(no_alloc)
@rune Contract(no_safepoint)
```

Duplicate identical contract rows are rejected.

## Profiles

Profiles are reserved convenience bundles:

```hako
@rune Profile(allocator.fast)
```

The profile name is not a backend contract. v0 keeps source code on explicit
primitive runes such as `Inline(required)`; profile expansion is parked unless a
future row needs a repeated bundle. Backend route selection must not read
profile names directly.

Reserved profile names are documented in:

```text
docs/reference/mir/rune-profile-registry.md
```

## Build Gate Sugar

`@rune Gate(...)` is accepted as parser-local sugar for a single top-level
declaration:

```hako
@rune Gate(Build.test)
box Gated {
    value() { return 1 }
}
```

It desugars to the existing `gate` build conditional. This is not a normal
runtime rune family and is not stored as declaration metadata. The sugar is
intentionally top-level only; box members and ordinary statements must use the
explicit `gate` syntax instead.

## Compatibility Spellings

These spellings remain accepted during the migration window:

```text
@rune Ownership(borrowed|owned|shared) -> legacy/low-level metadata only
@hint(inline)              -> @rune Hint(inline) -> Inline(prefer)
@hint(noinline)            -> @rune Hint(noinline) -> Inline(avoid)
@contract(no_alloc)        -> @rune Contract(no_alloc)
@intrinsic_candidate("x")  -> @rune IntrinsicCandidate("x")
@rune Lowering(inline_required) -> Inline(required)
```

`@rune Ownership(...)` retires when all low-level/foreign metadata producers
use exact callable or boundary ABI carriers. It never substitutes for source
Home demand/result/share contracts while the compatibility row remains.

New code should use:

```hako
@rune Inline(prefer)
@rune Inline(avoid)
@rune Inline(required)
@rune Hint(hot)
@rune Hint(cold)
```

Use explicit contracts only when a row needs a source-visible obligation:

```hako
@rune Contract(no_alloc)
@rune Contract(no_safepoint)
```

`Hint(inline)` and `Hint(noinline)` are compatibility spellings only. `Hint`
stays canonical for `hot` / `cold`.

## Placement Rules

Rune metadata is declaration-local. It is allowed only on supported declaration
targets. It is not allowed on ordinary statements or expression blocks.

General rule:

```hako
@rune Inline(prefer)
functionName(): i64 {
    return 1
}
```

Not allowed:

```hako
functionName(): i64 {
    @rune Inline(prefer) // invalid: body-position rune
    return 1
}
```

Target support is intentionally narrow. ABI/export rows such as `FfiSafe`,
`Symbol`, `CallConv`, `ReturnsOwned`, and `FreeWith` are not accepted on all
declaration targets. Parser diagnostics should fail fast with the supported
target list.

## Consumer Boundary

Runes follow this path:

```text
source @rune
  -> declaration-local attrs.runes
  -> MIR metadata refresh
  -> facts / contracts / plans
  -> verifier / optimizer / diagnostics / backend-facing routes
```

Backends must not rediscover legality from raw rune strings, helper names,
profile names, app names, or owner names. They consume already-derived MIR
route and plan facts.

Once activated, `CallableContract` follows the stronger path documented in
`callable-contracts.md`: ordered method declaration -> declared semantic
contract -> body conformance -> target/call relation. It is never translated
directly from a raw rune string into backend policy.

## Related References

- `docs/reference/language/EBNF.md`
- `docs/reference/language/low-level-capabilities.md`
- `docs/reference/language/callable-contracts.md`
- `docs/reference/mir/hints.md`
- `docs/reference/mir/metadata-facts-ssot.md`
- `docs/reference/mir/rune-profile-registry.md`
- `docs/development/current/main/design/inline-plan-ssot.md`
