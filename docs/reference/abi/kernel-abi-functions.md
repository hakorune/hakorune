# カーネル ABI: 関数ごとの約束

Status: Reference
Scope: 今ある関数と、C へ渡す物理 program の、細かい約束。全体の決まりは [カーネル ABI](kernel-abi.md) が正本で、食い違う時はそちらに従う。

署名は `include/nyrt_*.h`、番号は `spec/runtime/fault_abi_v1.toml` が持つ。ここには、署名だけでは分からない約束を書く。

### `include/nyrt_dynamic_v2_lease_v1.h`

The selected Boundary AOT lane uses this versioned C calling-convention
projection for the physical `CheckedCallOutEnd` cutpoint:

- `nyrt_dynamic_v2_lease_consume_end_authorized_v1(uint64_t) -> uint32_t`
- `0`: the existing Rust one-shot lease was consumed;
- `1`: zero/invalid token;
- `2`: unknown or already-consumed token;
- `3`: stale handle identity.

The header owns only fixed-width ABI/status vocabulary. The lease table,
generation check, and handle release remain solely in
`runtime::dynamic_v2_lease`. Boundary lowering treats a non-zero status as a
backend contract failure, not as a semantic Fault or fallback. This is a
projection for the static Boundary lane, not a second lifecycle authority.
Fresh End-authorized text publication obtains the handle and its reusable-slot
generation identity in one host-handle registry write-lock transition before
the existing lease table admits the token. Token collision/exhaustion rolls
back only that new identity; it never releases an existing generation.

### Target-compiled Fault ABI descriptor

Each selected `libnyash_kernel.a` contains exactly one
`.nyash.runtime_abi.v1` ELF object section. It is a fixed 236-byte
little-endian wire record, with magic `NYRTABI2`, record revision and length,
the Cargo target triple, endian and pointer-width facts, Fault/status ABI
revisions, and `NyrtFaultDiagnosticV1` / `NyrtFaultFrameV1` size, alignment,
and field offsets, plus the size and alignment of the checked Map, key and
outcome storage. `crates/nyash_kernel/src/exports/fault.rs` emits it from
the target-compiled Rust representation; it is not a host `sizeof` receipt.

The lifecycle host reads the descriptor only by this section name from the
explicit archive path. Missing, duplicate, malformed, unsupported, or
internally inconsistent records reject before user-object output. Selecting an
archive and proving equality to the backend target/LLVM layout are separate
invocation responsibilities; this descriptor does not authorize C lifecycle
execution or process-exit policy.

### Selected Birth scalar boundary

Decision (2026-09-07): the lifecycle-private unannotated Birth boundary uses
separate kind and payload lanes, preserving Integer versus Bool. The receiver
is a separate object handle; it never consumes a source argument ordinal.
Kind 1 denotes Integer with any signed i64 payload; kind 2 denotes Bool with
payload exactly 0 or 1. Kind 0 and other tags are invalid in this bounded
protocol. These tags do not reuse Dynamic-V2/CallSlot or heap-handle encoding.
The existing source argument issuer supplies the kind; MIR types, constants,
first-call values and field names cannot recover missing source authority.

The exact i64 FieldSet consumer checks the kind before calling the existing
raw-i64 checked store. Valid Bool produces `FieldTypeMismatch`, reserved reason
103, at the already issued FieldSet diagnostic site, with details
`{expected_kind=1, actual_kind=2}`. It calls `nyash.fault.record_static_v1` and
follows that FieldSet's existing Fault successor only on Fault. Recording
failure, unknown kind or malformed Bool payload follows InvalidContract, never
source Fault. Propagation adds no second diagnostic; root reclaim precedes
final report/disposal. The failed field is not mutated. Reasons 100/101/102
retain their existing meanings. No boxing or additional runtime wrapper is
introduced; FaultFrame layout and the runtime descriptor revision are unchanged.

The v2 compiler input and V4 consumer implement this bounded wire and
diagnostic interpretation. Unresolved formal/actual relations still reject
before input issuance; selected host cutover remains separately gated. Local has no selected initializer-kind relation and remains unavailable;
Text/handle arguments are outside this bounded protocol. Source declarations
remain unannotated and each definition has one unspecialized body.

Amendment (2026-12-27): a lent pair forwarded into `new` needs no dominating
compare. An unannotated `kind_payload_v1` formal now admits every correct
borrowed pair at entry: kind 0 with payload 0, Integer, Bool 0/1, a nonzero
object handle (in a program with dynamic dispatch, both the typed-store borrow
and the lent host handle), and Text with its current pointer check. A broken
pair stays InvalidContract. The FieldSet failure reports the actual kind. A
declared `birth(x: i64)` formal uses the `i64` representation; a `tagged`
actual is checked at the call edge and fails with `StringTypeError` (302)
before the Birth runs. Forwarding or comparing the pair inside Birth, Float and
ownership moves of immediate values stay outside this boundary.

### Selected Map literal store v1

Decision (2026-09-08): the selected Map literal consumer uses one explicit-kind
runtime call, independent of the permissive legacy Any encoding:

```c
uint32_t nyash.map.literal_store_v1(
    int64_t map, int64_t key, uint32_t kind, uint64_t payload);
int64_t nyash.box.from_i8_string_const_len_v1(const uint8_t *bytes, uint64_t len);
```

The dotted names are linker export names, not C source identifiers. Kernel
exports are implemented in `plugin/map_literal.rs` and `exports/box_helpers.rs`.
Private V2 compiler consumers execute allocation, ExactBits, selected physical
operations and direct String/Map OriginalHandle writes through both C walkers,
with linked-kernel readback and nonzero-status trap evidence. Bool operation
results are widened at their producer; Integer comparison uses its selected
physical operation without runtime kind inference.
String keys retain their byte length and zero handles trap at materialization.
The static V2 host and raw/Core literal switch are implemented. Natural
callable mixed-formal source selection remains open; physical formal fixtures
do not close that source boundary.

Map kind constants are scoped to this protocol: `NYRT_MAP_LITERAL_I64=1`,
`BOOL=2`, `F64=3`, `VOID=4`, `HANDLE=5` (each with the same prefix). Zero and
unknown kinds reject. I64 retains its signed two's-complement bits; Bool accepts
only0/1; F64 retains IEEE754 binary64 bits; Void accepts only0. Null is runtime
Void. Handle requires a live registered value and preserves the existing Map
String/StringView borrow/materialization and other-value clone policy. No
numeric payload is tested against the handle registry to infer its kind.
Typed-store indices/direct-slot pointers and direct-array pointers are not
Handle5 values. Their object identity, lifetime and thread-transfer escape
contract remains a compiler cutover blocker; scalar bit round-tripping through
legacy collection storage is not a boxed-object representation proof.

Map and key are borrowed live handles; key must be a StringBox. The call retains
no borrowed input pointer. Validate and materialize key/value outside the Map
write lock, then commit once through `MapBox::insert_key_str`, preserving current
key normalization and duplicate replacement. No temporary scalar handle is
registered. Status `NYRT_MAP_LITERAL_OK=0` means committed;
`NYRT_MAP_LITERAL_INVALID_CONTRACT=2` means no insertion. Status1 is reserved and
must not be interpreted as source Fault. Any nonzero status takes the selected
consumer's contract-failure terminal, without retry or continuation. Existing
fatal allocator/lock termination is outside returned-status guarantees; there
is no added FaultFrame or all-OOM recovery promise.

The length-aware String entry accepts a nonnull pointer to `len` readable bytes
within one valid allocation, without concurrent mutation during the synchronous
call, with `len <= isize::MAX` on the runtime target. Even
an empty string uses a nonnull pointer. Null, an out-of-range length or invalid
UTF-8 returns0; arbitrary dangling pointers cannot be validated by this ABI and
violate caller memory preconditions. Embedded NUL is valid text. Successful
conversion delegates to existing `string_literal_handle_from_text`, preserving
its content-keyed cache/handle policy; no pointer-keyed or second cache. The
consumer treats0 as a contract failure. Exact byte length must survive JSON,
C constant storage and LLVM byte emission before this entry is called.

Compiler input revision/layout and formal-domain propagation are still gated by
the [Map projection owner](../../development/current/main/design/collection-literal-construction-ssot.md#published-operand-projection-inventory).
Do not reinterpret the existing static C row layout or widen call signatures
silently to implement this planned runtime contract.

### Typed checked-Map callable carrier v1

The selected callable physical ABI has one explicit Map carrier. In published
Program JSON, a formal whose issued physical carrier is a borrowed checked-Map
storage pointer must use `"representation":"map"`; the carrier and the
`MapBox` parameter type are checked together. A carrier/type mismatch rejects
with `param-carrier-drift` before publication. The carrier is a borrowed view;
the callee does not own or dispose the caller's Map storage.

The runtime checked-Map C surface is declared in
`include/nyrt_fault_v1.h` and is versioned by the runtime descriptor. The
storage/key/outcome lifecycle is:

1. `nyrt_map_storage_init_v1`, `nyrt_map_key_init_v1`, and
   `nyrt_map_key_prepare_utf8_v1` prepare fresh, synchronous regions;
2. `nyrt_map_checked_new_v1`, `nyrt_map_checked_install_indexed_v1`,
   `nyrt_map_checked_install_borrowed_array_v1`, and
   `nyrt_map_checked_install_value_v1` install typed entries;
3. `nyrt_map_checked_get_i64_v1` performs the checked read;
4. `nyrt_map_checked_end_v1` or the matching outcome/storage dispose entry
   closes the one-shot operation.

The three value tags are `NYRT_MAP_VALUE_I64=1`, `BOOL=2`, and
`BORROWED_HANDLE=3`. A borrowed-handle entry never becomes an integer read;
`nyrt_map_checked_get_i64_v1` records the existing type fault and leaves the
output unchanged. A missing key records `NYRT_FAULT_REASON_MAP_SCALAR_MISSING_V1`
(114) and also leaves the output unchanged. Detailed storage, residence, fault, and lifetime rules stay
owned by the [checked-map opaque ABI contract](../runtime/runtime-data-dispatch.md#checked-map-opaque-abi-contract)
and the [collection construction owner](../../development/current/main/design/collection-literal-construction-ssot.md#published-operand-projection-inventory).

Decision (2026-09-08): the unpublished static compiler frame v2 distinguishes
result representation from physical operation selection. Its value row has an
Operation action with a finite selection for I64 binary, I64/Bool/String
comparison, String concat and I64/Bool Not; all other actions zero that field.
The selection fixes the result kind/encoding and requires the original producer.
The planner must validate operand domains and opcode; C checks the same body
instruction without inferring a String subtype from an arbitrary Handle.
This schema declaration is not producer admission or executable C support, and
does not change runtime Map tags or activate static compiler v2.

Decision (2026-09-08): private V2 Copy/NamedAlias transfers forward Map kind and
payload independently of the optional original lane. Their wire kind, encoding,
payload and operation fields are zero; operands come from the exact retained body.
NamedAlias requires the captured selected walker's AliasOperandZero outcome.
With original-required clear the old producer is omitted; with it set the
existing producer and its original input demand remain mandatory. CopyOwned is
not erased by this rule. Public cutover remains unimplemented.

Private V2 Phi/Select now forward the two Map lanes from the retained body.
Their non-flag wire fields are zero. Phi inputs must be unique by predecessor
and fit the existing owner capacity; both lanes use its actual predecessor tail.
Select shares the existing normalized condition and keeps its original demand.
Finite physical domain closure includes every PHI input and both Select arms;
unresolved cycles and mixed operation domains reject without branch pruning.
Decision (2026-09-08): shared mapped/nonmapped i64 PHIs consume producer-owned
stable original references, including original-only Copy chains. Successful
flags1 producers normalize their actual original value with add/zext; constants
use the original constant owner, Formal/i64 PHI use their original SSA directly.
Map payloads never issue original values. Existing SSA values/types and PHI group
ordering remain intact. Compatible i1 PHIs retain their path; pending aliases or
width mismatches reject even for nonmapped destinations. Both walkers emit
selected i1 PHI original projections after the complete PHI group and before
non-PHI work. Shared i64 inputs consume those fixed references, including future
backedges; original i1 SSA and its consumers remain unchanged. Missing emission
or unsupported actual width rejects; no projection may split a PHI group.
This does not change runtime tags or activate the public static compiler V2.

### Map-demanded callable linkage (private consumer implemented)

Decision (2026-09-08): the new selected Map consumer's expanded same-module
formal ABI is compiler-private. Its physical projection assigns one internal
LLVM function symbol per demanded canonical definition and projects every exact
selected call through that same mapping. Semantic definition keys, logical
arity and the public zero-argument root entry remain unchanged. Neither the
external linkage of the old emitter nor `alwaysinline` proves a closed caller
set. The new target must not retain an externally callable old-name alias or
an adapter that guesses kinds from old raw arguments. Any separately admitted
export ABI must be accounted for explicitly before switching that definition.
Compatibility plan/direct-symbol ingress to the changed target rejects before
emission unless a valid exact typed Static/Free row at that site actually shadows
that old plan. The first matching plan's physical symbol is checked; source names
are not re-resolved. Internal targets also must not collide with the selected
entry symbol or its emitted alias.

A Formal row binds the exact body parameter ordinal. Definition and caller use
one invocation index: each demanded formal receives `i32 kind, i64 payload`, then
an original `i64` lane only if its original-required flag is set. Unprojected
parameters keep the existing ABI. Original Bool normalization occurs before the
call, independently from Map payload. All exact incoming actuals participate in
reachability/domain validation; no first-caller specialization is permitted.
Actual signature emission consumes Formal/expanded rows. This private compiler
ABI does not change runtime/plugin ABIs or the live static compiler transport v1.

### Named Harness physical-options ownership

Decision (2026-09-13): direct AOT Harness keeps the inherited option pair,
defaulting only missing HAKO/NYASH values to `"0"`; present-empty stays empty.
The Windows process boundary publishes explicit `NAME=` environment entries
and wraps the already-quoted compile command once for `cmd.exe /D /S /C`.
The existing 2048-byte option admission buffer bounds the combined Windows
value lengths to less than 2047 bytes; overflow rejects with `command too long`
before log, child, or object effects. Parent option environment is unchanged.
Callers must establish the environment visible to their C runtime before the
invocation; independent CRT environment caches are not synchronized by the ABI.
No concurrent environment-mutation guarantee or public ABI change is introduced.

Decision (2026-09-12): the named C Harness export retains its ABI and delegates
opaque input/settings to the child. It captures only its compiler path into
the existing physical-options owner through private Harness admission. The
public options API continues rejecting Harness profile3; pure routes gain no
replay admission. Unused pure-tool fields must be null (delegated, not defaulted).
Compiler existence remains fopen-based: unset/empty uses the existing default,
but a missing configured path does not fall back. Capture precedes copying;
the new copy-allocation failure rejects before log/child/artifact effects.
Then existing log-path, command, output removal, child status/object and
first-line error ordering is preserved. One executor consumes the owned path;
public named C/AOT entrypoints remain live. This
does not claim full child-environment capture or process-wide isolation.

Decision (2026-09-13): the named Harness executor owns one diagnostic log per
invocation. It preflights the existing path/command limits, reserves an
exclusive temporary path (`mkstemp` on POSIX; `_mktemp_s` and exclusive
`_open` on Windows), closes the reservation, and lets the child reopen that
path for stderr. The owned path remains live through status and first-line
projection, then is cleaned up on every return path. Reservation and close
failure are FAILED storage errors before output removal or child effects;
existing compiler/options rejection, command-too-long ordering, object
sentinel behavior, first-line errors and null `err_out` remain unchanged. The
retired PID-only path cannot be shared by overlapping direct-C and AOT-FFI
calls. Native Windows helper and direct named-C export close/reopen are proven
by portability-ci run `34751337118` at `a274ac03b3`, including spaced paths and
success/failure/no-object cleanup. Native Windows CAPI/lifecycle wrapper
close/reopen remains a separate unproven boundary; POSIX results do not
establish that claim.

Decision (2026-09-12): automatic pure-core replay is retired together with its
exclusive adapters. Public Generic/pure-first/Static replay rejection and
explicit-options `none` admission are unchanged. A direct-core unsupported or
emitter-failure tail now terminates at the existing unsupported diagnostic and
`lane=none` observation, regardless of ambient replay settings. Earlier physical
attempts may already have effects; no new rollback or emitter-error taxonomy is
claimed. Named Harness remains the separate admitted child-execution route.
The borrowed public replay field remains admission-only: pure options require
`none`, but the private owner no longer allocates or stores a copy that has no
consumer. Public ambient rejection keeps its existing exact-harness test.

### Selected lifecycle physical program v2

For an ordinary direct counted Array, the existing `array_new` operation
adds `"placement":"direct_counted"`. With placement omitted, `array_new`
continues to produce a raw runtime handle. Direct creation publishes one
strong share on Normal. Its private payload contains one runtime handle.

The existing `counted_box_retain` and `counted_box_release` operations identify
this target with `"builtin_target":"array"`, `"nullable":false`, and the
existing `value` operand. Release has `"end":[]` because Array has no
user-defined End steps. The last release still ends the payload and frees
its direct header. Retain acquires the copied reference on Normal only.
Release consumes a share on both exits. For a direct Array receiver,
`array_append`, `dynamic_array_get`, and `array_length` use the private
handle under a live share. The target is not an `array_owned_*` child
descriptor. The legacy JSON-v0 shape, storage profile and C exports are
unchanged.

Decision (2026-09-12; scalar CFG consumer verified): extend the
existing physical-v2/V4 route, not source membership or the runtime Fault ABI.
The retained source/Recipe and physical-program issuer remain authoritative.
An empty checked-operation set is valid; its process-result epilogue site is 0.
Every checked operation still requires its site, checked sites remain unique,
and no checked site may equal the required unsigned `process_result_site`.
Ordinary Call does not acquire a synthetic checked site. Empty layouts still
come from the existing canonical definitions and selected storage profile.

A standard V4 program can use the existing `root_unit` role for function 0.
The root has no parameters or receiver and its entry has no incoming edge.
Its body issues and uses no Fault frame or diagnostic site. The process
entry initializes its root-owned frame once, and each initialized exit
disposes it once. A Normal Unit return has no pending Fault or live owned
state and uses the JSON value `null`. The process-result site belongs to the
exit check. Unit returns status 0. I64 returns 0 through 255 directly, and an
out-of-range value records `ExitCodeOutOfRange` at the process-result site.
An unhandled Fault is reported once and returns status 70.

Checked Dynamic acquisition accepts
`{"kind":"dynamic_materialize_borrowed","scalar":{"kind":"static_text","value":V},"site":S}`
when the original `const_string` for `V` reaches the Invoke. The compiler
checks the original SSA definition and the backend checks the available
literal again. The existing borrowed Text descriptor and tag 4 are valid
for the duration of the call. Normal returns one owned carrier containing
a copy of the string, including empty strings. If acquisition faults, its
Normal result and End obligation are absent. The existing scalar inputs
`i64`, `bool`, and `null` retain their encoding.

Compare transport is `{"op":"compare","dst":D,"lhs":L,"rhs":R,
"predicate":P}` with exactly those keys and existing u32 SSA references.
MIR Eq/Ne/Lt/Le/Gt/Ge map to `eq/ne/slt/sle/sgt/sge`; operands must both have
physical I64 kind. Result has BOOL kind, emitted as `icmp` then `zext i1 to
i64`. Bool operands, mixed kinds and all other representations reject in V4;
unknown predicates or missing/foreign operands reject in the physical parser.
This supplies no implicit conversion and does not authorize a new source shape.

String length transport (2026-11-10) is the normal row
`{"op":"string_length","dst":D,"value":T}` with exactly those three keys.
`T` uses the existing Text operand spellings `static_text`, `owned_string`,
`borrowed_text` or `text_operand`. The result kind is I64 Unicode code points;
frame, site and Normal/Fault fields are absent. Definition availability,
borrowed-formal origin and Text readability are checked at the row's position.
A read never acquires, transfers or consumes a String residence.

The C leaf is `nyash.string.code_point_count_v1(const NyrtStringOperandV1*,
int64_t*) -> uint32_t`: status 0 writes the count, status 2 preserves the output,
and status 1 is never returned. Detected descriptor/lease/output violations are
InvalidContract, not source Fault. The leaf borrows backing Text while counting,
releases its identity locks before writing output, and does not clone the String.
C allocates descriptor/output slots in the prologue with function/block/row
names, continues only on status 0 and sends any other status to the existing
invalid exit. It uses the same PHI edge-forwarding convention below.

The old `kind:string_length` Invoke operation and
`nyash.string.checked_length_v1` export are retired in the same series; an old
physical document is rejected as unknown vocabulary. The program schema remains
v2. Other String operations retain their existing checked ABI and cleanup.
Length's removed, non-source-Fault edge needs no cleanup copy; every executable
Normal and remaining Fault path retains the original acquisition/End order.

String search transport (2026-11-10) is the normal v2 row
`{"op":"string_index_of","dst":D,"value":T,"needle":T}` with exactly four
keys. Both operands use the same four Text representations, positional
readability and definition/origin checks as length. The result is an I64
Unicode code-point position: empty needle is 0, absence is -1. The instruction
borrows both values without acquisition, transfer or End, even when identical.

The leaf is `nyash.string.code_point_index_of_v1(const NyrtStringOperandV1*,
const NyrtStringOperandV1*, int64_t*) -> uint32_t`. It returns only 0 (writes
output) or 2 (preserves output). Descriptor, lease, generation and exact Text
checks are shared with length. Leased inputs take the lease lock then registry
lock once each, validate both occurrences, and search borrowed backing without
cloning. Output is written after releasing locks. C shares length's strict row
checks and prologue allocation, adding distinct operand-role names; status
other than 0 goes to invalid, never a source Fault edge.

The old Invoke `kind:string_index_of` and
`nyash.string.checked_index_of_v1` are retired; old physical documents reject.
The raw `indexOf_hh`, two-argument indexOf and compatibility text-state routes
remain separate. Removing the search Fault edge can remove its exclusive
cleanup copy; executable Normal and remaining concatenation/call Fault paths
retain their original acquisition, transfer and End responsibility and order.

String comparison transport (2026-11-10) adds the normal v2 row
`{"op":"string_compare","dst":D,"comparison":"eq","left":T,"right":T}`.
It has exactly these five keys; comparison is eq, ne, lt, le, gt or ge.
Both inputs use the same four Text
representations and positional validation as the other normal reads. Its Bool
result uses the existing i64 0/1 representation; Copy and PHI preserve that kind.
It has no frame, site, ownership transition or Normal/Fault successor.

The leaf is `nyash.string.compare_text_v1(uint32_t op,
const NyrtStringOperandV1*, const NyrtStringOperandV1*, int64_t*) -> uint32_t`.
Opcodes 0 through 5 mean eq, ne, lt, le, gt, ge respectively. It compares Unicode
scalar sequences without normalization or locale, borrowing both inputs through
the shared Text helper. Status 0 writes Bool; status 2 leaves output untouched;
it never returns 1. C selects this export by row op, not operand count, and
shares descriptor/output prologue slots and invalid-exit handling with search.
The checked Invoke operation `kind:string_compare` and its checked export stay
separate for mixed/null contracts; normal-row keys are not valid operation keys.

Scalar PHIs may carry I64 or BOOL only. Their leading group uses the existing
physical predecessor/value relations; no resource provenance is merged. Kind
equality components must have one consistent defining kind, independent of
block order; conflicting or unseeded components reject. Branch requires BOOL.
Non-null edge arguments, duplicate predecessor inputs, entry backedges, and a
PHI before a required row-zero Normal projection remain rejected.

The indexed flow replacement stores exact block-entry Fault/resource states.
Unseen blocks enqueue once; equal incoming states need no replay; differing
states reject, including backedges. Every supplied block must be reachable.
Existing Normal/Fault transfers and pending-result discharge stay authoritative;
native-array admission is not widened. This finite analysis does not prove
runtime termination. Map/key/outcome placement may be reinitialized at the same
address only after successful matched dispose and expiry of all prior borrows.
V4 must preserve init/operation/dispose chronology on both Normal and Fault;
an empty obligation state must not conceal an undisposed placement lifetime.
Emission uses one forwarding label per physical incoming edge to a PHI block,
shared by ordinary, object and Map emission, including synthetic Fault branches.
LLVM labels implement supplied edges and never issue source control meaning.
Malformed/type/resource failures terminate before target or artifact creation.
The acceptance terminal is the unchanged source-called G0 executable returning
3; parser acceptance, source publication and isolated LLVM tests do not prove it.

Decision (2026-09-07): replace the untagged v1 document, retaining one parser
and one V4 physical consumer. Schema is exactly
`hako.published-lifecycle-physical-program.v2`. Function keys are exactly
`name, role, receiver, params, entry, blocks`. Root uses `receiver:null` and
`params:[]`; Birth uses an explicit receiver ValueId (u32) and source-ordered
`params:[{"value":11,"representation":"kind_payload_v1"}, ...]`. Params omit
receiver. They share the existing SSA namespace; receiver, params and other
value definitions must not collide. No redundant ordinal/arity/lane fields.

Birth call keeps `target, receiver, args, dst` with `dst:null` for Unit;
args become `[{"kind":1,"value":21}, {"kind":2,"value":22}]`. Kind is an
unsigned JSON integer; value is the existing payload SSA ValueId (u32), not
another literal copy. Explicit Bool is
`{"op":"const_bool","dst":22,"value":true}` with a JSON boolean only.
Integer(1) and Bool(true) remain different definitions. Call kind must agree
with payload representation; malformed/unknown keys, values, references,
dominance, arity, target or kind disagreement reject before LLVM/artifact.
Other root/layout/operation/edge keys keep their existing closed contracts.

Object field `storage_kind` remains the unsigned wire value1 for I64, named
`HAKO_LLVMC_LIFECYCLE_STORAGE_I64` in Rust physical input and the shared C
header. It is independent of Birth actual kind and source type. Unknown storage
tags reject before artifact output; no value, layout or ABI revision changes.

MIR keeps receiver + N logical parameters. LLVM projects these once into
`ptr frame, i64 receiver, (i32 kind, i64 payload) x N`; existing physical_ordinal
remains the MIR parameter index. Birth formal has TAGGED representation, root
ConstBool has BOOL, object identities have HANDLE, and scalar arithmetic/result
has I64. Tagged Copy preserves both lanes. Add and I64 return cannot read tagged
payload or HANDLE as an integer. Every tagged FieldSet consumes the kind check
and its existing Fault/Normal edges according to the scalar decision above.

The v2 validator replaces the v1 validator/export and their host/internal V4
callers in the same schema implementation. V4 compile keeps its pointer ABI
and symbol, but becomes v2-document-only. Old v1 schema and numeric-array
params/args reject without default tags before target-session/temp-output work.
FaultFrame/status ABI and runtime descriptor stay v1: the changed revision is
the compiler physical document, not the runtime frame. V2 replaces v1 in the compiler serializer, validator export and V4 consumer.
The selected host now passes the same completed v2 input through exact numeric
capability and V4 compile, using an explicit runtime session. Capability binds
runtime obligations to physical borrow identity, exact FieldSet/value, canonical
field/layout and retained tagged formal coverage. Generic OBJ admission is
unchanged. Default source CLI acceptance and old transport retirement remain
separate acceptance requirements; host-test execution alone does not close them.

Object realization (2026-09-10) is invocation-local as well: the selected V4
consumer keeps the existing LLVM18 TargetMachine session, parses the emitted
file-backed LLVM text with `LLVMParseIRInContext`, verifies it with
`LLVMReturnStatusAction`, checks the module target/data layout without repairing
drift, and emits the temporary object through `LLVMTargetMachineEmitToFile`.
The lifecycle object stage has no `llc` subprocess, retry, fallback, or shared
TargetMachine/cache. LLVM buffers, modules, contexts, diagnostics, and the
TargetMachine are disposed before the session closes; object publication still
uses the existing nonempty check and same-directory atomic rename.

### `include/nyrt_dynamic_call_slot_v2.h` and `include/nyrt_dynamic_text_scan_v1.h`

The selected Boundary AOT CheckedCallOut lane uses the versioned CallSlot
wire and TextScan entry declarations. The headers own fixed-width transport,
entry, ABI, and wire vocabulary only:

- `hako.text.scan.substring.v1` has logical arguments `(receiver, start, end)`
  and produces an EndAuthorized host-handle result;
- `hako.text.scan.index_of.v1` has logical arguments `(receiver, needle)` and
  produces an ImmediateI64 result with no lease;
- both entries write semantic Normal/Fault and payload/disposition/lease data
  to `HakoDynamicV2CallOutV1`; the `uint32_t` return is transport status.

The C physicalizer consumes the site-id projection and emits direct calls
plus local trap paths for malformed transport, wire, or lease status.
Provider choice stays outside physicalization. Backend contract failures
reject without producing a semantic Fault or a fallback. Link, artifact
validation, and live publication remain later W6 transactions.

The AOT JSON handoff reports each site's source block, receiver/arguments,
Normal/Fault landing, Normal-result block/index, effect, and the three End
cutpoints. Boundary C1 checks these facts against the actual MIR JSON
terminators, instructions, and incoming edges before object emission.
Each site defines its Normal result exactly once, as the first non-PHI
instruction in the dedicated Normal landing targeted by that site's
terminator. JSON carries the projection for this check.

When C1 splits one MIR edge into validation/trap blocks, its physical CFG
projection also issues the exact LLVM predecessor label keyed by the original
MIR predecessor and successor. PHI lowering consumes that edge-keyed row; it
does not infer labels from naming conventions or reuse one tail label for all
successors of a block. The projection is closed before LLVM output and any
missing, duplicate, dangling, or emission-drift row rejects the candidate.

Wire failures are backend contract violations, not semantic Faults: C1 traps
on nonzero transport status, unknown status/tag/disposition, Suspended,
malformed reserved/lease fields, an I6 EndAuthorized host-handle payload of
zero, or a Fault code outside the header's fixed `1..=8` range. I7's
ImmediateI64 zero is valid. Only a known semantic Fault code reaches the MIR
Fault landing.

### W6 explicit static link boundary

The selected Boundary W6 route uses the versioned link symbol:

```c
int hako_llvmc_link_obj_v2(
    const char* object_path,
    const char* temporary_executable_path,
    const char* runtime_archive_path,
    const char* extra_link_flags,
    char** error_out);
```

`runtime_archive_path` is resolved once by the Rust `--nyrt` caller and is
passed as an exact archive path. The selected route does not temporarily set
or rediscover `NYASH_EMIT_EXE_NYRT`; the unversioned four-argument symbol is
compatibility-only. This ABI fixes link-input authority; it does not publish an
executable or issue runtime addresses.

### `include/hako_dynamic_v2_artifact_descriptor_v1.h`

Selected Dynamic Boundary objects and linked executables contain exactly one
fixed `.hako_dynamic_v2_descriptor` section and the global descriptor symbol
named by this header. The layout carries the two canonical CheckedCallOut site
IDs, entry IDs/symbols/arities, contract/profile, ABI/wire revisions, registry
generation, and PlanStamp. It is a physical projection of final candidate
metadata, not another semantic or provider authority.

The Rust W6-D transaction observes the actual object, explicit runtime archive,
and temporary executable; it checks descriptor parity and exact symbol state,
records all three artifact digests, and issues one move-only static link
receipt. Failure removes the temporary candidate and preserves the previous
final path. Final rename and production activation remain exclusively W6-E;
`RuntimeExecutablePlan`, `dlopen`/`dlsym`, provider reselection, fallback, and
retry are not part of this static direct-symbol lane.

### Selected static compiler V2 retained invocation

Decision (2026-09-09): the compiler boundary retains one parsed document across
open, exact-coordinate Named query, frame planning, compile and close. This is
compiler ABI ownership, not a change to runtime Map copy/clone or checked Home
transfer. Static host and raw/Core literal activation is implemented; callable generic/checked
consumer selection remains an open source boundary.

Open checks API arguments, rejects ambient harness replay, parses the input,
and initializes the existing HakoLlvmcInvocation at its final address. The
existing allocation config capture runs once: runtime flags and exact-slot
helper are retained by value. The initialized invocation cannot move because
Named outcomes borrow its config. Query returns the existing finite observation
status; it does not activate rows or run schema/definition/core validation.

Compile checks invocation/output and replay again, then uses the existing order:
V2 frame bind, call-row activation, staging, core validation/emission, residual
checks, artifact publication. Core retains its schema/pinned/exact-seed/Dynamic/
generic ordering. Compile does not reparse, recapture allocation configuration,
reselect observed Named consumers or retry through V1. Close frees the same
invocation after success, error or cancellation, before the host unloads C.

Error precedence is stage-specific: invalid JSON syntax fails at open, before
any later frame exists. A syntactically valid but schema-invalid document may
be retained; compile frame/row errors then precede core schema errors. V1's
row-before-file-parse precedence is not promised for this new ABI. Query's
ProgramUnavailable/StorageFailed observations remain distinct from schema errors.

Acceptance includes dual-invalid replay/JSON, JSON/future-row, schema/frame and
schema/valid-frame cases, with no object publication, no active rows after
compile, and one document destruction. Existing non-allocation ambient settings
and process-global call-row storage remain separate concurrency obligations;
this contract does not claim all settings frozen or parallel compile safety.


### Selected ordinary-instance borrowed formal ingress

Decision (2026-10-01): accepted compiler ABI construction, activation pending.
Source OpaqueHandle remains an opaque parameter contract; its wire is not an
Integer source proof. The existing normal package owns exact caller/formal
relations and selected-use coverage. One aligned BorrowedTaggedValue carrier
occupies one source/MIR parameter ValueId and expands only at final lifecycle
ABI projection to i32 kind + i64 payload. MIR parameter counts/bindings and
physical_ordinal stay unchanged. This does not change runtime/plugin ABI.

The selected ordinary formal representation is `borrowed_kind_payload_v1`,
separate from Birth `kind_payload_v1`. Kinds: 1 immediate I64, 2 canonical
Bool (payload 0/1), 3 borrowed typed-object-store handle. Unsupported kinds and
host/boxed handles without their own source producer/lifetime contract reject;
Map tag 3 does not authorize a host-handle lookup or typed-object release.
Boxed integer bits never become immediate I64 by inspection.

The exact actual wire is `{kind,value}`: numeric kinds 1/2/3 for source-issued
classes, or `kind:"tagged"` for an original selected formal/Copy. Kind 3 must
trace to a canonical live new-object producer or verified receiver, not merely
a HANDLE lane/nonzero payload; array/null/nullable results do not prove it.

Every incoming call to a changed internal definition must carry its exact
selected actual/formal relation. Constant-tag and forwarded-pair actuals are
exclusive transport forms; Copy/forwarding preserve both lanes and domain.
No raw-I64 entry alias or default-tag adapter reaches the changed definition.
Callee receipt is BorrowForCall, with no retain/transfer/End. Caller roots stay
live through Normal/Fault and existing caller-owned cleanup remains once-only.

Ingress alone admits ignored, Copy and exact selected call-argument forwarding
uses. All uses require source closure and physical corroboration before effects.
Raw arithmetic/comparison/branch, scalar store/projection, return, Phi, rebind
and nonselected calls reject until their own checked operation contract exists.
Final publication rejects these tagged uses before JSON/artifact; C admission
corroborates TAGGED kinds and primitive operand requirements. No retry occurs.

Ordinary unselected/legacy/S6C signatures and static exact-I64/Map contracts
remain on their own source products. The selected carrier is installed through
the existing Ordinary source scope before body lowering, never inferred from
metadata defaults. Birth's currently admitted kind set remains 1/2.

Implementation/acceptance ownership:
[opaque ordinary-formal ingress D0](../../development/current/main/investigations/mirbuilder-app-mimalloc-opaque-formal-ingress-d0-2026-10-01.md).
Retained ArraySet and ordered Add/result-destination contracts are separate;
this Decision does not activate them or claim whole-app completion.

### Fault ABI numbers

The [Fault ABI manifest](../../../spec/runtime/fault_abi_v1.toml) owns the
reason numbers, checked status values, process Fault exit, Dynamic tags and
String operand kinds. The Rust and C declarations are generated. Checked
status values are Normal 0, Fault 1 and InvalidContract 2. Process Fault
projection uses exit 70.

The Dynamic tag domain is Null 0, I64 1, Bool 2, handle 3, borrowed Text 4
and typed-store borrow 5. Finite input domains enumerate Null, I64, Bool
and Text only. Dynamic invocation operand kinds and String operand kinds
have separate numeric domains. A String operand of kind 5 borrows a live
Dynamic carrier.

### Closed EXE user-box Dynamic dispatch

The V4 program may publish a `dynamic_dispatch` table. Each row binds
`(object_id, selector, arity)` to ordered parameter contracts and one published
function ordinal. The compiler issues rows from the original callable declarations
and completed Normal returns. The C backend checks the physical receiver,
parameter representations and I64 returns before generating an internal thunk.

The Dynamic invocation wire uses `kind = 1, tag = 5` for a borrowed typed-store
handle. The live handle comes from the exact source-backed borrow, and its
allocation must carry the address of the current program descriptor. The
existing tagged host/weak domain uses tag 3. Within the selected compiler
transport the C encoder emits tag 5 for an original typed-store actual and
preserves it when forwarding the original pair.

An invocation argument can also use `kind = 1, tag = 4` with a pointer to
the existing, aligned borrowed Text descriptor as its payload. Its backing
bytes or lease stay live while later arguments are evaluated and until the
call returns on Normal or Fault. The thunk receives the same tag and payload
for an unannotated formal. A declared i64 formal rejects a valid Text argument
before body entry. Invalid descriptors fail the ABI check.

The [Dynamic invocation header](../../../include/nyrt_dynamic_invocation_v1.h) defines
`nyash.object.checked_new_in_program_v1` and
`nyash.dynamic.checked_invoke_program_v1`. In a selected image the allocation
entry stamps the handle during insertion into the existing SafeMutex store.
The checked invoke finds the live same-image receiver and acquires its pin under
the store lock. The thunk runs after unlock. Its return releases the pin on
both Normal and Fault. End checks the pin before changing the store. Normal
returns one End-authorized I64 carrier, and Fault preserves the previous out
value. A Fault from the thunk retains its original diagnostic.

The invocation diagnostic uses reason 400 with detail 2 for an absent provider
or detail 4 for an incompatible invocation argument. Checked comparisons
reuse the tagged-integer read to distinguish valid mismatched tags from
malformed inputs. Operator TypeError records reason 302 at the verified
comparison site with zero detail words. The site supplies the source location.

### Synchronous borrow of a Dynamic carrier

An ordinary call can carry `{"kind":"borrowed_carrier","value":<ValueId>}`
for the exact original ValueId of a live caller-owned Dynamic carrier. The
payload can enter an opaque borrowed formal. For an `integer_view` formal,
the caller checks the original tag on the call's existing Fault edge before
the callee enters. C independently checks the original ValueId and the
caller's live End obligation on every reaching edge.

`nyash.dynamic.checked_borrow_tagged_v1` takes the existing fault frame and
site, the carrier token, and distinct caller-allocated Text descriptor, tag,
and payload outputs. On Normal it publishes the original null (tag 0 and
payload zero), I64 (tag 1), Bool (tag 2) or Text (tag 4). The Text output uses
the existing kind 5 `NyrtStringOperandV1` descriptor containing the same
token. Its address is the tag 4 payload, and only Text writes the descriptor.
The synchronous call and its nested calls may read that descriptor while
the caller's token lives. The borrower neither copies Text on entry nor
takes the End obligation. An escaping result needs independent ownership.
The Dynamic invocation reader uses the same descriptor validation when it
receives a forwarded tagged Text. For kind 5 it passes the original token
to the provider for the synchronous operation.

A Box or Weak payload, invalid token, or malformed output boundary returns
`InvalidContract` without writing outputs, recording a Fault or allocating a
host handle. Text consumers read kind 5 through the checked Text operand
reader. It holds the immutable StringBox only for the duration of the read.

### Accepted task-4 null/object-view extension (actuals landed; field view pending)

Decision (2026-10-03): extend only the selected compiler-private
`borrowed_kind_payload_v1` corridor. NULLACTUAL-S0 landed (2026-10-04):
the actual consumers now admit kind 0 with payload exactly 0 for a
source-issued null value beside `nullable_typed_object` below; kinds
1/2/3 retain their meaning. This changes neither Birth's
`kind_payload_v1` nor runtime/plugin ABI. It adds no MIR parameter or
carrier. All selected Rust/JSON/C consumers switched together; old
consumers may reject the extension and are not compatibility adapters.
The guarded field-view half below remains pending for PARAMFIELD-S0.

The new actual spellings retain the exact `{kind,value}` row:

- `kind: 0`: an exact source null producer, never Integer(0), Bool(false), a
  Unit completion, or an arbitrary zero handle.
- `kind: "nullable_typed_object"`: an owned received-nullable result whose
  exact selected call, Normal projection, `NullableObject(C)` source claim
  and caller root/lifetime are co-sealed. Only this producer authorizes the
  final ABI owner to select kind 0 for its null result or kind 3 for its live
  typed-object result. The non-null branch must preserve canonical object C.
- `kind: "tagged"`: the existing original formal/Copy forwarding, preserving
  both lanes and their provenance, including the authorized null arm.

BorrowForCall consumes nothing. A received-nullable Home stays caller-owned
through Normal/Fault and is released once by its existing checked cleanup;
the callee has no retain, transfer or End. Unsupported host/boxed/array domains,
wrong producers/classes, dead roots and malformed tag/payload pairs reject.

The borrowed formal remains source OpaqueHandle. A guarded field read borrows
an object-class view only when the complete selected incoming/forward graph
proves one canonical object class: typed Home/entry-receiver source facts and
sealed received-nullable result claims are seeds; null contributes no class.
Every forwarding dependency must be resolved. Conflicting classes, scalar or
unknown incoming arms, a null-only cohort and an unseeded forwarding cycle
cannot authorize that view. These failures restrict the field-view profile,
not the existing mixed-domain transport profile. Class selection never uses
the first caller, field names, MIR types, payloads or backend layout.

The view is retained in the existing ledger and projected through the aligned
parameter descriptor as optional `borrowed_object_view` (canonical object ID;
absent for transport/scalar-only parameters). It adds no physical ABI lane.
C's existing invocation index corroborates incoming classes with that row;
it does not infer a class from a callee FieldGet. Existing `object_field_get`
remains the sole scalar-field physical operation: tagged bases require that
view, the exact CanonicalFieldRef, non-null path coverage and the borrowed
lifetime. The final owner checks kind 3 before the existing checked accessor;
unknown class/slot and operand drift reject before artifact output. The initial
profile admits exact scalar-I64 fields only, with no borrowed object escape.

The compiler maps the explicit MIR `NullCompare` row to the same existing
five-key `borrowed_null_compare` schema (`op`, `dst`, `lhs`, `rhs`, `predicate`).
Ordinary MIR Compare always maps to `compare`; serialization does not select a
null observation by scanning definitions. This changes no C export, runtime
entry, descriptor or schema version.

`borrowed_null_compare` tests kind 0, not payload zero; well-formed kinds 1/2/3
compare unequal to null without obtaining an Integer/object view. Its null
operand must retain exact source/producer identity. Operation and use closure,
Numeric field-write range checks and atomic publication remain authoritative.
Detailed slices and pending activation are owned by the
[task-4 card](../../development/current/main/investigations/mirbuilder-app-mimalloc-lite-opaque-checked-compare-task4-d0-2026-10-03.md).

### Checked indexed writes of Text and Dynamic values

`nyash.array.checked_set_text_v1(frame: ptr, site: u64, array: i64,
index: i64, text: ptr) -> u32` and
`nyash.array.checked_set_dynamic_v1(frame: ptr, site: u64, array: i64,
index: i64, carrier: u64) -> u32` store the Array's own copy of a borrowed
value into a plain ArrayBox. `index == length` appends. An out-of-range index
and a typed-element mismatch record the existing Set Faults before any
mutation; a malformed handle, descriptor or carrier returns InvalidContract.
The caller keeps its own value and its End obligation on every outcome.

`nyash.array.checked_append_null_v1(frame: ptr, site: u64, array: i64) -> u32`,
`nyash.array.checked_set_bool_v1(frame: ptr, site: u64, array: i64,
index: i64, value: u32) -> u32` and
`nyash.array.checked_set_null_v1(frame: ptr, site: u64, array: i64,
index: i64) -> u32` write a Bool (exactly 0/1) or `null` with its own kind,
under the same Faults.

`nyash.array.checked_set_f64_v1(frame: ptr, site: u64, array: i64,
index: i64, value: double) -> u32` writes a Float with its own kind, under the
same Faults.

The Dynamic value tag `NYRT_DYNAMIC_TAG_F64_V1` (6) carries the IEEE bits of a
Float in the payload. It is not an Integer view: integer readers report a
TypeError for it.

### Checked append of a borrowed Dynamic Array element

`nyash.array.checked_append_dynamic_v1(frame: ptr, site: u64, array: i64,
carrier: u64) -> u32` appends the language value of a live caller-owned result
to a plain ArrayBox. Text is independently copied. Integer, Bool, and null
retain their exact kinds. The append leaves the caller's End obligation in
place on every outcome.

A malformed or stale carrier, an unsupported payload, or a foreign Array
handle returns InvalidContract. The existing typed-element check records a
mismatch at the push site before mutation. Neither failure changes the Array.

### Compiler transport boundary (separate from the kernel and plugin ABIs)

The selected constructor lifecycle compiler ingress with options is
`hako_llvmc_compile_published_lifecycle_physical_v4_with_options`, declared in
`lang/c-abi/include/hako_llvmc_ffi.h`. It borrows one completed
`hako.published-lifecycle-physical-program.v2` input and explicit target/runtime
session for a synchronous call. The required options are also borrowed for the
call. Revision 1 has three `uint32_t` fields, `revision`, `byte_size`, and
`opt_level`. New Rust hosts require the options symbol from the shim. The
four-argument `hako_llvmc_compile_published_lifecycle_physical_v4` still
compiles at O0 through the same implementation. V4 applies LLVM 18's
`default<O1>` pass pipeline and codegen `Less` for requested level 1.
Requested levels 0, 2, and 3 use no IR passes and codegen `None`.

V4 publishes an object only after validation
and code generation succeed; selected failures do not retry compatibility.
Rust host transport availability is gated by Cargo `plugins`, including this
V4 entry. Without that feature the same Rust signature returns
`capi not available (plugins feature disabled)` without entering the C library;
there is no compatibility retry or artifact publication. This host build feature
does not specify the runtime plugin loadset of the generated program.

The input contains the compiled-entry contract and referenced layouts. Rust normal
finalization owns the completed semantic handoff and module until its synchronous
consumer callback finishes; it also owns lifecycle admission and the selected
storage profile. The published view borrows these products and observes selection
without rewriting its generic structural route. Generic module-only construction
cannot select lifecycle; Unit observation does not imply physical admission.
Lifecycle presence is a boolean observation; finalization validates borrowed
functions, including Return-only retained Birth, without retaining a second set
of instruction coordinates. The physical program retains its required coordinates.
This ownership
boundary does not transfer semantic issuance to the backend/runtime session. Source
meaning is issued before this boundary; neither JSON nor C reconstructs it.

The experimental lifecycle frame V2, companion-body V2 and pending-body V3
compile symbols and row ABI are retired. Static-method V1 remains unchanged.
`hako_llvmc_validate_published_lifecycle_physical_v2` remains structural/SSA
validation only, with no executable admission or object publication. The target
session descriptor and runtime Fault ABI are unchanged. This compiler transport
is not another canonical runtime/plugin ABI.

For static/free/Print/array published ingress, every Global Call requires its exact
row (Print, FreeFunction or StaticBoxMethod). The shared peek returns malformed
on required absence before the prepass or either emitter can use legacy plan/name
dispatch. Present-invalid, duplicate and residual checks remain mandatory; explicit
generic ingress without a published session is unchanged. This is an input-contract
restriction with unchanged row layout/revision, not full non-Global disposition
coverage or concurrent-compile support.
Published Call(Extern), with or without a row, rejects at that same shared peek
before extern-plan/name dispatch, matching Rust host admission. This does not
restrict generic no-session Extern or the independent ExternCall opcode.

Construction distinguishes `Named(String)` from `IntrinsicArray`. Named bodies
retain `newbox/type`; intrinsic bodies use `newbox/target:{kind:intrinsic_array}`
with empty args and require an exact kind8 `IntrinsicArrayNew` frame row. Its
required dst permits ValueId0 but rejects UINT32_MAX. Only DST_PRESENT is set;
symbol/arity/site_id/receiver/index/value are absent or zero. Row layout and runtime
ABI are unchanged. Allocation alone selects the published session.

Both entry and nested prepasses peek; emitters take once. Missing/wrong/duplicate
or residual rows, ambiguous type+target, unknown targets and malformed payloads
reject before object output. Generic and legacy name-only ingress cannot repair
an intrinsic target. Shared raw/typed-local and Core Array producers preserve this
target. Materialized untyped empty/populated/nested and plain/generic shadow
sources execute through EXE and independently linked OBJ. Numeric Array<T> literal locals now reach this selected entry from materialized
Script source with one claim and matching refreshed LocalInit carrier. OBJ/EXE
still reject before artifacts at typed_array_contract_backend_unsupported. Loop
remains stopped at source admission. These stops do not establish downstream execution. See the
[construction design](../../development/current/main/design/collection-literal-construction-ssot.md).
