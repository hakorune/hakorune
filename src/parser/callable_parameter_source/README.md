# Callable parameter source

This directory is the parser-side physical owner for callable parameter source
syntax. It exists so the transfer-source catalog can grow without adding a
second authority to the near-limit `source_seal.rs` or mixing parameter
semantics into the general resolver handoff.

Current I0 boundary:

- `parse_product.rs` co-issues the neutral `ParamDecl` projection and one-shot
  parameter source rows from the same parse;
- `session.rs` binds those rows to the parser invocation and exact direct
  Box-method source site, rejecting foreign/duplicate/partial coverage;
- `catalog.rs` owns the complete non-Clone static/instance sibling catalog;
- `product.rs` pairs the completed total parser postpass with a total
  `Complete | SelectedBuildGateUnsupported` parameter-source disposition and
  moves the pair atomically into the retained source owner;
- `retained.rs` keeps the completed postpass and complete catalog non-Clone
  and non-splittable until one consuming callback-scoped declaration loan;
- `syntax_loan.rs` consumes that pair into one callback-scoped exact
  declaration loan using only sealed statement/inventory placement; the loan
  cannot escape and never searches by name;
- `model.rs` owns the closed `Ordinary | Take | Edit` parameter vocabulary and separate receiver modes, explicit
  `Absent | Explicit` type syntax, declaration kind, and exact ordinals. Explicit
  parameters and declared results retain the common frontend `TypeReferenceV1`
  (Name/Apply/Array/Nullable) beside the unchanged legacy spelling; consumers
  do not recover Shared or nullable types by stripping their source names;
- same-line typed `take`/`edit` and method-head `edit`/`take` retain the
  original transfer through the final semantic source and resolved batch. The
  common contract issuer rejects Edit parameters with `UnsupportedTransfer` and
  receiver modes with `UnsupportedReceiverTransfer`, including zero parameters.
  Existing bounded Take execution remains unchanged;
- AST-only/raw/reference source-plan/compatibility extraction and incomplete
  catalog disposition reject modified declarations before its declaration can be erased.

## Ordinary module source-row I0

`script_source_authority/module_rows.rs` owns the bounded parser-only module
row product. `ParserNormalModuleSourceAuthorityIssuerV1::issue_once` is its
sole issuer and is called once from the existing normal-program source
authority boundary. It co-seals the already-issued parser invocation, one
ordinary top-level `Box` source seal, one direct instance-method catalog row,
and the exact callable source path.

The current cohort is deliberately narrow: one ordinary `Box`, one direct
instance method, ordinary parameter transfer, and no static/interface/record
or generated/build-gate rows. The product is non-`Clone`, has no public
constructor, does not rescan the AST, and issues no request, resolver fact,
Recipe, Join, MIR, Builder effect, fallback, or production route.

Static `Box`/`Main.main` is not reclassified here. If the existing ordinary
source seal is absent, the module-row disposition remains typed
`Incomplete(BoxSourceSealMissing)` until the separate static-parent source
authority design is accepted. That keeps missing authority distinct from an
ordinary row and prevents name-based `Main` admission.

## Composite preservation I0

`composite_source/` is the parser-owned preservation owner for the first
bounded Script composite cohort. `ParserCompositeSourceIssuerV1` is called once
inside `ParsedProgramWithCallableParameterSourceV1::new`; its non-`Clone`
`ParserCompositeSourcePreservationV1` token co-seals one non-`Main`, non-sync
static Box method with one final root MethodCall and its terminal form
(`FinalSequence`; a Script-root `return` is outside the cohort and Resolve
refuses it as A46).

The token stores only parser witness, declaration/source placement, result
syntax, receiver syntax, ordered argument coverage, and the call-result/terminal
relation. It stores no `ASTNode`, `Span`, pointer, MIR, target, candidate, A/C,
Recipe, or Builder state. Receiver names and ordinals are diagnostic/coverage
inputs, never pairing keys. Parser witness is the primary identity and the
source site is the exact placement evidence.

The disposition is total and non-`Option`: `Ready`, `OutsideBoundedCohort`,
`SourceAuthorityUnavailable`, `Incomplete`, or `IntegrityInvalid`. A `Ready`
token cannot be discarded by the legacy consuming syntax/retained-source
helpers. It moves through the normal callable source owner and is validated by
the transform guard before the final source can exist. No target/result lookup
or semantic candidate is issued here.

The optional declared-type spelling is transported as borrowed syntax for the
downstream callable-parameter contract issuer. This parser owner does not
classify ABI, HomeDemand, Recipe, MIR, or backend meaning.

The catalog is deliberately not part of `ParserBoxSourceSealV1`: static Boxes
remain on the total postpass compatibility arm while sharing the same parser
brand/Box path/source-member cursor. Inventory ordinal, method name, Box name,
arity, raw strings, and the cloneable AST are not source identity. Selected
build gates, interfaces, constructors, generated methods, top-level functions,
and Lambdas remain outside this I0.

Each declaration retains two deliberately different coordinates:

```text
source member ordinal
  = parser source identity; fields and other members participate

method inventory ordinal
  = descriptive placement receipt; method inventory lookup only
```

Session duplicate detection compares the complete parser-owned
`SourceBoxMethodSiteV1`, including its selected-gate branch path.  The lossy
pair `(root statement ordinal, source member ordinal)` is diagnostic-only and
must not collapse distinct branch declarations before postpass selection.
This does not admit selected gates into the legacy parameter catalog: its
finalizer still rejects that cohort until the complete callable source owner
lands.

The placement receipt comes from the same explicit-method commit. It must
never replace the source site as identity or authorize name-based repair. Its
only downstream purpose is to let a parser-owned loan locate the already
committed declaration without reconstructing source order.

The retained source keeps the completed parser postpass and parameter catalog
together. Its sole consuming scoped loan validates Box kind, explicit/direct
provenance, method identity, parameter order/name/type coverage, and static
mode before lending syntax. No AST reference can escape, no second loan is
available, and there is no AST/catalog `into_parts` surface.

The older consuming callback remains only for the already-landed standalone
parameter-contract path. It retires when the contract becomes a borrowed projection
of `VerifiedResolvedCallableSemanticBatchV1`; new semantic owners must use the
retained source instead of consuming and independently resolving the catalog.

## Static parent source I0

`static_box_source.rs` is a separate parser-owned source authority for a finite
same-brand set of top-level static `Box` parents and their direct static
methods. The parser opens one `OpenParserStaticBoxSourceTransactionV1` per
parent, records every member through the same parser-branded member cursor, and
moves the prepared parent rows into one postpass source session. Fields,
init/static-init members, build-gate paths, mixed programs, and empty parents
remain explicit `Outside`/typed terminal states; they are never omitted or
defaulted. Multiple direct methods and multiple same-brand parents share one
set seal, while each parent, member site, and callable identity remains an
independent relation inside that seal.

The `method` member modifier is consumed by the static member loop before this
boundary: `method name(...)` produces exactly one `DirectMethod` row under
`name`, and a `method` identifier without a following `name (` head keeps its
field classification instead of minting a phantom member.

`ParserStaticBoxParentSourceAuthorityIssuerV1::issue_once` is the sole issuer.
It runs once in `finish_total_s0`, co-sealing the prepared parent set with the
existing same-invocation direct static callable rows. It rejects foreign or
duplicate parent paths, unsupported members, duplicate callable identities or
coordinates, missing callable rows, and mismatched parent/member coverage. The
direct declarations' opaque `CallableDeclarationAnchorV1` values remain owned
by the callable-source session; static member rows store only comparison-only
`CallableDeclarationIdentityV1` values. Brand, exact Box path, and member site
remain coverage/integrity evidence rather than replacement pairing keys. The
resulting `Ready | Outside | SourceAuthorityUnavailable | Incomplete |
IntegrityInvalid` disposition is stored as a sibling field on
`CompletedParserPostpassV1`; it is not an ordinary `ParserBoxSourceSealV1`,
`SourceSealedOrdinary` row, resolver fact, entry selection, Builder input,
Recipe, Join, MIR, or fallback. The later callable-parameter product moves
this completed sibling and the parameter catalog together; it does not
re-scan or reissue the relation.

The admitted no-import pure-Script cohort has a separate parser-only row owner:
`script_source_rows.rs` issues one exhaustive `ProgramBody`/declaration/Brand
syntax snapshot and `script_source_rows_model.rs` contains only its AST-free
payload types.  The front door co-seals those rows with the existing source
identity/profile/read-parse receipt in
`normal_file_vm_frontdoor/script_source_input.rs`.  `HandoffReady` is the only
published row product; compatibility, deferred, unavailable, incomplete, and
invalid states remain typed and never become an empty catalog.  The rows are
transported through source-plan classification only.  The canonical compiler
request still has no A consumer in this I0, so it must not reconstruct or
silently promote the parser rows; a later A slice owns that boundary.

The normal-file front door moves that Script-A sibling beside, but never into,
the total root owner. Canonical source planning binds the parser product to one
read/parse lineage in `SourcePlanBoundNormalCallableSourceV1`; Raw extraction
consumes the sibling and the root through one route-specific named issuer.
Selected-gate or other compatibility outcomes remain explicit and never
become an empty catalog.

This module issues no Home demand, receiver/result ABI, resolver BindingRef,
Recipe key, MIR value, fallback, or production activation. The next owner
retains this whole source, resolves its declarations exactly once, and owns the
only forest/projection batch used by normal-source and parameter-contract views.

## Normal source-plan seed retention I0

`normal_source_plan_seed.rs` is the bounded transport owner for the ordinary
postpass handoff. `OpenParserPostpassProductV1::finalize` is its sole issuer for
the current cell: it co-seals the parser-issued projected program slots with
the full prepared static-parent/member rows already owned by that invocation.
The accepted seed is non-`Clone` and stores no AST reference, semantic policy,
Recipe, Join, MIR, Builder effect, fallback, or compatibility retry.

The initial callable-source issuer borrows only the projected slot set for the
duration needed to create owned initial slots. The seed itself then moves
through `ParsedProgramWithSourceV1` into `CompletedParserPostpassV1`; it is not
split into parallel source products and no borrow is retained by the initial
source. Legacy AST/compatibility terminals explicitly call
`discard_unconnected()` until the total surface issuer consumes the seed.
`ParsedProgramWithCallableParameterSourceV1::new` now performs that one
consumption; no later owner may reissue the seed from AST syntax.

## Total normal-root execution and source-plan cutover C0

The production authority chain is:

```text
Parser SourceSurface
  -> total ParserNormalRootExecutionSourceV1
  -> exact final-transform preservation
  -> one Compiler SourcePlan
  -> one admitted RootExecutionInput
  -> Builder effect
```

`ParserNormalSourcePlanSurfaceIssuerV1::issue_once` is the sole observed-facts
issuer. Its `CompleteEmpty | CompleteRows` surface keeps every top-level row,
ordinary/static Box observation, direct callable identity, and complete member
coverage under one parser invocation. `ParserNormalRootExecutionIssuerV1`
consumes that surface once and co-seals only the total `App | ProgramRuntime`
relation. Its App relation retains the observed Main Box staticness as a fact;
the shared compiler policy, never Builder projection, turns a false value into
the existing typed `MainMustBeStatic` rejection. It does not issue
`Script | Main0 | CallableModule` policy, Recipe, Join, MIR, or Builder state.

The exact transform moves the same aggregate into
`ParserNormalRootExecutionPreservationV1`; it rejects foreign invocation,
cardinality, slot, or statement drift and never reconstructs the relation from
the transformed AST. Canonical source planning receives one opaque
`SourcePlanBoundNormalCallableSourceV1` and one consuming HRTB observation.
Only the `Ok` result of that observation moves into the internal
`AdmittedSourcePlanBoundNormalCallableSourceV1` syntax state; the raw bound
owner and every rejected state have no AST accessor. `NormalSourcePlanClassifierV1::seal_parser_bound`
is the production policy entry; the AST inventory classifier remains
fixture-only.

Normal/default lowering consumes the preserved relation through
`NormalRootExecutionConsumerV1` before selected-normal Builder effects. Raw
source-backed extraction and explicit compatibility extraction have separate
named affine issuers. Only `PostpassNotSourceBacked` may issue the compatibility
closure; source-authority, incomplete, and integrity failures remain typed
terminal errors and never retry Raw or compatibility.

The retired narrow `main_app_entry`, generic root disposition, and generic
parser handoff are not parallel authorities. Names and ordinals are syntax or
coverage data inside the parser-owned surface; they are not cross-product
pairing keys. The downstream `root_is_app_mode` field is a derived physical
projection pending its separate R0 retirement, not a source-role issuer.
