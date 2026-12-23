# Dynamic operators

Status: accepted language Decision; canonical semantic issuer and exact
source/Recipe lifecycle consumer landed; physical activation 0
Date: 2026-10-24

## Authority

Dynamic operator meaning is issued from ordinary operator syntax plus verified
operand semantic classes. It is not inferred from Recipe `Dynamic`, a runtime
tag, provider, selector, VM branch, `MirType`, or physical emitter.

The canonical target contract is:

```text
DynamicAdd(Dynamic, I64):
  effect      = OpaqueObservable
  ordering    = SynchronousNonDetached
  suspension  = MaySuspend
  control     = ExpressionBounded
  operands    = BorrowedNoEscapeForOperation
  outcome     = Normal(SelfContainedNonAliasingDynamicCarrier)
              | Fault(TypeError)
  lifecycle   = EndExactlyOnceUnlessForwarded on Normal only

DynamicSub(Dynamic, I64):
  same effect/order/suspension/control/operand law
  the Dynamic operand must contain a signed I64; subtraction wraps at 64 bits
  outcome     = Normal(SelfContainedNonAliasingDynamicCarrier) | Fault(TypeError)
  lifecycle   = EndExactlyOnceUnlessForwarded on Normal only
  the input carrier remains live on both outcomes

DynamicGreater(Dynamic, I64):
  same effect/order/suspension/control/operand law
  the Dynamic operand must contain a signed I64
  outcome     = Normal(TrivialBool) | Fault(TypeError)
  lifecycle   = none

DynamicLess(Dynamic, Dynamic|I64):
  same effect/order/suspension/control/operand law
  outcome     = Normal(TrivialBool) | Fault(TypeError)
  lifecycle   = none

DynamicTruthy(Dynamic):
  a Dynamic value in a Boolean context: an `if` condition, or an operand of
  `and`, `or` or `not` inside one (the meaning is types.md section 3)
  the operand is borrowed; its owner still ends it exactly once, on Fault too
  outcome     = Normal(TrivialBool) | Fault(TypeError) for null and for a
                value with no truth
  lifecycle   = none
  one runtime owner: `nyash.dynamic.checked_truthy_v1`
  not yet accepted: a value used this way inside a source Loop

DynamicLess(I64, Dynamic):
  same effect/order/suspension/control/operand law
  outcome     = Normal(TrivialBool) | Fault(TypeError)
  lifecycle   = none

DynamicLessEqual/DynamicGreaterEqual(Dynamic, I64):
DynamicGreater/DynamicLessEqual/DynamicGreaterEqual(I64, Dynamic):
  (maintainer Decision 2026-11-20; the meaning is types.md section 4.2)
  same effect/order/suspension/control/operand law
  the Dynamic operand must contain a signed I64
  operands are evaluated once each in source order; the source operator
  and operand order are kept (no rewriting `3 >= x` into `x <= 3`)
  outcome     = Normal(TrivialBool) | Fault(TypeError)
  lifecycle   = none

Dynamic/String comparison:
  Equal/NotEqual(Dynamic, String) | (String, Dynamic):
    Normal(TrivialBool); a well-formed non-String Dynamic tag compares unequal
    Fault only for a malformed carrier
    lifecycle = none
  Less/Greater/LessEqual/GreaterEqual(Dynamic, String) | (String, Dynamic):
    if the Dynamic tag is String, use the exact String comparison law;
    otherwise Fault(TypeError)
    Normal(TrivialBool) | Fault(TypeError); lifecycle = none
```

`SelfContainedNonAliasingDynamicCarrier` means that the published Normal
result is self-contained and is not a borrowed alias of either operand. This
is an operator-result relation, not a Home classification.

## Checked String concatenation

The operator issuer provides checked projections of String concatenation:
`Add(String, String)`, `Add(String, NormalInteger)`, and
`Add(String, Dynamic)`. `String` requires an exact source String proof;
`NormalInteger` requires the logical signed-integer proof; `Dynamic` requires
the original tag-preserving dynamic source carrier. It is never inferred from
an unclassified `Other` value or from a physical type alone. All operands are
evaluated in source order and borrowed without escape or mutation.

`Add(String, NormalInteger)` uses builtin signed decimal conversion and does
not invoke user-defined stringification. `Add(String, Dynamic)` follows the
per-tag runtime display contract in [types.md](types.md). Null/Void tags fault
with TypeError before publication; other admitted runtime tags produce an
independently owned immutable String result.

Normal produces an independently owned immutable String value. Reusing
immutable text storage is permitted; returning a borrowed operand's ownership
token as the result is not. The result owes exactly one End unless forwarded.
Fault produces no result or ownership transfer and does not mutate or rebind
operands. These envelopes retain the synchronous, expression-bounded,
potentially suspending, observable operation contract and TypeError boundary.
Other operand domains require their own checked projection.

Print borrows its argument without taking ownership. The enclosing expression
scope retains and ends produced String temporaries after their last use,
including cleanup when a later operand evaluation faults. String literals do
not acquire a temporary ownership obligation merely by being printed.

An exact String result representation alone proves neither this execution
contract nor cleanup. The String envelope does not activate a source, physical
or runtime consumer. The compatibility String-concat route and opaque
`DynamicAdd(Dynamic, I64)` remain separate execution contracts.

## Exact String comparisons

The same operator issuer provides `Equal`, `NotEqual`, `Less`, `Greater`,
`LessEqual` and `GreaterEqual` for exact `String/String` operands. This is the
checked projection of the existing String comparison semantics in
[types.md](types.md), not a Dynamic or Integer operand view.
Equality compares the exact Unicode scalar-value sequence. Ordering is
lexicographic over those sequences: compare the first unequal scalar value by
its numeric value, and place a proper prefix before the longer sequence.
Neither operation normalizes text or uses locale-specific collation.

Operands evaluate in source order and are borrowed without escape or mutation.
Normal publishes a TrivialBool with no result lifecycle. Comparing two live,
exact Strings has no source Fault and is NonSuspending: the comparison itself
has no allocation, dispatch or suspension point. Faults while producing an
operand remain that operand operation's responsibility. Detected malformed
physical descriptors or dead leases are InvalidContract, not a String TypeError.
The envelope keeps synchronous ordering, expression-bounded evaluation and
observability; NonSuspending does not permit moving a read across End or
changing operand order. This grants no Integer refinement and does not change
generic mixed-kind or null equality; those retain their own checked envelopes.

This semantic envelope alone does not admit a Text read or activate Bool,
Loop, ABI, runtime comparison or cleanup. Source correspondence, conditional
RHS reach, exact Text lifetime and both final consumers remain required.

## Exact Integer and Bool comparisons

The issuer distinguishes exact `I64/I64` operands from the checked
`NormalInteger/NormalInteger` view below. All six exact Integer comparisons,
and only `Equal`/`NotEqual` for exact `Bool/Bool`, return a Normal TrivialBool,
are NonSuspending and have NoSourceFault, with no result lifecycle. Operand
evaluation retains its own Faults, source order and borrowed access. Exactness
comes from source evidence; a tagged value or MIR storage type does not grant
this contract. The checked Integer view keeps TypeError and MaySuspend.

| Operand domain | Operators | Source Fault | Suspension |
|---|---|---|---|
| Exact I64/I64 | all six | none | NonSuspending |
| Exact Bool/Bool | Eq/Ne | none | NonSuspending |
| Exact String/String | all six | none | NonSuspending |
| Checked NormalInteger/NormalInteger | all six | TypeError before result | MaySuspend |
| Admitted borrowed Dynamic/null guard | Eq only | none; malformed transport is InvalidContract | NonSuspending |

## Dynamic equality with an exact scalar

Decision 30 admits `==` and `!=` between Dynamic and exact I64 or Bool,
in either operand order. Both operands evaluate once, from left to right.
A borrowed formal keeps its tag and payload. An owned return carrier stays
live under the holder's existing End obligation. They use the same equality
law from [types.md §4.3](types.md). Bool and I64 retain distinct kinds,
and a malformed transport or expired token fails the contract before producing
a Bool. Equality establishes no Integer refinement. The published `compare`
row carries one `contract` item naming Dynamic scalar equality and its
borrowed operand (`dynamic_scalar_equality_lhs` or `dynamic_scalar_equality_rhs`).

## Mixed Dynamic and String comparisons

The `types.md` comparison table also covers a tagged Dynamic value compared
with an exact source String, in either operand order. `Equal` and `NotEqual`
inspect a well-formed Dynamic tag: String values use the exact String content
law, while other well-formed tags return false/true respectively. They do not
raise TypeError for a well-formed non-String tag. Malformed carriers still
Fault before a result. Relational operators use the same String ordering when
the Dynamic tag is String and Fault with TypeError otherwise. These profiles
borrow both operands in source order and publish only TrivialBool; they create
no carrier lifecycle.

This is a source-class pair, not permission to infer String from a selector,
provider, caller, runtime tag, or MIR representation. The Dynamic operand
remains tagged through source admission; runtime tag inspection occurs only
inside the admitted comparison operation.

`Less(I64, Dynamic)` is the operand-order-complete sibling of
`Less(Dynamic, I64)`. It compares the exact signed integer on the left with
the Dynamic integer value on the right. A well-formed non-integer Dynamic
value Faults with `TypeError`; malformed carriers Fault before a result. Both
inputs remain borrowed and unchanged, and the result is a `TrivialBool` with
no carrier lifecycle. This preserves source operand order and does not rewrite
the expression or reinterpret a Dynamic carrier as an i64.

## Checked Integer comparisons

Decision (2026-10-07): the same profile-neutral operator issuer provides
`Greater(NormalInteger, NormalInteger)` and
`LessEqual(NormalInteger, NormalInteger)`. Both publish a TrivialBool Normal
result with no result lifecycle, borrow operands without escape, preserve
source operand order, and Fault before any result or operand mutation when
an operand cannot satisfy the logical signed-integer class. They retain the
existing synchronous, expression-bounded, potentially suspending envelope.

Decision (2026-10-10): the same issuer also provides
`GreaterEqual(NormalInteger, NormalInteger)` with those exact borrowed,
source-order, Normal, Fault and lifecycle laws. This issues only the semantic
envelope. It does not admit an opaque formal at `>=`, publish a CurrentOwner
condition call, or authorize transport. Raw MIR/physical `sge` spelling is
already present but cannot serve as source authority.

Successful evaluation establishes the Integer operand class on either Boolean
Normal outcome; truth of the comparison is a separate value fact. Fault grants
no refinement. Null equality and general Dynamic Less do not grant this
Integer fact. The envelope alone proves no source dominance, actual-argument
transport, Home, class, execution permission, or physical projection.

The existing `>` source profile remains in place. The `<=` contract is a
prerequisite for its exact source/physical correspondence, not permission to
extend the physical verifier to an unchecked operator whitelist. Source
admission must retain the original operator, root and condition site; final
validation must reject an operator changed between source and publication.
A dominated outgoing actual additionally requires the same stable origin and
checked comparison's Normal path. Those adapters remain separate work.

## Checked Integer multiplication

Decision (2026-10-09): the same canonical operator issuer provides
`Mul(NormalInteger, NormalInteger)`. It borrows operands in source order,
publishes a fresh NormalInteger with no borrowed identity or result lifecycle,
and retains the existing synchronous, expression-bounded, potentially suspending
envelope. An operand outside the Integer class Faults before any result, operand
mutation or rebind. This preserves the current I64 arithmetic policy; it grants
no exact-width checked-overflow or `usize` range proof.

Each borrowed operand requires its original stable origin and the SAME checked
comparison's Normal reach. A resolver-sealed immediate then/else branch and a
later statement in the same sequence are distinct reach witnesses; the condition
itself, unrelated branches and nested scopes gain no permission from spelling.
An Integer call child additionally retains the original canonical Static source.
Source reach and the envelope alone do not grant entry or execution: original
ordered operands, sole Mul append, FinishedBindings and independent physical
validation remain required. Add and outgoing-argument reach laws are unchanged.

## Published current-I64 scalar arithmetic

Decision (2026-10-12): source-accepted Integer Add, Mul and selected Sub in the
published current-I64 profile compute modulo 2^64, interpreted as a signed
two's-complement Integer. They publish a fresh Integer with no borrowed identity
or result lifecycle. Sub does not introduce an overflow Fault. This preserves
the existing published Add/Mul policy; it does not select exact-width checked
arithmetic or prove an unsigned field's range.

Selected Div retains its source preflight restriction to an original positive
Integer literal divisor. It computes the signed quotient truncated toward zero.
Zero and negative divisors are outside this profile, so division overflow at
MIN / -1 is excluded. No general Div or constant-expression evaluation is granted.

Decision (2026-12-15): the same rule holds for Integer Div and Mod, inside an
`if` or `loop` condition, outside one, and in a field write. An Integer Div or
Mod is written only when Resolve proves its divisor positive. The proof accepts two forms: an Integer literal,
and the exact Integer value of the current read of a Local. A zero or negative
divisor, and any divisor the proof does not cover (a formal, a Local changed
in a loop or joined across branches, a computed expression), is refused at
compile time with `[freeze:contract][scalar-original/divisor-unproven]`. No
run-time zero check or Fault is added. Mod computes the signed remainder of
the quotient truncated toward zero, so a nonzero result has the sign of the
dividend (`-7 % 3` is `-1`); its physical mapping is plain `srem i64`.
Float division is not under this Integer rule. Mixed Integer and Float
arithmetic follows the decision of 2026-12-15 in
[types.md](types.md) ("Mixed Integer and Float arithmetic"); until FL-2 an EXE
that would compute with a Float value is refused as unsupported.

Activation requires original source/operator/ordered-operand authority, exact
original and derived finished producers, and physical I64 operands. A tagged,
Bool or handle carrier is not an I64 operand for Sub/Div. Source evidence is
issued by the existing semantic owner and borrowed through the existing ledger;
IR spelling, an expected answer or an emitter whitelist cannot issue it.

The physical mapping is plain `sub i64` and `sdiv i64`, without `nsw`, `nuw` or
`exact`. Their arithmetic behavior is specified by the LLVM
[sub](https://llvm.org/docs/LangRef.html#sub-instruction) and
[sdiv](https://llvm.org/docs/LangRef.html#sdiv-instruction) contracts; those
contracts specify physical execution, not source admission. This Decision alone
does not authorize publication or claim native acceptance.

## Selected borrowed null equality (landed NULLCOMPARE-S0)

Decision (2026-10-03): the existing `dynamic_operator_contract` owner issues
the bounded equality envelope for an original borrowed tagged value and an
exact source `null` literal, in either source operand order. The first profile
admits a direct `if` condition with `==`; `!=` and general tagged equality
remain separate capabilities. This preserves the null/void value law in
`types.md`; it does not treat a Unit completion as an argument value.

For a well-formed carrier, equality returns TrivialBool: Null is true and
Integer, Bool and typed object are false. Integer zero and Bool false are not
null. Evaluation stays at the original source site in operand order, with no
allocation, provider dispatch, suspension, operand mutation or result lifecycle.
No semantic TypeError is introduced for the admitted non-null kinds. Missing
source authority and malformed transport remain contract failures.

The false successor proves only non-null; it proves neither Integer nor an
object class nor liveness. A formal field read additionally needs the complete
source-backed object-class view and BorrowForCall proof. The initial field
profile uses a terminating null arm and the existing surviving-path/intersection
rules, with invalidation on rebind and no lending into the null arm or Fault.

The MIR representation is `NullCompare`, selected from original source evidence
before physical operands are bound. It is a Bool READ with no source Fault or
suspension and no ownership transition. Nullable-field, nullable-result and
field-alias laws retain their own source evidence; this does not turn them into
tagged-Dynamic admission or broaden the Eq-only guard profile.

The physical projection is `borrowed_null_compare` with the original `lhs`,
`rhs`, Bool `dst` and `predicate: "eq"`; exactly one operand is the admitted
carrier and the other is an exact null producer. The final ABI owner compares
the kind with Null's tag, without reading the payload as Integer. Source and
final operand/use correspondence are required before publication.

NULLCOMPARE-S0 landed the full chain: source admission (exact `==`, direct
`if`, exact `null` sibling, either operand order), the `Equal(Dynamic, Null)`
envelope (`TrivialBool`, `NoSourceFault`, `NonSuspending`, no lifecycle obligation), the
per-admission null coverage verifier, the `borrowed_null_compare` wire
spelling, and physical validation/indexing/flow/emission executing through
the C lane. `!=`, non-null siblings, ambiguous operands and equality outside
a direct `if` keep the unchanged fail-closed artifact boundary; a `null`
actual argument remains the later NULLACTUAL slice.

## Normal and Fault

Normal publishes exactly the result described by the contract. A carrier
result must be forwarded to a verified destination or ended exactly once.

Fault:

```text
publishes no result
changes no operand lifecycle
performs no destination rebind
does not roll back earlier visible effects
does not retry or select another route
```

JoinSig describes only the Normal logical transfer. Fault authorization is an
external sibling catalog; Fault is not a Recipe value or Loop exit.

## Relation to Dynamic invocation

Dynamic invocation and Dynamic operators have different semantic envelopes.
They share only the neutral carrier lifecycle vocabulary:

```text
DynamicCarrierLifecycleObligationV1
  EndExactlyOnceUnlessForwarded
```

The invocation envelope cannot be reused to authorize an operator result, and
the operator envelope cannot authorize a call target or provider dispatch.

## Bounded compiler mapping

The current unchanged Dynamic Loop will eventually use the contract for:

```text
I5 DynamicAdd -> V9
  V9 is borrowed by I6 argument 1
  V9 ends after the I6 Normal/Fault outcome

I15 DynamicAdd -> V17
  V17 is forwarded through I16 into B0
  JoinSig Backedge carries B0=V17
```

These two mappings are now co-sealed from the complete non-splittable Dynamic
semantic program. V9 requires exact I6 argument ordinal 1 and ends only after
the invocation's Normal-or-Fault outcome. V17 requires exact I16
`WriteBinding(B0,V17)` plus exact JoinSig Backedge `B0=V17`, and is forwarded
only at the later rebind commit. The rebind Decision fixes commit-before-end,
but implementation remains closed until initial V1/B0 ingress is classified.
A plain parameter-derived borrowed ingress must not be ended merely because
later V17 replacements carry `EndExactlyOnceUnlessForwarded`.

## Activation boundary

The language Decision, profile-neutral issuer, and exact private V9/V17
lifecycle co-seal are live. Rebind and production activation remain zero.
Implementation order is:

```text
shared carrier vocabulary
-> operator semantic issuer
-> exact V9/V17 lifecycle co-seal
-> carrier ingress lifecycle Decision/I0
-> carrier rebind transaction I0
-> carrier flow and exit cleanup
-> physical execution
```

Narrow early activation (maintainer Decision 2026-11-20, MirBuilder blueprint
decision 24): a checked comparison may be physically executed before the
carrier rebind and flow stages when Resolve proves that each Dynamic operand
is a borrow of the original unannotated parameter for the whole operation,
with no rebind and no escape. The operand is still borrowed on both Normal and
Fault, and a failed check is a TypeError Fault at the comparison site.
Syntactic position (inside an `if`, inside a loop) never selects this path.
Other Dynamic operands keep the order above.

The borrowed-integer check covers `<`, `<=`, `>`, and `>=` in either
`Dynamic`/`I64` operand order at a proved original-formal read. The original
operator and operand order are preserved. A well-formed non-integer records
TypeError (reason 302) at the verified comparison site. A malformed
tag and payload violates the physical contract. The check acquires no carrier
token and leaves the operand borrowed.

Unsupported or incomplete source relations fail closed. There is no
name-based repair, runtime inference, retry, or fallback.

## Equality of two runtime-kinded values

`Equal` and `NotEqual` are admitted for two Dynamic operands only when the
source proves that each side can be nothing but String, Integer, Bool or
missing. The bare class pair `(Dynamic, Dynamic)` grants nothing, and ordering
is not part of this contract.

```text
order     = left operand once, then right operand once
operands  = borrowed; each stays live under its holder's End obligation
equal     = both missing, or the same kind with the same value (1 != true)
NotEqual  = the negation of the same decision
outcome   = Normal(TrivialBool); no TypeError; no End obligation of its own
```

A physical value that contradicts the source proof is an InvalidContract and
writes no result. Two Boxes compare by identity (`types.md` section 4.3) and are
not admitted through this contract.

## Checked Dynamic `+`

A `+` with a Dynamic side, whose left side is not a proven String, is decided at
run time. It is one checked operation, `dynamic_add`.

```text
order     = left operand once, then right operand once
operands  = borrowed; each stays live under its holder's End obligation
Integer + Integer = Integer addition (wraps on overflow)
String left       = concatenation; the right side is shown as in checked String `+`
otherwise         = TypeError (missing on either side, Integer + String, Bool)
Normal    = one independent owned carrier, ended exactly once
Fault     = no result and no rebind
```

A left side proven String keeps the checked String concatenation above and owns
a String. A fixed pair that can only be a TypeError with a String on the right
(`1 + "a"`) is refused at compile time as
`addition/operand-domain-unsupported`.
