# Same-module callable result representation

This module seals one bounded exact result-representation catalog from the
same-module callable declaration and source-target catalogs. The currently
admitted representations are exact `i64`, exact Bool, exact String on normal return, and
an exact nominal Box constructed by source.

The S0b substrate owns:

- one result disposition for every static declaration key;
- exact parameter ordinals required to be `i64` at an exact-`i64` call site;
- exact nominal Box identity for constructed-Box results;
- String normal-result propagation without termination or purity claims;
- exact source-site call-result evidence;
- bounded String receiver composition with generated Core result rows;
- deterministic construction-local dependency solving;
- explicit `Unavailable` reasons for valid but unsupported source.

The result catalog is lifetime-bound to the exact declaration and target
catalogs. Their pointer identity is co-validated before proof construction;
equal-looking canonical keys from a foreign catalog are not sufficient. A
same-module call row borrows its exact CUT0 target row and never clones it into
a second target authority.

At package issuance, consuming `into_source_rows` preserves the SAME solver's
function dispositions and call-site evidence. Borrowed construction and passive
owned projections share one generic evidence/row vocabulary. Only the sealed
target changes storage; Core manifest references, receiver facts and both caller
and callee dependency lists move unchanged. Borrowed-catalog duplicate checks
still require original target pointer identity. The package retains its catalog
brand and full source target inventory separately: instance callers may have a
static target and callee disposition without a static-solver call-site proof.
This preservation grants no executable argument, entry, cleanup or ABI permission.

For callable bodies with a lexical `Program`, the result proof reads the
resolver's original declaration, read and rebind sites from the same traversal
as the call inventory. At a scope exit it projects the resolver's declared
bindings out of the reaching representation facts. Return observations and
the remaining bindings follow the existing control flow. Lexical End and
Fault-edge cleanup stay with the existing lifecycle owner.

Canonical `SourcePathV1` is the only expression-site vocabulary. Nested call
arguments are proved child-before-parent. Required callee argument ordinals are
substituted through the caller's ordered facts, while non-required non-`i64`
arguments do not invalidate an otherwise exact result. Constructor arguments
are still traversed so nested exact call rows cannot disappear from coverage.
Only agreeing String or identical nominal Box results merge; mixed String,
Box classes and `i64` returns become `ConflictingReturnRepresentations` independent of source order.

The two ordinal lists remain separate. `callee_required_i64_arguments` is the
formal parameter contract retained in same-module static evidence. The call
row's `required_i64_arguments` is the caller-side dependency after substituting
the actual arguments (so a literal can make it empty). The source-bound
publication handoff carries the formal list under
`required_callee_i64_arguments`; it never reissues the caller-side dependency
as a physical or LoopBreak route requirement.

Qualified and current-owner `MethodCall` sites may consume the exact source
target catalog. A call without such a row may use only the bounded
`ExactStringOnSuccess` receiver fact together with one generated String Core
result row. Method spelling alone is never result authority. Bare
`FunctionCall` remains unavailable and is never target-guessed.

Pending dependency state is private to the monotone solver. Rows close in
canonical-key order until the construction is complete or stable; unresolved
direct or mutual cycles become `RecursiveDependency`. A final stable pass
seals call rows exactly once. No public mutable Pending row, declaration-order
dependency, callee-first lowering, retry, fallback, re-lowering, or SCC
inference is introduced.

This proof is representation-only. It does not claim call totality, purity,
termination, general String interpretation, Box subtyping/common-supertype
inference, parameter-dependent Box typing, or general recursive result inference. String-left Add can establish its own
normal-result class while preserving RHS traversal and the final recursive
call row; an unproved result cycle still becomes RecursiveDependency. It
stores no `ValueId`, `MirType`, Builder,
final MIR metadata, physical-symbol parsing, runtime tag, or HMI-specific fact.

The normal module lifecycle now projects both exact general
`SameModuleStatic` call-result rows and the older bounded exact-`i64` rows into
one `VerifiedStaticCallResultPublicationOwnerV1`. General evidence wins when
present; the same caller/site cannot receive both rows. The raw terminal
consumes a selected handoff once, requires a successful generic physical Call
receipt, and commits `MirType::Integer`, `MirType::String`, or the exact
`MirType::Box(class)` through the sole source-bound publisher. Its receipt
emitter suppresses the legacy signature annotation, so the two result
authorities cannot double-write the destination. Selected
missing/consumed/foreign source-keyed rows freeze; only genuinely unselected
source calls retain the ordinary terminal. The raw consumer supplies the
sealed caller/site key, never a target reconstructed from route strings.

At the package production boundary, that owner borrows the existing
source-backed callable catalog's physical selection together with its
declarations. A call from an explicitly omitted Closed-App Static caller
retains its exact source target but creates no Selected/TargetOnly physical
demand. Taking that omitted site rejects with TargetDispositionMissing;
retained caller rows still require one-shot consumption and empty finish.
The AllSource issuer is unchanged. Target membership alone never omits a
caller obligation, and source result/target evidence is not pruned.

This production connection does not add result inference, name lookup,
GenericLoop defaults, local-copy policy, Completion meaning, retry, fallback,
runtime behavior, backend behavior, or ownership behavior.

Cataloged static sites whose exact result is unavailable remain in the same
one-shot publication owner as `TargetOnly(target, reason)` rows. The reason is
one of the solver's explicit unavailable dispositions and is carried through
the source ingress. A TargetOnly row is consumed exactly once, must be drained
before `finish_empty`, and terminates before receiver or argument descent; it
never emits a physical Call and never falls through to compatibility lowering.

## String normal-result publication

The source normal-result contract is defined in
[`strings.md`](../../../docs/reference/language/strings.md#source-call-normal-result-proof).
This catalog and its existing general-result publication owner carry
ExactString using the same solver, brands, exact sites and final stable
call-row pass. Both operands of Add are visited even when the left proves
String. A pending local receiver stays pending until its callee result closes;
representation conflict on the RHS cannot invalidate a known String-left Add.
Incompatible duplicate call rows are catalog errors, so neither concatenation
nor discarded result contexts can swallow a source-ledger conflict. Generated StringValue Core rows, local and loop merges supply evidence;
unary minus and mixed returns must not pass a String fact through.

The existing publisher's projection is `MirType::String` on the completed MIR
Call destination. Its emission receipt is not runtime success or a String
ownership ABI. I64-only activation/Loop owners keep their present contracts;
executable String return admission is a separate required followup.

When an exact static source target has an unconditional `ExactString` result
but caller analysis issued no general call-result row, the same publication
owner projects an existing handoff directly from the branded catalogs. It
checks canonical caller/site/target membership and rejects foreign catalogs;
general rows always take precedence. No synthetic call-result row is issued.
The empty I64 ordinal requirement follows from unconditional String proof.
Full target inventory, nested TargetOnly rejection, one-shot consumption and
residual checking remain unchanged.

## SITE0 located legacy inputs

`located_legacy` borrows one canonical caller and its syntax only from a sealed
activation plan. It carries exact function-relative sites through the neutral
PATH0 role policy, but does not lower MIR, resolve targets, infer results, or
claim activation rows.

Located and unlocated syntax are distinct inputs. Synthetic syntax and every
descendant constructed from it remain unlocated; only a located expression can
expose an activation site. Production consumers remain zero through SITE0-L0.

### SUFFIX0 exact inactive body suffix

`LocatedLegacyBodySuffixV1` is a checked, non-raw carrier for one exact located
body slice and start index. The caller ledger classifies it positively as
either the exact first active row or a non-Clone inactive proof. Active is a
normal decision, never a caught proof error or retry boundary.

Suffix membership uses only the existing body-domain parent,
`SourceBodyKindV1::owned_item_index`, and the checked start index. It never
re-walks AST syntax, rebuilds source paths, reads spans or names, or mutates the
claim ledger. The unverified carrier exposes no statement slice; only the
inactive proof may provide the future read-only suffix view. SUFFIX0-S0 remains
disconnected from Builder, BLK0 routing, production roots, grammar, runtime,
and backend behavior.

Bool normal-result propagation uses the same catalog and publisher. Explicit
comparisons, logical operators and Bool literals issue ExactBool; mixed result
classes reject. The unconditional source-target projection covers String and
Bool when no general row exists. Composite loop source consumers admit exact
I64/Bool and preserve their source keys; direct I64-only routes stay unchanged.
Runtime short-circuit evaluation remains owned by existing condition lowering.

## Static exact-I64 requirement identity

`VerifiedStaticExactI64RequirementV1::catalog_identity` uses the existing
catalog allocation brand, matching its publication owner and handoff. Moving
the catalog value preserves identity; an independently issued catalog does not.
This identity query grants no activation or general call-result permission.
