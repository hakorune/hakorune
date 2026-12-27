# Hakorune MIR Instruction Set (Canonical SSOT)

Status: Canonical (Source of Truth) — transitioning
Last Updated: 2026-11-11

この文書はHakoruneのMIR命令セットの唯一の参照だよ。
`src/mir/contracts/backend_core_ops.rs` の ledger と、この文書の機械可読カウントが一致することを SSOT 契約とする。
Core-26 / Core-15 / Core-14 は運用プロファイル（目標）で、実装語彙（kept/removed）とは別軸。

Primary implementation pointers:

- `src/mir/instruction.rs` — canonical enum shape
- `src/mir/contracts/backend_core_ops.rs` — kept/removed ledger, backend allowlists, doc-sync tests
- `src/runner/mir_json_emit/mod.rs` — JSON metadata emission contract
- `docs/reference/mir/metadata-facts-ssot.md` — function metadata JSON SSOT
- `docs/reference/mir/route-diagnostics-vocabulary.md` — route diagnostic
  reason/proof vocabulary SSOT
- `docs/reference/mir/generic-loop-stage-matrix.md` — inspection-only Generic
  Loop V0/V1 stage/disposition evidence
- The matrix also records the closed D2-B4-S2A parsed nested-`IfThen`
  BindingRef carrier witness; it remains test-only and is not a production
  route or Recipe authority.
- The matrix also records the closed D3-S1-S1 parsed V1-only lexical-`Local`
  witness; its `has_body_local=false` frame flag is the separate
  LoopBreakBodyLocalFacts boundary, and it remains test-only.

注意: Debug/Safepointはビルドモードでの降格用メタ命令であり、コア命令数には数えない。
注意: KeepAlive/ReleaseStrong は lifecycle conformance のための命令（weak/hidden-root 対策）であり、Core-14/15 の最小コア数には数えない（ただし backend が実行する “実命令” である）。

## Map literal construction substrate

`NewBox { target: IntrinsicMap, args: [] }` allocates a literal Map without
name-based constructor resolution. `MapLiteralEntryWrite { receiver, key, value }`
has three ordered uses, no result, and conservative mutation plus IO effects.
The key is a String value; exact value representation belongs to the selected
physical frame owner, not the generic i64 register encoding.

The compiler cutover is in progress: MIR/Core and JSON transport do not grant
VM or selected-C execution. Literal source issuers retain their existing path
until the v2 frame and both C consumers are ready. See the
[collection construction design](../../development/current/main/design/collection-literal-construction-ssot.md#versioned-compiler-frame-decision).

## SSOT Ledger (machine-readable)

以下の行は CI/テストで参照する契約値（編集時は実装と同時更新）。

DOC_SYNC_MIR_KEPT_COUNT=61
DOC_SYNC_MIR_LOWERED_AWAY_COUNT=0
DOC_SYNC_MIR_REMOVED_COUNT=16
DOC_SYNC_MIR_VOCABULARY_COUNT=77
DOC_SYNC_MIR14_COUNT=13
DOC_SYNC_CORE26_COUNT=26

### Borrow-only String length

`StringLength { dst, value: StringInvokeOperand }` is a nonterminator READ.
It defines I64 Unicode code point count and accepts only StaticText,
OwnedString, BorrowedText and TextOperand. The shared Text read validation
checks current lifetime, exact borrowed-formal/Copy origin, definition order
and dominance; acquisition/transfer/End transitions remain with their existing
owners. The row carries no frame or Normal/Fault successor. Its printed name
is `string_length`; its selected v2 JSON has exactly `op`, `dst`, `value`.
The retired `StringInvokeOperation::Length` has no producer or reader.
See the [ABI](../abi/nyrt_c_abi_v0.md#selected-lifecycle-physical-program-v2).

`StringIndexOf { dst, value: StringInvokeOperand, needle: StringInvokeOperand }`
is a nonterminator READ with an I64 Unicode code-point result (empty needle 0,
not found -1). Each input must be StaticText, OwnedString, BorrowedText or
TextOperand and readable at this exact row. It borrows, never acquires or Ends,
and has no frame, site or Normal/Fault edges. It shares length's independent
Text/domain/liveness and I64-origin checks. Its printer is `string_index_of`;
selected v2 JSON has exactly `op`, `dst`, `value`, `needle`. Other String
operations retain their own Fault and cleanup edges.

`StringSearch { dst, value, needle, search }` shares the same borrowing and
lifetime checks as `StringIndexOf`. Forward and reverse searches return an
I64 code-point position or `-1`. Containment returns Bool. The v2 op names are
`string_index_of_from`, `string_last_index_of`, `string_last_index_of_from`,
and `string_contains`. The two position-taking forms carry an I64 `from`
operand in addition to `op`, `dst`, `value`, and `needle`.

`StringCompare { dst, op: CompareOp, left: StringInvokeOperand,
right: StringInvokeOperand }` is a nonterminator READ defining Bool. Both
operands have the same four Text representations and independent positional
liveness checks as length/search. Copy and every PHI incoming preserve its Bool
origin; it cannot serve as an I64, Text or ownership token. It acquires,
transfers and Ends nothing and has no frame, site or Normal/Fault edges. The
printer is `string_compare`; selected v2 JSON has exactly `op`, `dst`,
`comparison`, `left`, `right`. Checked String Compare remains a distinct Invoke
operation for mixed/null contracts.

### Borrow-only null observation

`NullCompare { dst, op: CompareOp, lhs, rhs }` is a nonterminator READ
producing Bool. Only Eq/Ne are valid; exactly one operand has a unique direct
`ConstValue::Null` definition. Source operand order is preserved. Zero, false
and Copy(null) cannot substitute for that sentinel. Available carrier values
must retain their actual ABI kind, dominance and borrowing/lifetime support.
It creates no frame, Normal/Fault edge, acquisition, transfer or End.

The printer is `null_compare`. Selected JSON remains `borrowed_null_compare`
with exactly `op`, `dst`, `lhs`, `rhs`, `predicate`; ordinary Compare always
projects to `compare`. Canonical publication rejects a remaining ordinary
Compare with a direct null operand. This representation grants no new source
capability: tagged null guards remain Eq-only; the existing field-alias law
keeps Eq/Ne. SSA may remap IDs or reuse an existing observation but cannot
rematerialize it through the ordinary Compare cloning arms. Unknown generic
MIR carriers still owe final ABI admission; the strict C kind/lease checks
remain unchanged.

### Owned String residence and Return handoff

`StringResidenceInstall { value, replaces, returning }` is an infallible WRITE
lifecycle instruction with no result or runtime call. With `returning: false`,
it moves the exact newest temporary pair into the newest Home, preserving SSA
identity and handle/token. Optional `replaces` retains the old Home until its End
attempt; Normal Ends it after child temporaries, while Fault unwinds new before
old. No other effect or installation may interrupt that pending replacement.

With `returning: true`, it instead holds one existing installed Home at its
original acquisition rank, with no replacement or live temporary. Normal cleanup
skips only that Home and transfers it through the exact String Return after all
siblings End. Fault still Ends it in original reverse acquisition order. Duplicate
hold, replacement, String borrow or Call while held is rejected. Presence creates
a source obligation: both final consumers and publication must retain the original
Return/initializer packet, unique physical event and finished binding. Neither
purpose grants source permission or widens generic VM/JSON backend admission.
The selected physical JSON omits `returning` for Local/rebind installs and includes
`"returning": true` for Return hold; native single-root admission rejects the latter.

For a source-backed ordinary Call with `OwnedString` result, the SAME Call
retains `text_argument_cleanup` in exact End order (newest to oldest). These
ValueIds are SSA dependencies, not additional actual arguments or permission to
borrow. The suffix must be the complete current argument-temporary tail. Normal
acquires the result below that tail; no String read, further Call or installation
may use it before every argument End succeeds. Call Fault acquires no result;
an argument-cleanup Fault Ends the remaining arguments, cancels that result,
then unwinds the prior expression temporaries and Homes. Empty suffix needs no
hold. Root Return hold remains the distinct existing-residence protocol above.
Selected indexed JSON carries the suffix on `ordinary_call`; native single-root
admission does not accept it. Both final consumers still demand the original
Call packet, source result and complete argument cleanup graph.

### Selected Script Array lifecycle (MIR cutover; runtime execution pending)

The selected Script Array physical cutover adds these operations to existing
`Invoke`: `IntrinsicArrayNew` (no operands, one Normal-only Array result),
`ArrayStateContractClaim { contract_id, array }` (Unit), and
`ArrayElementWrite { site_id, kind, producer, receiver, index, value }` (Unit).
Neither Unit operation embeds a destination or emits `InvokeNormalResult`.
This cohort uses only LiteralAppend/Literal/no-index writes; existing shared
write-kind vocabulary is not source acceptance permission.

`ArrayRead { site_id, dst, receiver, operation: Element { index } }` is the sole physical
owner of a `Callee::Method{ArrayBox, get}` site whose resolved receiver box
is `ArrayBox` — a pure `READ` surface call carried on a canonical instruction
(runtime delegation is the same `ArrayBox.get/1` surface; OOB keeps the
existing Null/strict-string behavior, no fault edge). Sites whose receiver
is not proven `ArrayBox` keep `call_method` and are unaffected.
Operation operands belong to `ArrayReadOperationV1`; generic use/rewrite/remap
visitors borrow its operand API. Element keeps the `array_element_read` JSON-v0
and lifecycle `array_get` wire forms and receiver/index semantics.
`ArrayRead { operation: Count }` has no index and yields i64 under canonical
ArrayLen/0 ArrayCount/PureRead law. Its checked field source retains the original
method and unique all-writer Birth provider loan. Lifecycle publication requires
the exact validated named-array read binding, then emits `array_length` with
`array,dst`; independent C validates the live field/provider before calling the
existing `nyash.array.slot_len_h`. Count adds no Home, End or Fault. It is not a
generic JSON-v0 instruction or native single-root whitelist admission.

`ArrayResidenceRelease { value }` is an ordinary non-pure WRITE instruction,
without result, FaultFrame operand or source-Fault successor. It consumes the
one native Array residence obligation named by the source/control binding.
Incomplete residence and committed Home remain different source responsibilities.
The native void release preserves an existing first Fault; no checked status is
invented. Other aliases/references can keep native storage alive after residence
retirement. This is neither alias-group ReleaseStrong nor ordinary-object
HomeRelease/ReclaimUnpublished, and it does not activate passive DestroyOwned.

The Script typed-array Recipe that once emitted this chain (one RootOwned frame,
Invoke/Normal results, reverse Home release at the root Return) was retired in
SR-1m with the Script-root `return` (A46); no Script lowering selects it now.
The physical vocabulary, structural verifier and metadata readers keep these
operations for their other producers and the fixed C inputs. Retirement record: [collection construction SSOT](../../development/current/main/design/collection-literal-construction-ssot.md#retired-script-array-retention-and-physical-mapping-sr-1m).

### Ordinary counted Array lifecycle

`IntrinsicArrayNew` with the shared `DirectCounted` placement yields an
`InvokeNormalResultKind::Array` with one strong share. The omitted placement
keeps the existing raw Array handle. For a counted Array, Copy transports
the reference and a successful `CountedBox(Retain)` acquires a separate
share. A PHI moves one share from its actual predecessor. Normal and Fault
both consume the operand of `CountedBox(Release)`. Only the last share
ends the private Array payload and frees the direct header.

Local initialization and reassignment use the same share acquisition as
ordinary counted Box. Reassignment evaluates its RHS once, installs the
new share on Normal, and releases the displaced share after installation.
A fault while acquiring the new share preserves the old value. The
lifecycle-v4 JSON uses the [selected physical program fields](../abi/nyrt_c_abi_v0.md#selected-lifecycle-physical-program-v2).

### Opaque Map lifecycle (physical contract)

Decision: `InvokeOperation::Map` groups New, PrepareKey(exact UTF-8),
InstallIndexed(exact object identity and Map/key/value operands), EndOutcome and
End. Normal result kind is derived once from the operation: Map, MapKey,
MapOutcome or no result for end. These are opaque physical references, never
source types or native host handles. The indexed type ID comes from the referenced
object layout, not from a name lookup or a second runtime payload registry.

For the existing direct-local cohort, entry values refer to already-acquired
ordinary Homes. Key's exclusive Normal landing projects it directly into install;
outcome's exclusive Normal landing projects it directly into end, even for NoOld.
Each temporary has exactly that one use; no Copy/Phi/Call/return/storage escape.
Map references may only serve install/end and must be ended on every acquired
path; live state must agree at joins and cycles are outside this cohort. Normal
projection/SSA checks and module object/destruction checks remain required.
This does not admit fresh/nested child evaluation or its key-cancellation edges.
Local placement may bind the same opaque result without emitting a Copy.
The caller must consume the existing exact initializer/binding relation; unused
aliases follow the lexical binding chain and create no additional Home. Physical
ValueId equality alone cannot authorize reuse. Ordinary local Copy and typed
Array placement contracts are unchanged.

The backend owns native init/disposal around each operation. Status0/1 follow
Normal/Fault: failed New/PrepareKey dispose unacquired storage; install consumes
and disposes key on both outcomes, and disposes Unissued outcome on Fault.
EndOutcome/End dispose after callbacks return on either outcome. Status2/unknown,
or failed native init/dispose, traps; do not guess ownership from InvalidContract.
An existing primary Fault does not change a successful end's returned status.
The full runtime ABI additionally supports explicit key cancellation; compiler
support for a child-Fault edge must use that contract before widening this cohort.

#### T2-alpha borrowed Map reads

`ArrayIndexMap { map, utf8, index } -> MapView` reads a checked Array residence
and writes a fresh caller-owned view descriptor. `MapGetText { map, utf8 } ->
TextView` consumes that descriptor and writes a byte pointer/length into the
child Map's owned UTF-8 payload. The descriptors carry no End authority and the
parent Map remains the sole cleanup owner. Normal initializes the output only;
missing, bounds, non-array, non-map, and non-text results record the named
105–110 Map Fault reasons. InvalidContract is reserved for malformed storage,
overlap, or descriptor state. This is a kernel/C ABI handoff slice only: source
admission, production caller cutover, OBJ execution, and legacy retirement are
separate obligations.

Finishing may concatenate recorded instruction sequences only across an original
Jump to a deleted sole-predecessor block. The lifecycle owner uses one physical
correspondence for validation, InvokeNormalResult origins and artifact coverage;
Normal/Fault identity and external ingress remain fixed. Compiled-entry cleanup
coordinates include End and EndOutcome at their final physical positions.
The comparison permits DCE omission of unrecorded Const only when their original
definition is unique and unused and no finished use appears; recorded operations
and all remaining instruction order stay exact.

These MIR checks and JSON projection do not activate source or C consumers.
Completion/progress, mixed cleanup, selected C emission and source-to-artifact
cutover remain separate required connections in the active Map series.

### Normal/Fault control (implementation in progress)

Decision: `Invoke` is a terminator wrapping existing `MirCall` operands
(embedded `dst=None`), exact NewBox allocation identity, or exact FieldSet operands, with an explicit internal
Fault-frame operand and distinct Normal/Fault successors. It defines no value.
`InvokeNormalResult { invoke_block, dst }` is the only result definition, first
after PHIs in the exclusive Normal landing. Ordinary/Array allocation has one handle result;
Unit Birth, FieldSet, HomeRelease and ReclaimUnpublished have none.
`InvokeOperation::Call { call, result }` uses the finite `InvokeCallResultKind`
contract. Birth requires Unit. Canonical same-module Static/Free calls admit
I64/Map/Handle structurally; Static also admits OwnedString. Canonical Instance
calls retain their existing Unit/scalar/object result contracts and exact arity;
borrowed/mixed results additionally retain their original formal ordinal.
Each value result requires exactly one exclusive Normal projection and no Fault
use; the embedded Call destination remains absent. OwnedString additionally
passes the String affinity and argument-suffix checks above. Structural admission
never supplies source or execution permission: the selected physical exporter
separately checks the original participant, result, entry and cleanup ABI.
HomeRelease carries an exact object ID and a completed Home value; its definition
must admit destruction. ReclaimUnpublished carries the exact object ID and only
reclaims incomplete outer storage, without parent fini or recursive field release.
Both cleanup outcomes must continue to the next obligation. These operations
do not activate a backend consumer; runtime capability remains separately fenced.
The bounded root Return evaluates declared, initialized i64 field reads and
integer Add before HomeRelease; the final Return uses the saved scalar operand.
The same source loan must establish live Home/alias and constructor initialization
before this projection. A field's physical type alone cannot authorize it.
Decision: `ObjectFieldGet { dst, base, field: CanonicalFieldRefV1 }` is the
exact initialized-field read. The source owner retains read/receiver sites and
receiver/Home bindings; finalization validates its emitted operands and field
identity. Only destination/base participate in ValueId remapping. Generic JSON
and backend admission remain closed until the selected typed consumer lands.
String `FieldGet` is compatibility vocabulary, not an alternate target source.
Selected published C rows and their CanonicalV1 body projection borrow the same
final module. Export validates retained contracts without clone/refresh/repair;
Phi instructions must lead their block so typed site coordinates stay exact.
The private published-row ledger is invocation-owned and borrowed: Static V2
begins it on `HakoLlvmcInvocation`, and prepass, emission, residual finish, and
cleanup receive the same explicit owner. A second begin on that owner rejects;
separate invocations retain independent ledgers. This is not a public ABI or a
general process-concurrency guarantee.
Selected same-module C call prepass only peeks at its published row; emission
takes it exactly once. Peeks leave residual obligations outstanding, and a
duplicate take rejects rather than returning to compatibility dispatch.
Selected capability preflight rejects canonical Extern calls and residual
extern routes before artifact generation. Selected C ingress rejects the
legacy JSON opcode `call` before artifact generation.
`--mir-json-file` requires `--emit-exe`: it reads a saved v2 seed with the
strict seed reader and builds it into an executable. There is no loose MIR
JSON intake (no v1 to v0 retry, no schema-absent v0 reader) and no in-process
run of a MIR file (retired 2026-12-18); the separate `Program(JSON v0)`
intake is unchanged.
The selected pipeline retains the source-validated root's exact physical key
through final verification and commit preparation, then binds its borrowed
function reference on the same view. This identity does not enable lifecycle
admission; generic view construction carries no retained source-root reference.
The exact i64 runtime read ABI checks admitted profile/type/slot and writes its
out-slot only on Normal. InvalidContract is a physical failure, not source Fault
or a zero value; legacy zero-default/storage-retry getters are not its lowering.
FieldSet carries a canonical field reference,
an explicit base and one value; the published definition must contain that field.
Normal denotes a committed write; Fault denotes no mutation by that write.
Both value operands participate in SSA use/rewrite, not the field identity.
NewBox carries only `CanonicalObjectIdV1`; module verification requires that
definition, independently of its runtime-layout capability. It has no source
argument operands and cannot initialize the object. Already-evaluated arguments
belong to the subsequent Birth Call. ValueId rewrites leave the object ID intact;
diagnostic names cannot recover or redirect it. Bare compatibility NewBox is unchanged.
Other Call result contracts remain rejected by the current
verifier until their canonical definition/ABI relation is connected.
`ReturnFault { fault_frame }` propagates rather than recording or reporting.

`FaultFrameEnter { dst, mode: RootOwned | Borrowed }` defines the intrinsic
internal frame operand once in the entry prologue. RootOwned denotes bounded
activation-owned residence; Borrowed projects the hidden incoming ABI frame.
Neither changes source/formal parameter counts or assigns a source `MirType`.
Invoke/ReturnFault must use that exact definition. A frame cannot be copied,
stored, returned, passed as an ordinary argument, or supplied as scalar zero.
Duplicate/misplaced definitions and control re-entry into the prologue reject.
The exact selected entry role must be provided by the emission owner, not a
function name; runtime frame storage and call-to-definition ABI remain pending.
The Builder's callable state is the shared frame issuer. App Main's exact source
entry selects RootOwned even without direct calls; construction stores borrow
the same operand and validate its definition/role at their completion boundaries.

The verifier checks Normal dominance (including PHI incoming edges) regardless
of compatibility verification switches. DCE retains the structural projection;
SimplifyCFG rewrites its origin when merging the Invoke block. Selected source
publication and native lifecycle emission use their retained source contracts.
The finite canonical document transport below does not open VM or legacy LLVM
JSON execution; those consumers retain their separate opcode fences.
This is control vocabulary, not an additional target resolver or TextScan lease
protocol. Diagnostic semantics remain in `../language/semantic-kernel.md#cleanup`.

#### Canonical fallible document transport

CanonicalV1 documents containing Invoke, InvokeNormalResult or ReturnFault use
the finite `canonical_transport_v1` data extension. The root records version1,
the module name and original canonical callable key-to-symbol definitions.
Function metadata records the original signature/effect bits, entry, next value
ID, locals, optional physical parameter carriers, source location, declarations
and aligned instruction/terminator spans plus original return environments. Existing params/value_types remain
their original fields; duplicate declaration surfaces must agree.

The selected Invoke is StaticBoxMethod Call(I64) with embedded dst=null,
structured namespace/owner/name/arity, ordered arguments, all four CallFlags,
full effects, exact frame and distinct Normal/Fault edges. Normal names the
original Invoke block; ReturnFault names the original frame. Bool constants
retain i1 plus a JSON boolean, and PHIs retain their original optional type hint.
Unknown is preserved explicitly as `unknown`; absent carriers remain absent and
supply no execution proof. `canonical_call` preserves the original ordinary
Static Bool call and its full payload. Jump/Branch options use null or
`{layout, values}` with the two neutral MIR layouts, preserving Some(empty).
All16bit EffectMask values, including conservative ALL, remain exact.
Unannotated raw signatures may remain Unknown beside an existing I64 carrier;
neither surface is converted into source type proof. Allocated-range type rows
left by DCE remain data even when their defining instruction is gone.
Other Invoke families and types outside this finite profile reject explicitly.

In the strict public MIR JSON v3 transport, a Null constant has
`"value": {"type": "null", "value": null}`. A Void constant keeps
`"value": {"type": "void", "value": 0}`. The tag identifies the constant's
value kind. `null` is a constant tag only.

V3 also carries Boolean Not as
`{"op": "unop", "operation": "not", "src": <id>, "dst": <id>}`. The operand
must have an actual i1 producer. A value-type hint alone cannot establish
that correspondence. This addition grants document transport only. The
execution and executable-seed admission rules stay in their existing profiles.

V3 also carries `StringCompare` as
`{"op":"string_compare","dst":<id>,"comparison":"eq"|"ne"|"lt"|"le"|"gt"|"ge","left":<text>,"right":<text>}`,
the spelling of the physical program row, and an Invoke call whose result is a
source Bool as `"result":"bool"` beside `"result":"i64"`. Both grant document
transport only. The JSON readers refuse them by name
(`instruction-outside-profile`, `invoke-outside-profile`) and refuse every
other `result` value.

`json_v1_bridge::parse_canonical_document_transport_v1` returns validated JSON
data only. It checks unique keys/rows, bounded IDs, target/signature/carrier
correspondence, spans, CFG/SSA, return-environment scope, Normal projection and Fault-frame structure.
Its temporary structural MIR never escapes as an executable module. A tagged
formal's i64 skeleton is not an Integer proof; Bool-to-tagged transport remains
legal. Mutable metadata cannot recreate source brands, loans or admission.
Existing execution readers do not consume this extension. This contract does
not claim nonempty cleanup transport, wider Invoke coverage or S0 acceptance.

Selected canonical EXE and llvm-boundary OBJ emission consume a final strict-
verified module through one synchronous borrowed published view, before any
mutable module can escape to those callers. Callback failure is terminal.
Only the preselected ExplicitCompatibility branch may return non-admitted MIR;
this is not a retry. Generic module/clone admission still rejects lifecycle
instructions, and retained Unavailable state is never executable permission.
Artifact validation consumes the retained root/Birth products after finishing:
every lifecycle site must match its exact emitted binding, and every Birth
definition needs retained eligibility even when empty. Diagnostic compilation
does not issue that permission. Missing, duplicate, foreign or uncovered
definitions/sites reject before the strict verifier and artifact callback.
Retained construction validation rejects extra Invoke/ReturnFault sites and
Normal-result projections in Unit Birth. Callable frame validation counts all
definitions, including sibling blocks: an unissued or duplicate frame rejects.
Typed C rows must all be consumed before object emission. They cannot enter
exact-seed dispatch or retry a failed object emitter; non-contract typed output
selects opt/llc once, while contract-bound output retains its admitted emitter.

Transition Note

- Builder/Rewrite/JIT は既に以下の統合を段階適用中
  - TypeCheck/Cast → TypeOp
  - WeakNew/WeakLoad → WeakRef
  - BarrierRead/BarrierWrite → Barrier
  - Print → Call + `Callee::Extern("env.console.log")`
  - Box/Extern callsite → Call + `Callee::{Method|Extern}`
- Phase 12（ビルトインBox廃止）での追加統合
  - PluginInvoke → Call(`Callee::Method`) 完全統合（ビルトインフォールバックがなくなるため区別不要）
  - VM層でC ABI/Nyash ABI/Scriptプラグインを自動判定
- VM/JIT の代表的な Core-15 カバー手順は `docs/reference/mir/MIR15_COVERAGE_CHECKLIST.md` を参照。
- Core-14 安定後に本ドキュメントの「Core Instructions」を14命令へ更新し、マッピング表を併記する。
- Phase 285–287: lifecycle conformance のため `KeepAlive` / `ReleaseStrong` を追加（語彙の明確化）。
- SSA-RC-A0: ownership-neutral `Copy` と legacy `ReleaseStrong` から分離した
  passive `CopyOwned` / `DestroyOwned` transport vocabulary を追加。A0では
  executor semantics と production caller は 0 のまま。
- SSA-RC-A1a: Rust MIR interpreter だけが `CopyOwned` の exact `BoxRef`
  clone と `DestroyOwned` の named-register consume/remove を実行する。他backendと
  canonical production callerは引き続き0。
- SSA-RC-V0: `None` / `Borrowed` / `Owned` を分類する function-owned
  verifierを追加。Owned Phi inputはmerge命令上の一括consumeではなく、
  selected predecessor edge上のparallel forwardingとして検証する。
  production verifier callerとinterpreter forwardingは引き続き0。
- SSA-RC-A1b: Rust MIR interpreter の明示的verified function sessionだけが
  sealed witnessをconsumeする。Owned Phiは選択edgeのsourceをすべてremoveしてから
  destinationをpublishし、Owned parameter/result/Returnはcloneせずmoveする。
  canonical production callerと他backendのactivationは引き続き0。
- SSA-RC-A1c: llvmlite object laneだけがRustでsealされたownership witnessを
  consumeし、exact `BoxRef` handleの`CopyOwned`を`nyrt_handle_retain_h`、
  `DestroyOwned`を`nyrt_handle_release_h`へmaterializeする。providerは
  `nyash_kernel`に固定し、PyVM/Wasm/native llvmcなど未証明backendはsilent
  no-opせずpreflight rejectする。canonical production callerは引き続き0。
- Phase 163x: canonical variant op lane のため `VariantMake` / `VariantTag` / `VariantProject` を追加（Core profile とは別の kept vocabulary）。
- MIR-FMEM-002..005: FastMemory dialect vocabulary のため `MemOp` を追加。
  `MemOp` は kept instruction vocabulary。FastMemRegion metadata and
  value-only MIR JSON / LLVM lowering are open for the accepted subset.
- MIR-FMEM-008B: table/layout MemOps are being opened only through a
  verifier-owned `VerifiedMemAccessPlan`. Symbolic `MemOpAccess` ids are not
  executable truth; LLVM lowering must consume verified layout/table plans and
  must not infer offsets, table representation, alignment, or bounds.
  allocator-owner TLS runtime MemOps remain closed until a dedicated owner row.
- LANGV1 local exact-numeric contract: `LocalContractWrite` is the canonical
  check-then-publish operation. It is executable only where the backend
  capability gate names a typed consumer; unsupported backends fail-fast.

## Canonical Enum Op Lane (kept vocabulary; Core profile out-of-count)

- VariantMake
- VariantTag
- VariantProject

## Current Kept Vocabulary（63）

This is the current kept vocabulary (backend admission is separate) from
`src/mir/contracts/backend_core_ops.rs::MIR_INSTRUCTION_KEPT_TAGS`.
It is the right inventory to consult when implementation, JSON emit, or backend
allowlists are being updated.

### Core data/control

- Const
- Copy
- CopyOwned
- DestroyOwned
- ArrayResidenceRelease
- StringResidenceInstall
- StringLength
- StringIndexOf
- StringSearch
- StringCompare
- NullCompare
- ArrayElementWrite
- ArrayRead
- MapLiteralEntryWrite
- LocalContractWrite
- RecordFieldContractCheck
- RecordValuePublish
- Load
- StaticDataLoad
- Store
- MemOp
- UnaryOp
- BinOp
- Compare
- Branch
- Jump
- Phi
- Return
- Select

### Object / field / construction

- NewBox
- NewClosure
- FieldGet
- ObjectFieldGet
- FieldSet
- RefNew

### Call / type / lifecycle

- Call
- CheckedCallOut
- CheckedCallOutNormalResult
- CheckedCallOutEnd
- CheckedCallOutFault
- TypeOp
- WeakRef
- Barrier
- KeepAlive
- ReleaseStrong

### Enum op lane

- VariantMake
- VariantTag
- VariantProject

### Exceptions / async / meta

- Throw
- Catch
- Safepoint
- FutureNew
- FutureSet
- Await
- Debug

### Birth callable definition publication

Decision: the source constructor semantic owner issues a `BirthConstructor`
key in the existing same-module callable namespace. The key survives constructor
admission, collection, and Atomic Publish in the sole callable-definition table.
Its source arity is N; its definition has receiver plus N physical parameters.
Birth is not a Global/static method target, and ordinary method publication
must reject this namespace. Missing/duplicate definitions and symbol/arity drift
are publication errors, not opportunities for name or receiver repair.
`Callee::BirthConstructor { key, receiver }` invokes the hook with a mandatory
receiver separate from N source args. It is not the allocation-only `Constructor`
shape. The selected source recipe requires verified Unit Completion, emits no
destination, and explicitly projects a conservative observable barrier mask
(all currently named effect bits except Pure). OpaqueObservable is a source
disposition, not proof that failure is impossible; FieldSet checks remain separate.
This does not change `NewBox` semantics. A backend without the receiver-bearing
consumer rejects before object emission, without Global/JSON/receiver repair.

Birth backend input direction (accepted 2026-09-05; implementation pending):
selected-C uses an internal synchronous entry with receiver, a borrowed array
of the existing 16-byte `DynamicV2WireValueV1`, and source argument count.
This is a physical projection; canonical receiver/N args and N+1 MIR parameters
do not change. The runtime array and compile-time published descriptor have
separate borrow lifetimes. No Dynamic invocation, lease or CallOut semantics
are inherited from the shared wire vocabulary. Result/Fault and failed-object
cleanup must be connected before activation; this input decision does not turn
a trap/status code into Fault or suppress the check at each FieldSet.
Execution order: [Birth input ABI tasks](../../development/current/main/workstreams/type-contract-status.md#accepted-birth-input-abi-and-remaining-execution-tasks).

### CheckedCallOut transport lane

`CheckedCallOut` is a canonical MIR terminator with explicit Normal/Fault
successors. Each site defines its `CheckedCallOutNormalResult` exactly once,
as the first non-PHI instruction in that call's dedicated Normal landing
block. The selected C1 candidate physicalizer checks the actual terminator,
landing, and result against the site/operand/landing/End view in AOT JSON
before object emission. VM and live production cutover remain closed until
the W6 activation cell.

## Canonical Enum JSON Ops

`VariantMake` / `VariantTag` / `VariantProject` are part of the kept vocabulary and are emitted
to MIR JSON as dedicated ops. The concrete JSON shape comes from
`src/runner/mir_json_emit/emitters/sum.rs`.

| MIR instruction | JSON op | Required fields | Optional fields |
| --- | --- | --- | --- |
| `VariantMake` | `variant_make` | `dst`, `enum`, `variant`, `tag` | `payload`, `payload_type` |
| `VariantTag` | `variant_tag` | `dst`, `value`, `enum` | none |
| `VariantProject` | `variant_project` | `dst`, `value`, `enum`, `variant`, `tag` | `payload_type` |

Notes:

- `payload_type` is a lowering hint, not a second semantic dialect.
- Canonical MIR still keeps singular payload shape; tuple multi-payload stays on
  compat transport above MIR.
- `variant_make` / `variant_project` can be paired with the phase-163x metadata chain in
  `functions[].metadata`; see `docs/reference/mir/metadata-facts-ssot.md`.

## Static Data JSON Ops

`StaticDataLoad` is the M11b-load instruction for source-declared readonly
static tables. It is not a general pointer load and must reference a
`static_data_plans` row owned by the MIR module.

| MIR instruction | JSON op | Required fields | Optional fields |
| --- | --- | --- | --- |
| `StaticDataLoad` | `static_data_load` | `dst`, `source_name`, `symbol`, `element`, `len`, `align`, `index` | none |

Current live limits:

- `element` is `u16`.
- the result is the current `i64` value lane.
- VM execution checks table presence, element/len consistency, and bounds.
- backend emitters read the JSON fields and must not infer table meaning from
  source names.

## FastMemory MemOp JSON And Region Metadata

`MemOp` is the single executable MIR instruction for FastMemory dialect
operations. FastMemory region boundaries are not represented by
`FastMemRegionBegin` / `FastMemRegionEnd` instructions. Region truth is carried
as function metadata, and each `MemOp` refers to a region id.

Canonical split:

```text
MemOp:
  executable instruction vocabulary

MemOpKind:
  dialect vocabulary, such as addr_of / logical_shr / bit_and / add / sub /
  table_index / field_load / field_store / current_alloc_owner_id / owner_eq

FastMemRegion:
  metadata side-table row with contract id, origin, source span, layout ids,
  pointer classes, and verifier flags
```

Minimal JSON/reference shape:

```text
MemOp instruction:
  op="memop"
  region
  kind
  dst
  operands
  effects, when emitted by the active transport

fastmem_regions[] metadata row:
  id
  contract
  origin
  source_span
  layout_ids
  pointer_classes
  flags
```

The current backend status is intentionally partial:

```text
value-only MemOps:
  MIR JSON transport and LLVM lowering are open for the selected subset

table/layout MemOps:
  symbolic layout/table ids are preserved in MIR/JSON
  LLVM lowering is open only after a matching VerifiedMemAccessPlan exists

allocator-owner TLS runtime MemOps:
  closed until a dedicated owner-runtime producer row

VM execution:
  closed/fail-fast except for future explicit probe rows
```

Backends must not infer FastMemory behavior from contract names, source box
names, helper names, or replacement-front producer names.

Verified layout/table access plans are function metadata:

```text
fastmem_access_plans[]:
  site = block + instruction_index
  region
  kind = field_load | field_store | table_index
  layout_id / field_id / table_id
  verified offset / type / alignment / mutability / bounds policy
```

Lowering may emit GEP/load/store only from those verified rows. If the row is
missing, unverified, or requires backend-side offset reconstruction, the
backend must fail before code emission.

## Core Instructions（26）
- Const
- Copy
- Load
- Store
- UnaryOp
- BinOp
- Compare
- Jump
- Branch
- Phi
- Return
- Call（`Callee::{Global|Method|Extern|Value}`）
- NewBox
- ArrayGet
- ArraySet
- RefNew
- RefGet
- RefSet
- Await
- Print（Deprecated: ビルダーは発行しない。代わりに `Call + Callee::Extern(env.console.log)` を使用）
- TypeOp（TypeCheck/Cast統合）
- WeakRef（WeakNew/WeakLoad統合）
- Barrier（Read/Write統合）

## Ownership / Lifecycle (実命令; Core-14/15 のカウント外)

source ownership の正本は `docs/reference/language/ownership.md`。MIRはsealed
token/lifecycle contractをmaterializeし、sourceのalias/share判断を再発見しない。

- KeepAlive（PURE）
  - Meaning: 指定された値を、そのスコープ終端まで “生存しているものとして扱う” ための指示（liveness/DCE対策）。
  - Backend: 実行時の処理は no-op でも良いが、解析上は used-values として扱う必要がある。
- CopyOwned（OWNERSHIP）
  - Meaning: Shared/ownership-managed source tokenから、独立して一回consume
    できるfresh Owned tokenを作る。ordinary `Copy`はownership-neutral。
- DestroyOwned（OWNERSHIP）
  - Meaning: 指定された一つのOwned tokenだけをconsumeする。同一objectを
    指す他token/SSA registerを探索・破壊してはならない。
- ReleaseStrong（legacy WRITE）
  - Meaning: historical alias-group lifecycle operation。canonical ownership
    routeでは使用せず、caller zero後にretireする。
  - Backend: historical実装のsame-object alias sweepは互換挙動であり、
    `DestroyOwned`のsemantic contractではない。

## Core-15（Target; 移行中の最小コア）
- 基本演算(5): Const, UnaryOp, BinOp, Compare, TypeOp
- メモリ(2): Load, Store
- 制御(4): Branch, Jump, Return, Phi
- 呼び出し(1): Call（Global/Method/Extern を callee で識別）
- Box(1): NewBox
- 配列(2): ArrayGet, ArraySet

## Core-14（Phase 12 Target; PluginInvoke統合後）
- 基本演算(5): Const, UnaryOp, BinOp, Compare, TypeOp
- メモリ(2): Load, Store
- 制御(4): Branch, Jump, Return, Phi
- 呼び出し(1): Call（`Callee::Method` が旧 BoxCall を吸収）
- Box(1): NewBox
- 配列(2): ArrayGet, ArraySet

Notes
- Print/Debug/Safepointはメタ/Extern化（Print→Call + Callee::Extern）。
- WeakRef/Barrier は統合済み（旧WeakNew/WeakLoad/BarrierRead/WriteはRewriteで互換）。
- Call は canonical callsite（Method/Extern/Global/Value）として運用。
- Phase 12: ビルトインBox廃止により、Method call と PluginInvoke の区別が不要に。VM層でABI判定。

## Meta (降格対象; カウント外)
- Debug
- Safepoint

## Function Metadata JSON

The instruction ledger is only half of the current MIR contract. Metadata emitted
under `functions[].metadata` is documented separately so instruction docs stay
focused:

- `docs/reference/mir/metadata-facts-ssot.md`

Current emitted keys:

- `value_types`
- `storage_classes`
- `string_corridor_facts`
- `string_corridor_candidates`
- `thin_entry_candidates`
- `thin_entry_selections`
- `sum_placement_facts`
- `sum_placement_selections`
- `sum_placement_layouts`

Current backend-private string helper surfaces referenced by `Call`/`mir_call`
lowering on the pure-first route:

- `nyash.string.substring_len_hii`
- `nyash.string.substring_concat_hhii`
- `nyash.string.substring_concat3_hhhii`

These helper names are lowering-owned implementation details, not additional MIR
ops.

## Publication Ops (planned, not current kept vocabulary)

The following publication ops are planned as post-phase-137x explicit bridge
vocabulary. They are not part of the current kept vocabulary and are documented
here only so the intended direction is visible.

| Instruction | Purpose | Status |
| --- | --- | --- |
| `publish.text` | Explicit text publication boundary with operands `(value, reason, repr_policy)` | planned, string-only v1 |
| `publish.any` | Generic publication boundary for non-string values | deferred |

Current lock:

- `freeze.str` remains the only string birth sink
- explicit publication authority still lives in design docs and metadata planning
- runtime may not become the canonical owner of `need_stable_object` policy

See:

- `docs/development/current/main/design/string-semantic-value-and-publication-boundary-ssot.md`
- `docs/development/current/main/design/string-canonical-mir-corridor-and-placement-pass-ssot.md`
- `docs/reference/mir/metadata-facts-ssot.md`

## 同期ルール
- 命令の追加/削除/統合は、まずこの文書を更新し、次に実装（列挙/Printer/Verifier/Optimizer/VM）を同期する。
- `DOC_SYNC_MIR_*` の値は `src/mir/contracts/backend_core_ops.rs` の ledger と一致させる（不一致はテスト失敗）。
- Core-26 / Core-14 のようなプロファイル数は、実装語彙（kept/removed）と混算しない。
