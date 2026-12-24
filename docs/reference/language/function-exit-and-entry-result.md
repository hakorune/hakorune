# Function Exit and Entry-Result Semantics

Status: SSOT
Decision: accepted
Decision token: `FUNCTION-EXIT-SEMANTICS-prime-r1`
Date: 2026-07-25
Scope: Canonical callable completion, Script results, selected source-entry
results, and the target process-exit projection.

Related:

- `docs/reference/language/semantic-contract-charter.md`
- `docs/reference/language/semantic-kernel.md`
- `docs/reference/language/grammar-contract.md`
- `docs/reference/language/EBNF.md`
- `docs/reference/language/types.md`
- `docs/reference/language/failure-outcome-relations.md`
- `docs/reference/language/scope-exit-semantics.md`
- `docs/reference/language/block-expressions-and-map-literals.md`
- `docs/reference/language/repl.md`
- `docs/reference/architecture/llvm-harness.md`

## Purpose and Authority

This topic owns how an already-evaluated canonical Outcome crosses these
boundaries:

```text
expression / statement evaluation
  -> callable completion
  -> selected source-entry result
  -> process termination
  -> native OS status
```

It does not redefine the Outcome vocabulary. `Normal`, `Return`, `Break`,
`Continue`, and terminal `Fault` remain owned by `semantic-kernel.md` and
`failure-outcome-relations.md`. Typed Result-only `?` creates an ordinary
pending Return through the verified exit transaction; there is no separate
`RecoverableFailure` callable, source-entry, or process ABI.

It also does not make parser, MIR, runtime, or backend behavior normative.
Existing code and parity fixtures are implementation evidence. Where they
disagree with this topic, the difference is an explicit migration gap.

Implementation receipt (`CANONICAL-FUNCTION-FINISH-TERMINAL-R0`, 2026-08-07):
the three canonical V2 lowering profiles now share one typed function-local
finish terminal before DraftSeal. The non-V2 constructor is explicit
compatibility debt. This changes no source exit, Result, ABI, or backend
semantics; it only closes the internal CFG/SSA/PHI/Completion handoff.
The bounded prepare-design correction is closed; the current boundary is
caller-zero `LOOP-PHYSICAL-PREPARE-P0`.

The accepted target is:

```text
ordinary function/method fallthrough = ExplicitReturnOnly
source Main.main                     = ordinary method semantics
Script result                        = ScriptLastExpressionOrUnit
physical entry                       = source-result transport only
ny_main                              = process-exit projection ABI only
Legacy AnyStatement tail             = migration observation only
```

The selected ordinary-New implementation retains its admitted terminal source
relation in one finite internal enum and derives the final result projection
from it. This removes duplicate compiler storage; it neither admits additional
source expressions nor replaces Completion and physical-progress validation.
For ordinary Map-bearing declarations, the same issued terminal relation now
survives beside Completion in the existing result owner. Its absence supplies
no default result or cleanup proof and does not authorize callable execution.

## Canonical Unit Provenance

`Unit` is the successful no-useful-value result already defined by
`failure-outcome-relations.md`. An implementation may retain one of these
origins for diagnostics, conformance, or migration evidence:

```text
EmptyBody
ImplicitFallthrough
ExpressionStatementDiscard
PrintStatement
LocalStatement
AssignmentStatement
CompoundAssignmentStatement
ExplicitVoid
ExplicitNull
BareReturn
```

These origins are not distinct language values. Programs cannot branch on,
compare, store, or otherwise observe a Unit origin. The exact source relation
between `null` and `void` remains owned by `types.md`; this topic does not
silently create a second null policy.

## Ordinary Function and Method Boundary

Canonical ordinary functions and methods use
`ExplicitReturnOnly`.

```text
explicit `return expr` -> Return(Value) or Return(Unit)
bare `return`          -> Return(Unit)
ordinary fallthrough   -> Normal(Unit)
```

The last internal value produced by a statement lowerer is never callable
return authority. In particular, a value used while lowering `print`, a fresh
local binding, or an assignment publication does not become a return value
because it was produced last.

A constructor (`birth`) completes as Unit only — `Unit Birth has no result`
per `constructor-birth-new-lifecycle-ssot.md`. An explicit `return <value>`
inside `birth` is malformed source, not a discarded-value contract: spell the
early/terminal exit as `return void` (or bare `return` once that grammar row
is live), never `return <expr>`.

At the callable boundary:

```text
Normal(Unit)  -> FunctionResult::Unit
Return(Unit)  -> FunctionResult::Unit
Return(Value) -> FunctionResult::Value
Fault         -> propagate the final Fault
```

An ordinary expression statement evaluates its expression exactly once and
then discards the value, producing `Normal(Unit)` at the statement boundary.
Consequently, `Normal(Value)` must not escape a sealed ordinary callable
statement body. `Break` and `Continue` must be consumed by their loop boundary
and cannot cross the callable boundary.

### Cleanup and ownership

Callable completion consumes the final Outcome only after the cleanup law in
`semantic-kernel.md` and `scope-exit-semantics.md` has run. A cleanup Fault may
therefore replace a pending `Return` or `Normal` outcome.

Returning an available Home is terminal Home forwarding. It does not imply a
clone, an additional owner, or a second transfer spelling.

## `Main.main/0`

Source `Main.main/0` is an ordinary source method. Entry selection does not
give it an implicit-tail exception.

```hako
static box Main {
    main() {
        1
    }
}
```

The expression statement is evaluated and discarded; the method falls through
with Unit.

```hako
static box Main {
    main() {
        return 1
    }
}
```

The explicit return produces a source value result.

Long term, a selected source entry and a synthetic physical entry are separate
owners:

```text
source Main.main/0
  -> selected source-entry call
  -> synthetic physical entry transport
```

Inlining that call is permitted only as an optimization derived from the
sealed callable-exit contract. It cannot reclassify the source body's last
statement.

## Script Result

Script is reserved for the future REPL; a file holds declarations only ([file rule](repl.md#file-mode-a-file-holds-declarations-only)). The compiler refuses a Script in a file with `decl/top-level-statement`.
Script is an evaluation context, not an ordinary callable body. Its target source contract is:

```text
prelude statements*
optional final source expression
```

Only a final node classified by the source grammar as an expression supplies a
Script value. A final statement supplies Unit.
Select the tail from the program items remaining after [build gate selection and pruning](build-conditional-gate.md).
Only executable items participate in this selection. Declarations do not count toward the Script tail.

| Final source form | Script result |
| --- | --- |
| source-classified expression | `Value` |
| `print` statement | `Unit` |
| `local` statement | `Unit` |
| assignment statement | `Unit` |
| compound-assignment statement | `Unit` |
| no statement/expression | `Unit` |
| explicit `void` expression | `Unit` |

This classification is parser-neutral source authority. An AST implementation
name, Builder return value, `ValueId`, module symbol, or route name cannot
decide it. The REPL expression-versus-statement rule is supporting evidence,
not the Script contract owner.

The current canonical program grammar does not yet expose a dedicated
`script_tail` production. Parser/registry admission and the source projection
that seals this classification require a later activation row. Until then,
`ScriptLastExpressionOrUnit` is accepted target semantics, not permission for a
Builder to infer a tail from its last value.

## Statement Completion Table

| Source form | Ordinary function / `Main.main` | Script final position |
| --- | --- | --- |
| expression statement | evaluate, discard, `Normal(Unit)` | source-classified final expression may yield `Normal(Value)` |
| `print(expr)` | `Normal(Unit)` | `Normal(Unit)` |
| `local ...` | `Normal(Unit)` | `Normal(Unit)` |
| assignment | `Normal(Unit)` | `Normal(Unit)` |
| compound assignment | `Normal(Unit)` | `Normal(Unit)` |
| empty body | `Normal(Unit)` | `Normal(Unit)` |
| `void` | `Normal(Unit)` | `Normal(Unit)` |
| `return expr` | `Return(Value)` or `Return(Unit)` | rejected at Script root unless a later Script-control row accepts it |
| bare `return` | `Return(Unit)` | rejected at Script root unless a later Script-control row accepts it |

Parenthesized assignment is an expression only in the exact grammar profile
that admits the grouped-assignment expression. Bare assignment remains a
statement.

The target meaning of bare `return` is fixed above. Its canonical grammar
status must be reconciled between `EBNF.md`, `statements.md`, the grammar
registry, and both parsers before a new route relies on it. Current parser
acceptance alone is not grammar authority.

## Return Annotation and Physical Signature

An explicit return annotation `: T` is a source semantic contract owned by
`types.md`. It is not a `MirType` hint.

Omitting the annotation means an unannotated result contract:

```text
omitted annotation != declared Void contract
omitted annotation != source-level static type-inference contract
```

An unannotated function may use an explicit value return. `return null` is an
explicit value return carrying the null value — it is not a Unit origin —
so a function may mix `return <expr>` and `return null` in one return set
(the `T|Null` nullable-result idiom). An annotated non-Void function must not
reach a normal Unit fallthrough, bare return, or `return void`, and the
null-vs-annotation relation is deferred to the declared-type authority; the
completion layer only proves value presence. An explicit `: void` function
admits Unit fallthrough, bare return, `return void`, and `return null`
(null keeps the exact Void wire representation), but rejects a definite
non-Unit return value.

Physical signature planning may use a fresh verifier-backed proof derived from
the sealed declaration and explicit return sites. `MirType`, `value_types`,
last-lowered `ValueId`, route metadata, or homogeneous-looking Builder facts
alone are not semantic proof.

If a source result is valid but a backend lacks the required dynamic or
heterogeneous result carrier, that backend rejects before effects. Backend
capability cannot narrow the source-language contract and cannot trigger a
fallback.

### Existing implementation owners

Current narrow implementation evidence already includes:

```text
VerifiedFunctionCompletionV1
  = ExplicitReturn | ImplicitVoid

ReturnExitContract
  = active exact-numeric annotation enforcement on its supported route
```

A later implementation row must reuse or aggregate these owners. It must not
create a second callable-completion authority or a second annotation-contract
authority. The current verified completion slice is narrower than the full
target: broad nested, multiple-return, cleanup-bearing, and all-path coverage
remain separate capability rows.

The selected Cataloged package retention now keeps the original non-`Clone`
`VerifiedFunctionCompletionV1` and `DeclaredFunctionResultContractV1` in one
package-owned cohort after the exclusive S6C child consumes its seed.
Unannotated and `void` remain distinct source contracts even without a
physical header row. Any physical header is only a sparse borrowed projection
of that cohort and may expose the existing exact `i64` scalar; it does not
infer, clone, or reissue the result contract. This is transport evidence for
the accepted semantics, not a new ABI or Call-schema decision.

Selected C V4 projects an explicit `: usize` return contract onto the
existing i64 result carrier. It checks the final Normal return at its
callee source site after successful cleanup and before publishing the result.
The function declaration, contract row, and return site must agree in the
published program.
Fault reason 115 identifies a return contract violation. Detail 1 identifies
negative-to-unsigned, detail 2 out-of-range, and detail 3 runtime-type-mismatch
in `details[0]`. The signed value or actual runtime tag goes in `details[1]`.
A cleanup Fault retains its diagnostic.

### Selected borrowed I64 result projection

Decision (2026-10-03): accepted construction design; I64RESULT-S0 is landed.
An unannotated borrowed callee publishes an I64 result when its
source-result issuer proves every explicit value-return site Integer, and the
retained Completion corroborates the exact owner and complete exit-site set.
The landed slice admits the existing Integer-literal and exact-I64-formal
return vocabulary. Guarded scalar field returns require the later FIELDRESULT
slice and its independently issued field-read proof.

Declaration and executable result remain separate: Unannotated stays
Unannotated, its declaration-derived `result()` stays `None`, and the verified
call/terminal projection may carry I64. Explicit `: i64` still requires the
same source proof; explicit Void and other annotations do not acquire this
permission. `None` alone never proves Unannotated or an executable result.
Implicit/bare returns, missing or duplicate sites, mixed result classes and
uncorroborated projections reject. Local, discard, nested and direct-return
consumers borrow the same result relation; they do not issue another
Completion or restore a source annotation from a physical signature.

Construction order and acceptance belong to the
[task-4 card](../../development/current/main/investigations/mirbuilder-app-mimalloc-lite-opaque-checked-compare-task4-d0-2026-10-03.md).

## Source Entry and Physical Entry

Decision (2026-09-12): the bounded Generic G0 consumer preserves the source
parameter declarations from its co-sealed entry descriptors and the result
declaration from its retained Completion in the unpublished function metadata.
The existing declared-signature setter transports them; DraftSeal's parameter-
entry and return-exit issuers produce the executable carriers. Physical i64
receiver storage does not become a source i64 annotation. An absent result
annotation remains distinct from explicit Void and Annotated; a physical
Integer signature cannot restore a dropped declaration. Publication tests must
assert both declarations and carriers, including the return pair, because
downstream validation legitimately accepts an unannotated declaration's absence.

Entry selection produces a typed source-entry result:

```text
SourceEntryResult = Unit | Value | Fault
```

This notation is a boundary relation, not a replacement for the semantic
kernel's Outcome type.

The synthetic physical MIR entry has one role:

```text
selected source entry
  -> transport SourceEntryResult
```

It owns no independent source-language return rule and no OS exit-code policy.
Symbol `"main"`, arity, module name, or physical inventory cannot select source
semantics.

The repository does not yet implement this source-call/physical-thunk split on
every route. The rule above is accepted target architecture; physical-entry
activation remains zero in this decision.

## Target Process-Exit Projection

Source result and process termination are separate boundaries. Evaluation APIs,
the REPL, interpreters, embeddings, and test harnesses may preserve values that
are not valid process exit statuses.

The accepted target portable process profile is:

| Source-entry result | Target process projection |
| --- | --- |
| Unit / Void | exit status `0` |
| Integer in `0..=255` | exact status |
| Integer outside `0..=255` | `ExitCodeOutOfRange` Fault |
| Bool | `UnsupportedProcessResult(Bool)` Fault |
| Float | `UnsupportedProcessResult(Float)` Fault |
| String | `UnsupportedProcessResult(String)` Fault |
| Box / Array / Future / other value | `UnsupportedProcessResult(type)` Fault |
| final program Fault | diagnostic plus reserved process status `70` |

The [Fault ABI manifest](../../../spec/runtime/fault_abi_v1.toml) supplies the
reserved process status `70`. A Fault's reason and details remain in its
diagnostic. Parse errors, compile errors, CLI usage errors, and failures before
program execution remain owned by their respective CLI/runtime boundaries.

The `0..=255` range defines the accepted portable process profile. A native OS
adapter may have a wider host status representation, but it must not silently
change the portable result. Platform-specific policy requires a separately
named profile.

This target policy is not active in this decision.

```text
process_exit_projection_activation = 0
native_os_adapter_activation = 0
```

### `ny_main` target ABI

The target relation is:

```text
source entry
  -> physical entry: SourceEntryResult
  -> process projection: normalized status
  -> ny_main() -> i64: normalized status only
  -> native main: checked OS adaptation
```

Decision: the selected lifecycle native entry uses a distinct
`nyash_lifecycle_kernel` artifact. Its `main` invokes generated `ny_main` once
through the common kernel startup/flush owner, accepts `0..=255`, and maps an
out-of-contract status to 70 without handle decoding. This physical adapter
does not activate source-result projection or the still-pending V4 emitter.
The default `nyash_kernel/legacy-entry` retains compatibility behavior;
`lifecycle-core` and `legacy-entry` together are a compile-time error.

The lifecycle entry owner retains `.nyash.entry_abi.v1`, exactly 16 bytes:
ASCII `NYENTRY1`, little-endian u32 revision 1, u32 entry kind 1 (normalized i64).
Host selection requires exactly one supported record in the same archive as
the runtime layout descriptor and retains that archive through link. Missing,
duplicate, truncated or foreign records reject before emission. Filenames
cannot supply entry-ABI evidence. The core's Fault layout record is unchanged.

For the selected I64 lifecycle entry, Decision: the existing physical-input
issuer reserves one process-result diagnostic site after its checked-operation
sites in the same ordinal namespace. It is a root epilogue site, not a fabricated
MIR instruction. Direct physical JSON carries the required `process_result_site`.
The internal Fault ABI names reason 102 as `ExitCodeOutOfRange`, with
`details[0]` equal to the actual signed i64 and `details[1]` zero. After normal
Home cleanup, C checks the range; on failure it records that reason and wire
site, reports, disposes, and returns 70. InvalidContract from recording is not
a source Fault; report failure still requires disposal. This physical mapping
does not activate the pending V4 consumer or admit another result kind.

`ny_main` must not permanently multiplex a raw source Integer, generic object
handle, and normalized status in the same untagged `i64`.

Current routes still include Bool/Float result conversion, modulo or host
truncation, non-numeric-to-zero behavior, and positive-handle normalization.
`llvm-harness.md` documents the current compatibility ABI. These are migration
facts, not alternate canonical semantics.

The current process compatibility has a separate retirement identity:

```text
profile_name =
  LegacyRunnerExitProjectionV1

sunset_id =
  ENTRY-EXIT-CODE-COMPAT-SUNSET-001

owner of the retirement decision =
  ENTRY-RESULT-PROJECTION0-D0

sunset row =
  ENTRY-EXIT-CODE-COMPAT-RETIRE0-S0

retire_when =
  current VM/MIR-interpreter/LLVM/native projection inventory fixed
  + one shared ProcessExitProjectionV1 selected and implemented
  + required backend parity green
  + normalized-status-only ny_main green
  + modulo/Bool/non-numeric-zero/handle-heuristic compatibility callers zero
```

Its exact caller inventory and deletion evidence are fixed by the named D0
before the target process projection is activated.

## Legacy App Tail Observation

`AppLastValueOrVoid` and `LegacyAnyStatementValueOrUnit` are not canonical
function semantics.

The historical behavior may be observed under this private migration
vocabulary:

```text
observation_name    = RawLegacyAppAnyStatementTailParityV1
policy_label        = LegacyAnyStatementValueOrUnit
sunset_id           = RAW-BODY-RETURN-COMPAT-SUNSET-001
```

This is a parity oracle, not a source-language execution profile. It may retain
the exact historical observation in disconnected tests, but it has:

```text
canonical MIR admission = 0
BODY production consumer = 0
public ingress consumer = 0
runtime/backend consumer = 0
fallback authority = 0
```

Attempted semantic entry fails before physical effects. This preserves the
compatibility law in `semantic-contract-charter.md` and the
`compatibility_transport` boundary in `grammar-contract.md`: the same source
spelling cannot silently acquire a different callable result.

The observation has no promotion path under the accepted
`ExplicitReturnOnly` decision. Reopening it as canonical semantics requires a
new language decision.

```text
retirement owner = FUNCTION-EXIT-COMPAT-RETIRE0
sunset row       = RAW-BODY-RETURN-COMPAT-RETIRE0-S0

retire_when =
  Main / Script / physical-entry target accepted
  + process-projection parity green on required backends
  + normal-entry profile explicitly selected
  + LegacyAnyStatement canonical consumer zero
  + LegacyAnyStatement public production consumer zero
  + AppLastValueOrVoid symbol/caller zero
```

## Activation Boundary

This decision accepts target semantics and reclassifies historical parity. It
does not activate a new parser, Builder, runtime, backend, or public route.

```text
normative function-exit decision accepted       = 1
normative Script-result decision accepted       = 1
normative source/physical-entry split accepted  = 1

repo-wide F1 production activation              = 0
Script source-tail projection activation        = 0
physical source-entry thunk activation          = 0
process-exit projection activation              = 0
normalized-status-only ny_main activation       = 0
Legacy AnyStatement production consumer         = 0

normal-entry cutover                             = 0
JSON / Program(JSON v0) behavior change         = 0
executor / selfhost / fastmem activation        = 0
old Raw-chain retirement                        = 0
CUT0 activation                                 = 0
```

The first implementation work must inventory and relate the existing
`VerifiedFunctionCompletionV1` and `ReturnExitContract` owners before adding
new types. Broader control-flow coverage, Script tail classification, physical
entry transport, and process projection remain separate rows.

## Acceptance Record

```text
function_exit_semantics_owner_count = 1
ordinary_function_fallthrough = ExplicitReturnOnly
Main_main_uses_ordinary_function_semantics = 1
Script_result = ScriptLastExpressionOrUnit
physical_entry_owns_source_semantics = 0
ny_main_owns_source_semantics = 0
Legacy_AnyStatement_is_canonical = 0
Outcome_redefined_by_this_topic = 0
process_policy_activated = 0
```

## Selected lifecycle V4 execution checkpoint

The bounded Pair C consumer applies the existing I64 entry policy after Home
cleanup. Out-of-range values record reason 102 at the issued process-result
site with `{actual_i64, 0}`, then report/dispose and return 70. InvalidContract
never follows the source Fault/report edge. Birth borrows the root frame;
failed root initialization does not dispose uninitialized storage. A reporting
failure still disposes the valid frame.

The physical execution test is
`lang/c-abi/tests/published_lifecycle_v4_execution_test.py`; it checks the real
lifecycle archive with linker wrappers. Its range mutations do not admit new
source families. Rust host cutover and generic policy activation remain separate
from this C consumer evidence.

Host integration audit found that raw-i64 physical execution did not discharge
unannotated Birth formal obligations. V2 now binds exact Unannotated declarations
to retained Integer/Bool actuals and V4 performs the kind check at each i64 store.
Other declaration/actual kinds remain unavailable, including Local without an
initializer-kind issuer. A source disposition is never promoted wholesale. The retained compiled-entry contract remains available
for diagnostics; its existence is not permission to issue executable input.

Per-New actual retention preserves source argument kind and its already-checked
emitted value correspondence in the existing root handoff. Sharing a Birth
definition does not merge its call arguments or specialize its formal types.
Local remains Local until its value-kind authority exists. Retention alone is
not execution permission; the v2 physical binding and V4 consumer are required.

Compiled-entry must likewise retain each existing Birth formal contract in full.
An availability disposition alone cannot distinguish declarations and use
requirements. The receiver has no source formal declaration; retained contracts
do not discharge missing representation or authorize physical execution.
