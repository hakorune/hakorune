# RuntimeData Dispatch Contract

Status: accepted  
Applies to: LLVM/AOT `RuntimeDataBox` method lowering

## Overview

`RuntimeDataBox` method calls in LLVM/AOT are routed to kernel exports:

- `nyash.runtime_data.get_hh(recv_h, key_any) -> i64`
- `nyash.runtime_data.set_hhh(recv_h, key_any, val_any) -> i64`
- `nyash.runtime_data.has_hh(recv_h, key_any) -> i64`
- `nyash.runtime_data.push_hh(recv_h, val_any) -> i64`

These symbols are implemented in `crates/nyash_kernel/src/plugin/runtime_data.rs`.

Array receiver が型確定している callsite では、array-specialized route
（AS-03）を使う場合がある:

- `push -> nyash.array.slot_append_hh(recv_h, val_any) -> i64`
- `get -> nyash.runtime_data.get_hh(recv_h, key_any) -> i64`
- `set -> nyash.runtime_data.set_hhh(recv_h, key_any, val_any) -> i64`
- `has -> nyash.runtime_data.has_hh(recv_h, key_any) -> i64`

さらに key が i64 と判定できる callsite では、
array-specialized route を整数キー版へ縮退できる（AS-03b）:

- `nyash.array.slot_load_hi(recv_h, idx_i64) -> i64`
- `nyash.array.slot_store_hih(recv_h, idx_i64, val_any) -> i64`
- `nyash.array.slot_store_hii(recv_h, idx_i64, val_i64) -> i64`（AS-03c）
- `nyash.runtime_data.has_hh(recv_h, idx_i64) -> i64`

`push` は integer-key 縮退を持たず、AS-03 でも `nyash.array.slot_append_hh`
を使う。`has` はこの wave では常に `nyash.runtime_data.has_hh` を使う。

これらは array/runtime_data plugin surface で実装され、
`runtime_data` の ArrayBox 契約と同一の戻り値意味を持つ。

## Receiver Dispatch

`recv_h` runtime type decides behavior:

- `ArrayBox`
  - `runtime_data.get_hh`: index read
  - `runtime_data.set_hhh`: set/append (`idx == len` append)
  - `runtime_data.has_hh`: bounds check (`0/1`)
  - `runtime_data.push_hh`: append
- `MapBox`
  - `runtime_data.get_hh`: key lookup (missing key returns `0`)
  - `runtime_data.set_hhh`: key set
  - `runtime_data.has_hh`: key existence check (`0/1`, missing key returns `0`)
  - `runtime_data.push_hh`: unsupported (`0`)
- other types: fail-fast return `0`

### Array index semantics (contract)

For `ArrayBox` receiver:

- negative index:
  - `runtime_data.get_hh` returns `0`
  - `runtime_data.set_hhh` returns `0`
  - `runtime_data.has_hh` returns `0`
- index in range:
  - `runtime_data.get_hh` returns element value (mixed i64/handle contract below)
  - `runtime_data.set_hhh` returns `1`
  - `runtime_data.has_hh` returns `1`
- index == len:
  - `runtime_data.set_hhh` appends and returns `1`
  - `runtime_data.has_hh` returns `0`
- index > len:
  - `runtime_data.set_hhh` returns `0`
  - `runtime_data.has_hh` returns `0`

Key decode contract for `runtime_data.get_hh/set_hhh/has_hh` on `ArrayBox`:

- `key_any <= 0`: treat as immediate index directly
- `key_any > 0`:
  - if `key_any` is a live handle to `IntegerBox`, use that integer value
  - if `key_any` is a live handle to `StringBox` and parseable as `i64`, use parsed value
  - otherwise, treat `key_any` itself as immediate index

This keeps positive immediate indices stable even when unrelated positive handles are live.

## Return Contract

`get_hh` return is intentionally mixed to match RuntimeData semantics:

- `IntegerBox` result: raw integer `i64`
- `BoolBox` result: raw `0/1`
- other boxed values (`StringBox`, `ArrayBox`, `MapBox`, etc.): host handle `i64`
- failure/not found/unsupported: `0`

`set_hhh` returns:
- `1` when mutation succeeds
- `0` on invalid receiver/invalid index/unsupported path

`has_hh` returns:
- `1` true
- `0` false or invalid receiver/path

`push_hh` returns:
- new array length for `ArrayBox`
- `0` otherwise

Related ABI note (legacy, non-runtime_data route):

- `nyash.array.set_h` and `nyash.map.set_{h,hh}` keep legacy completion code `0`
(apply/no-op is not encoded in return code).

Selected C checks an explicit `: usize` return after Normal cleanup. Fault
115 (`NYRT_FAULT_REASON_RETURN_CONTRACT_VIOLATION_V1`) preserves the output
slot and records the callee return site. The first detail identifies
negative-to-unsigned (1), out-of-range (2), or runtime-type-mismatch (3).

## Lowering Rule (SSOT)

For MIR method calls where `box_name == "RuntimeDataBox"` and method in `{get,push,set,has}`,
LLVM lowerers must use shared dispatch helper (`runtime_data_dispatch.py`) and follow:

- default: `nyash.runtime_data.*`
- AS-03 成立時（ArrayBox receiver + arity/key条件）:
  `push -> nyash.array.slot_append_hh`, `get/set/has -> nyash.runtime_data.*`
- AS-03b 成立時（AS-03 + key VID が i64/integerish）:
  `get -> slot_load_hi`, `set -> set_hih`, `has -> nyash.runtime_data.has_hh`
- AS-03c 成立時（AS-03b + value VID も i64/integerish）:
  `set -> set_hii`

Implemented in:
- `src/llvm_py/instructions/mir_call/method_call.py`
- shared helper: `src/llvm_py/instructions/mir_call/runtime_data_dispatch.py`

## E2E Contract Fixture

The LLVM/AOT route is pinned with a prebuilt MIR fixture that forces
`RuntimeDataBox` dispatch for `push/get/has/set`:

- fixture: `apps/tests/phase29x_runtime_data_dispatch_e2e_min_v1.mir.json`
- smoke: `tools/smokes/v2/profiles/integration/apps/phase29x_runtime_data_dispatch_llvm_e2e_vm.sh`

Smoke checks:
- IR contains the pinned active symbols for each method:
  - `push -> nyash.array.slot_append_hh`
  - `has -> nyash.runtime_data.has_hh`
  - `get -> nyash.runtime_data.get_hh` または `nyash.array.slot_load_hi`
  - `set -> nyash.runtime_data.set_hhh` または `nyash.array.slot_store_hih/slot_store_hii`
- compiled executable returns `rc=4`

### Primitive Array state-write outcomes

The native Array state owner retains structured outcomes for i64, Bool and F64
stores and appends, and for i64 insertion. Invalid index,
unsupported storage and element-contract rejection are distinct internal errors;
contract failures retain the existing runtime-type-mismatch,
negative-to-unsigned or out-of-range reason. Returned validation failures do not
change storage or length. Validation and mutation use the same Array state lock,
so shared aliases observe the installed contract. Primitive append also determines
the end position and returns the committed length under this lock; concurrent
appends through shared aliases neither overwrite one another nor return duplicate
positions. Indexed store and append reuse the same primitive mutation owner.
This guarantee covers the raw integer append caller and the i64/Bool/F64 arms
of generic kernel append. Boxed append also retains its structured result under
that same state gate; its existing raw projection still returns committed length
or -1, including unchanged integer promotion and mixed-storage behavior.
Insert checks the current length, storage and element contract before shifting
the suffix under that same lock. Its valid range includes the end and zero in
an empty array. An i64 payload retains its integer meaning even when its bits
equal a live handle. The legacy Any Insert retains its existing conversion and
success/failure projection of 1/0.

Existing `slot_store_*_raw` booleans and kernel sentinel results keep their
compatibility meaning. Typed Script C execution remains stopped pending its
final input and physical consumer.

### Checked native Array ABI v1

The `nyash.array.checked_*` exports consume the existing Array state operations,
with caller-owned FaultFrame storage. They do not determine source annotations,
select an alternate storage backend or decode generic integer/handle carriers.

| Export (under `nyash.array.`) | Arguments after frame pointer | Result |
| --- | --- | --- |
| `checked_new_v1` | u64 site, i64* out | New native Array handle written only on Normal |
| `checked_claim_v1` | u64 site, i64 handle, u32 tag | Install/adopt the supplied element contract |
| `checked_append_i64_v1` | u64 site, i64 handle, i64 value | Integer append; even a value equal to a handle stays integer |
| `checked_insert_i64_v1` | u64 site, i64 handle, i64 index, i64 value | Insert an integer at the supplied position and shift the suffix |
| `checked_append_bool_v1` | u64 site, i64 handle, u32 value | Exactly 0/1 Bool append |
| `checked_append_null_v1` | u64 site, i64 handle | Append `null` |
| `checked_set_bool_v1` | u64 site, i64 handle, i64 index, u32 value | Exactly 0/1 Bool write |
| `checked_set_null_v1` | u64 site, i64 handle, i64 index | Write `null` |
| `checked_set_f64_v1` | u64 site, i64 handle, i64 index, double value | F64 write with bit-preserving payload transport |
| `checked_append_f64_v1` | u64 site, i64 handle, double value | F64 append with bit-preserving payload transport |
| `checked_append_text_v1` | u64 site, i64 handle, strict String operand* | Borrow Static/Owned Text and append an independent canonical String copy |
| `checked_text_end_v1` | u64 site, i64 handle | Retire an unclaimed Text-only Array residence once, then release its handle |

All return u32 Normal=0/Fault=1/InvalidContract=2. Explicit element tags are
`1=i8, 2=i16, 3=i32, 4=i64, 5=u8, 6=u16, 7=u32`; source enum discriminants
are not wire values. Null/malformed frame, null allocation out, unknown tag,
Bool outside0/1, invalid/non-Array handle and primitive append/insert UnsupportedStorage
are InvalidContract, without recording a source Fault. A live nonnull frame
must be aligned, exclusively borrowed and initialized until disposal; output
storage must be writable and nonoverlapping. Header checks cannot validate
arbitrary foreign pointers.

Returned claim/write rejections leave Array storage, length and installed
contract unchanged. Success remains Normal when the frame already retains a
Fault. Only returned Fault records diagnostics; existing first/suppressed/overflow
behavior and final-owner reporting/disposal apply.

| Diagnostic reason | details[0] | details[1] |
| --- | --- | --- |
| ARRAY_CLAIM_CONFLICT=200 | requested wire tag | 0 |
| ARRAY_EXISTING_ELEMENT_MISMATCH=201 | checked i64 existing index | subtype |
| ARRAY_APPEND_ELEMENT_MISMATCH=202 | subtype | 0 |
| ARRAY_INSERT_BOUNDS=206 | signed index | 0 |
| ARRAY_INSERT_ELEMENT_MISMATCH=207 | subtype | 0 |

Subtypes are `1=runtime-type-mismatch, 2=negative-to-unsigned, 3=out-of-range`.
Unknown internal reasons or an unrepresentable index are InvalidContract before
recording, without a generic fallback diagnostic. Claim's noninteger-storage
adoption error, including InlineRecord, remains ExistingElementMismatch
(index0,type mismatch) and maps to Fault201/[0,1]. This differs from primitive
append's UnsupportedStorage capability error; no storage precheck/reclassification
is performed by the kernel.

Checked Insert returns a bounds Fault for a negative index or a position
beyond the current length of supported storage. Unsupported storage returns
InvalidContract even when the index is out of range. On returned failure the
write commits nothing. Storage growth and reboxing retain the host allocator's
fatal-failure policy. Checked Insert supplies the operation status and site
diagnostic to its caller. Source Fault edges, cleanup, and the final diagnostic
and exit 70 follow the [Array write contract](../language/quick-reference.md)
once the checked operation is connected to executable lowering.

New constructs ArrayBox/Arc and publishes through the existing host registry.
An unrepresentable/nonpositive internal handle is withdrawn before out publication
and yields InvalidContract. Fatal allocator termination and OS kill are outside
returned-Fault recovery under the policy below. Native residence cleanup uses
the existing void `nyrt_handle_release_h` exactly once; there is no new release
status or Array-specific registry. These exports alone do not activate the
selected Script C backend.

Text append validates the Array receiver before decoding the shared String
operand. It accepts only Static/Owned Text, including empty, Unicode and NUL;
NormalInteger does not stringify. The Text/lease read guard ends before the Array
state gate is acquired. Validation and append share the original boxed-write
owner, so a typed element mismatch records the existing Fault202/[1,0] and leaves
storage unchanged. The input lease remains caller-owned and may End independently
before the Array copy is read or released.

Text End is a separate source-selected operation. It accepts unclaimed canonical
StringBox values or native Text storage, atomically replaces storage with Ended,
then drops detached values and releases the host handle outside the state gate.
Retained aliases cannot revive storage. Claimed, numeric/mixed, object and record
storage refuse without consumption. The existing empty-only End remains strict.
Neither runtime content checks nor these exports issue source ownership, complete
parent End, an append packet or canonical backend permission; original field
provider/argument/effect and both final consumers remain required.

### Lifecycle physical input and runtime session binding

The host invocation owns one issued physical input and borrows one selected
runtime session. Binding checks the selected target/Fault/status layout and
physical requirements before temporary JSON or output creation. The C wrapper
serializes that input once, supplies its session's target row and releases the
temporary input after success or error. The EXE linker receives the archive
from the same bound input; independent JSON/session Rust arguments are retired.

NativeArray requirements additionally demand exactly one defined external
function for each of the five versioned checked Array entries above and
`nyrt_handle_release_h`. The runtime archive inspection owner reads an explicit
`nm` symbol inventory; absent, undefined-only, local/data and ambiguous definitions
are rejected. A name prefix or string in object data is not availability proof.
This check establishes physical ABI availability, not source admission or
implementation correctness. Typed-object requirements preserve their own
profile/layout contract and do not demand Array symbols. The existing runtime
and entry descriptors remain authoritative; no additional Array descriptor is
introduced. Retained Script inputs use this same binding for I64 and Unit roots;
their native requirement carries ABI version1, seven explicit claim tags and
distinct i64/Bool/f64 append representations. Float transport preserves u64 bits.
No object layout/profile is synthesized. Issued cleanup/Normal/Fault coordinates
remain physical input, not runtime inference. Input issuance and symbol-backed
binding do not activate selected Script host execution. The C V4 consumer now
lowers native checked calls directly with the declared i64/i32/double lanes,
uses the supplied Normal/Fault targets and releases supplied residences before
report/dispose. Root Unit uses no value lane and returns0 after successful
dispose; root I64 keeps the existing0..255/range-Fault policy. C validates live
identity/claim/operand consistency without selecting source cleanup. The actual
Rust OBJ/EXE production switch remains a separate acceptance obligation.

### Selected native Array failure policy

Decision: accepted by the user on 2026-09-08. Keep stable Rust and the existing
std Arc, Array state and host registry. Distinguish returned operation failures
from fatal host termination; allocator-OOM-to-Fault recovery is not a requirement
of the selected Array runtime contract.

A returned checked contract/resource failure follows the source-issued Fault
successor, preserves the first Fault and executes the prescribed cleanup.
Acquired native resources remain owned until successful wrapping/registration
and publication; any returned failure before that transfer must retain cleanup
responsibility. A successful output is published only on Normal. Malformed ABI
inputs remain explicit InvalidContract, never zero-success or compatibility retry.

Rust allocator fatal failure and OS kill are separate process outcomes. They provide no guarantee of language cleanup, final report,
disposal or exit70, and must not be counted as successful Fault propagation.
This policy does not permit converting a returned failure into an abort to avoid
cleanup, or turning an abort into a fabricated Fault result.

Each checked entry must document which failures it returns and which underlying
allocations retain host-fatal behavior. Test returned failures and their cleanup
through real operation paths; do not require a destructive host-OOM test as a
language-Fault witness. Stronger allocator recovery needs a separate Decision.
This policy alone does not activate the selected Array C consumer.

## Map replacement native teardown

The shared `MapBox::insert_key_str` commits the new value and detaches any old
value while holding the Map write lock, then drops the old native Box after
unlocking. Teardown may re-enter and observe the committed replacement. A
missing-key insert drops no displaced value. Key equality and insertion return
behavior are unchanged.

Decision: `remove_key_str` and `clear_entries` use the same lock boundary:
detach under lock, then drop after unlock. Remove retains its presence Bool;
clear retains table capacity and commits an empty table before any child Drop.
Reentrant mutation after that commit is a later operation and is not drained
again by the outer clear. Missing removal and empty clear drop no values.

This closes native Drop under the shared insertion/removal/clear locks. It does
not activate source Home transfer, user finalization, ordered Map end, or certify
read/clone. Those remain governed by the
[Map lifecycle target](../language/lifecycle.md#intrinsic-map-construction-and-end).

## Native JSON observation

`JSONBox::set` returns `Result<Box<dyn NyashBox>, JsonSetError>`. Success
retains the StringBox `ok`; finite errors are `SourceMapUnavailable`,
`DestinationUnavailable` and `DestinationNotObject`. This changes the public
Rust signature; source-language dispatch and external client compatibility
are not established by this native observer boundary.

The setter converts the key, borrows native Array/Map children into an
independent JSON Value, disposes its consumed input, then locks and validates
the destination object before committing. Nested Map failure propagates before
destination validation; failure performs no direct destination mutation.
Observation and input Drop run outside the destination lock. Arbitrary input
callback side effects are not rolled back.

Serialization invokes no child `clone_box` or `share_box`. Scalar/key and
fallback string conversion retain their behavior. Map owns scoped borrowed
iteration; its raw-table `get_data` accessor is removed. GC uses the same access
with its distinct native child-clone semantics. This is not source Home
acquisition or a checked projection for indexed owned Map slots. Collection
traversal locking, cycles, native panics and unsupported owned residences remain
separate concerns.

## Checked Map storage and indexed residence

The checked intrinsic facade is not NyashBox and cannot be cloned or put in native
host handles. It and native MapBox use the common MapTable implementation, with
one payload table per Map. Native MapBox remains permanently Native-only.
The initial checked runtime residence is an authorized SafeMutex indexed object;
this implementation does not add source candidate families or Dynamic carriers.

Checked storage starts Unissued; acquisition changes it to Live once. Install
accepts an already prepared canonical key and validates phase/order/capacity
before membership changes. Failure returns the same candidate for prior-owner
cleanup. Successful install gives the new entry the latest order and returns
its detached predecessor without ending it. No-old is also a consumed outcome.

Terminal end marks Ending, moves all entries out, and releases the lock before
end callbacks. End-buffer capacity is prepared at install, so sorting/draining
needs no end-time allocation. End attempts run in reverse live-install order;
failures retain first plus eight suppressed facts and a total suppressed count.
The FaultFrame consumer bounds indexing by stored capacity. Returned
failures do not skip later entries, and the Map reaches Ended on either result.
Poisoned storage rejects normal operations; terminal end recovers the valid
storage and records unavailability while attempting cleanup. Native panic or
allocator abort recovery is not supplied by this returned-error contract.

The kernel residence validates SafeMutex/profile, exact indexed identity and type
without taking the payload. Preparation does not issue a Home or transfer it.
Dropping a rejected wrapper does not reclaim the prior owner's payload; consuming
end uses the source-selected complete-End descriptor when supplied, or the
existing exact indexed reclaim for the legacy numeric/NoHook entry. The descriptor
is an immutable published constant, retained unchanged; preparation never invokes
it. The complete End owns both child cleanup and outer reclaim, so no additional
numeric reclaim follows its callback. It requires a bound `MapEndContext`, borrowed
synchronously through Map, detached entries and Array children. Synthetic errors
are recorded immediately in the same frame; callback Faults are already recorded
and are not duplicated. InvalidContract takes priority over ordinary Fault status.
Profile mismatch, storage failure and invalid identity are finite physical error
facts. No kernel dependency enters root or second payload registry is introduced.

A present owned entry has no authorized native Box projection and returns
ProjectionUnavailable; a missing key returns None. Native keys/clone/iteration
semantics remain unchanged. CheckedMap and its detached outcomes require explicit
end by the placement caller. Map destruction is legal only Unissued/Ended;
opaque detached storage rejects disposal before consumption. Rust Drop is
not a fallback source finalizer. Opaque ABI and descriptor/session are implemented.
Selected C Map emission uses the existing V4 physical input and exact-origin
storage validation. Its explicit `map_install_value` operation carries I64/Bool
kind, a BorrowedHandle kind for sealed non-consuming handle snapshots, and an
existing i64 payload lane — never an object identity. Bool remains
0/1 through constant/Copy emission; it is not an i1 lane in this consumer.
Value leaves scalar availability unchanged; both install operations consume Key
on returned Normal/Fault, and only Normal publishes an Outcome. Missing/wrong
kind and opaque payload misuse reject before artifact. Mixed-origin finishing and physical-consumer execution do
not by themselves establish source-to-EXE activation. AppMain known scalar/Home
construction has separate source artifact acceptance; ordinary callable cleanup
and frame/result ABI connection remain open.

## Checked Map opaque ABI contract

The runtime ABI uses three caller-owned opaque regions: Map, prepared key
and detached outcome. All belong to one invocation's physical storage owner;
none is a source Home token or native host handle. The target archive issues all
three size/alignment/contract-revision triples in the same descriptor revision.
Keep the existing Fault ABI/status values: Normal0, Fault1, InvalidContract2.

The compiler C consumer tracks exact physical storage liveness and consumption.
Successful indexed allocation does not itself establish source Home completion
or NoBirth. Source-required constructor calls and destruction permission remain
the published Rust caller's responsibility; neither absent calls nor empty
layouts establish those facts at the C boundary. This does not waive C input
checks for roles, identities, SSA, transfer, cleanup or temporary consumption.

| Entry family | State / result contract |
| --- | --- |
| Map storage init | fresh unique aligned bytes -> Unissued native bookkeeping |
| checked Map new | validate frame and SafeMutex profile; Normal -> Live; Fault stays Unissued |
| key init | fresh native storage -> Empty |
| key prepare UTF-8 | bytes plus length; Empty -> Ready native MapKeyDomain before child evaluation |
| checked indexed install | validate frame/Map/profile/Ready key/Unissued outcome and nonoverlap before consumption; move key, prepare indexed residence and install |
| checked value install | validate kind and Bool bits before key consumption, then the same install state machine; I64/Bool occupy inline payloads, BorrowedHandle occupies a non-owning inline snapshot, never indexed identities |
| checked text install | validate UTF-8 bytes and pointer separation before key consumption, then the same install state machine; Text occupies an owned inline payload, never an interned or shared handle |
| checked scalar i64 get | validate frame/site/Live map/UTF-8 key bytes and pointer separation; Normal writes the i64 to `out`; a missing key records Fault 114 and a present non-i64 payload records Fault 104, neither writing `out`; consumes nothing and leaves the map live |
| detached end | move Ready payload and mark Consumed before child end; ReadyNoOld also consumes |
| Map end | require Live; consume through Ending to Ended with first-Fault/best-effort cleanup |
| key dispose | cancel Ready natively, or release Empty/Consumed bookkeeping |
| outcome dispose | only Unissued/Consumed; Ready is rejected unchanged |
| Map storage dispose | only Unissued/Ended; Live/Ending is rejected unchanged |

Implemented export spellings are `nyash.map.storage_init_v1`,
`nyash.map.checked_new_v1`, `nyash.map.key_init_v1`,
`nyash.map.key_prepare_utf8_v1`, `nyash.map.key_dispose_v1`,
`nyash.map.outcome_init_v1`, `nyash.map.checked_install_indexed_v1`,
`nyash.map.checked_install_indexed_end_v1`,
`nyash.map.checked_install_value_v1`, `nyash.map.checked_install_text_v1`,
`nyash.map.checked_install_empty_array_v1`,
`nyash.map.outcome_end_v1`, `nyash.map.outcome_dispose_v1`,
`nyash.map.checked_get_i64_v1`, `nyash.map.checked_end_v1` and
`nyash.map.storage_dispose_v1`.

The complete indexed entry uses `(frame, profile:u32, site:u64, map, key,
handle:i64, type_id:i64, const NyrtDynamicFieldEndDescriptorV1*, outcome)->u32`.
The immutable descriptor must be separate from mutable frame/Map/key/outcome
storage, and match profile, Object kind5, exact type and nonnull End. Invalid
descriptors reject before key consumption; valid descriptors use the same existing
install transaction. Rejection leaves the object caller-owned. C emission always
uses this entry and its existing complete-End helper; the runtime archive binding
requires that symbol. Public value/descriptor size, alignment and offsets are
checked against the LLVM target even for V2 static input. Opaque Dynamic field
outcomes still require their optional V3 target extension. This ABI connection
does not itself issue source Map-field permission or Map-held result acceptance.

The counted Map slot install is
`nyash.map.checked_install_residence_v2(frame, map_profile, site, map,
prepared_key, candidate, child_descriptor, outcome)`. The candidate is the
header of an independently acquired counted Map share. The immutable
`NyrtArrayOwnedDescriptorV1` uses profile `COUNTED_MAP` (3), a nonnullable
candidate, the target Map layout type ID, and the same complete End callback
used for Array slots. The checked Map transaction transfers the share only on
Normal. Outcome End consumes the detached entry once and leaves the replacement
installed even when that End records a Fault.

The existing `nyash.map.checked_borrow_indexed_v1` also accepts child profile
3 with the canonical Map type ID. One lookup reads the stored residence
identity. Indexed SafeMutex missing keys write zero on Normal. A missing counted
key records Fault 114 without writing the output. A wrong stored class or type
records Fault 101. Unsupported profiles and invalid requested type IDs return
InvalidContract. Normal publishes a temporary borrow of the child header. The
physical verifier requires an immediate synchronous read or Copy and Retain in
the exclusive Normal landing. The runtime archive selection requires the
counted Map residence note and both install and read function definitions for
inputs that use this contract.

The dedicated SafeMutex `checked_map_field_install_v1(frame, profile, site,
parent, type, slot, source_map, outcome)` moves an initialized live Map into
fallibly allocated stable native placement owned by the existing Dynamic field.
Source permission must come from the canonical construction/write issuer.
Source/frame/outcome separation, source Live, allocation and destination identity
are checked before movement. The destination must be Empty under that guard;
this entry implements construction first-write, not general Map replacement.
The same object guard covers destination validation,
no-fail source move, slot swap and detached-old publication; rejection preserves
the caller's Map and leaves the outcome Unissued. Normal leaves source placement
Unissued and disposable. The usual detached-old End/dispose follows separately;
its Fault cannot roll back the committed field.

Map residence is a private move-only variant of the SAME field outcome owner,
not a new registry, numeric handle or public Dynamic tag. It runs the existing
checked Map End outside object/outcome locks, then native dispose/free on Normal
or Fault. InvalidContract never silently frees a live placement. Generic Dynamic
replace/get, including kind-zero observations, neither accept nor expose Maps.
`checked_map_field_borrow_v1` writes a stable nonowning address only on Normal.
The source retains the exact field loan through last use and excludes replacement
and End; the address grants no transferable Home. Reinstalling a same-slot borrow
is refused. This native boundary does not itself authorize source construction,
callable results or Map-held mutation permissions.

Canonical construction retains its field mode from the original declaration and
RHS. Bare `new MapBox()` and literal I64 first writes to unannotated fields select
`dynamic_value_initialize` with tag `map` (residence `map_home`) and tag `i64`
(residence `none`), respectively. The scalar
entry `checked_dynamic_initialize_v1` shares replacement's validation/outcome
owner, additionally checking Empty atomically. Thus every initialization Fault
is precommit, including an attempted repeated Birth; the caller still owns the
Map candidate. Only Normal transfers it, after which the emitter disposes the
source's now-Unissued native placement. The source-selected Fault path ends a
still-caller-owned candidate, then drains the already committed prefix.

That prefix is the same original source-ordered construction store inventory,
newest first. Every committed Dynamic slot is taken to Empty, including no-Home
scalars, so outer reclamation cannot silently discard initialized storage. The
retained final validator and C Birth commit/discharge markers corroborate each
same store and both cleanup outcomes. Normal Birth requires every Dynamic field
initialized exactly once; complete object End still requires the entire original
field inventory in reverse declaration order. Provided Dynamic and nullable
received cleanup remain unadmitted; a whole-field census never transfers a
provided Home before Birth Normal. An advertised optional field ABI must also
provide its exact functions in the existing archive symbol census.

The value entry uses `(frame, profile:u32, site:u64, map, key, kind:u32,
payload:i64, outcome)->u32`; pointer regions keep the same opaque contract.
`NYRT_MAP_VALUE_I64=1` accepts the full signed i64 range;
`NYRT_MAP_VALUE_BOOL=2` accepts only0/1;
`NYRT_MAP_VALUE_BORROWED_HANDLE=3` accepts the full signed i64 range as a
non-consuming handle snapshot — the map never owns the target, payload end is
a no-op, and a checked scalar i64 read on the entry records Fault 104 instead
of conflating handle bits with a scalar. Other kinds/bits return
InvalidContract without consuming Key or publishing Outcome. No
Handle/String/Float inference — BorrowedHandle is an explicit sealed kind,
never inferred from the payload. Storage retains I64/Bool/BorrowedHandle
inline alongside Residence in one non-Clone payload
sum; rejection returns the exact payload, and detached/end attempts invoke real
Home end only for Residence. Native projection of present Values still refuses.
The value export does not by itself activate source or C consumer coverage.

The text entry uses `(frame, profile:u32, site:u64, map, key,
bytes:*const u8, len:usize, outcome)->u32`; the byte region joins the
non-overlap contract and must be valid UTF-8 — either failure returns
InvalidContract without consuming Key or publishing Outcome. Storage
copies the bytes into an owned `Box<str>`: the caller's buffer is never
retained and no interned handle is produced, so map end and detached
ends stay no-ops for Text.

The empty-array entry uses `(frame, profile:u32, site:u64, map, key,
outcome)->u32` — no payload operand at all. It installs an owned-empty
marker (`CheckedMapPayload::EmptyArray`): the map owns the empty-array
meaning directly, no host handle is minted, and map end and detached
ends are no-ops. It shares the same install preflight, key consumption,
and outcome publication protocol as the other install exports.

The checked scalar-read entry uses `(frame, site:u64, map,
bytes:*const u8, len:usize, out:*mut i64)->u32`. It requires a Live map and
valid UTF-8 key bytes supplied by the caller — no key storage is prepared
or consumed. A present `I64` payload writes the value and returns Normal. Decision
(2026-11-13): a missing key records Fault 114
(`NYRT_FAULT_REASON_MAP_SCALAR_MISSING_V1`, details `{0,0}`) and leaves `out`
unwritten, so a stored `0` is never confused with an absent key; check
presence with `checked_has_v1` first. A present non-i64 payload records
Fault 104 (`NYRT_FAULT_REASON_MAP_NON_SCALAR_READ_V1`) and leaves `out`
unwritten. The unchecked `runtime_data.get_hh` has no Fault channel and is
not changed by this decision.
The read installs nothing, borrows nothing and ends nothing: entry order
and the lease are untouched, so borrowed `MapBox` formals can read without
owning the map. The compiler's `map_checked_get` op pre-initializes `out`
to `-1` so a Fault read can never surface uninitialized stack.


`checked_has_v1` shares scalar-read admission and writes exactly `0` or `1`
for key absence/presence, regardless of payload kind. It establishes no class.
`checked_borrow_indexed_v1(frame, profile, site, map, bytes, len, type_id, out)`
uses the SAME live Map and key normalization; profile must be SafeMutex and
type_id positive. Missing writes zero on Normal. A present owned indexed
residence lends its existing handle and type, without cloning, retaining,
claiming, moving or exposing its complete-End descriptor. Plain scalar bits
and BorrowedHandle snapshots are not indexed residences. Wrong payload/class
records Fault101; malformed input/state is InvalidContract. All failures leave
out unchanged. These reads and the Array-length read share one admission owner.

The Map guard is released before validating the borrowed indexed object's
native identity, avoiding Map-to-object lock inversion. This instantaneous
identity check does not prove a source borrow lifetime. The original holder,
field, key/entry and class must remain supported through the last use, with
replacement/End excluded by the source and final consumers. These runtime
entries alone open no general Call/Return or Map-held-result source permission.

The generated `MapTextGetPresentOrFault`, `MapTextSetReplaceOrInsert`,
`MapTextDeleteReportsPresence` and `MapEntryCount` laws record the `get`, `set`,
`delete` (Bool) and `size` (I64, no Fault) contracts. Their Core targets are
issued and independently verified; no source shape is admitted through them yet.

The generated `MapKeyPresence` law records this kind-independent existence
contract. Its checked Core schema borrows one Text key and yields Bool without
an acquisition. A receiver-field projection retains the original Me read,
canonical field and complete assignment/Birth correspondence in the SAME Core
call. Receiver and key are joint source premises before the source-value solver
can close that call; a successful key proof cannot substitute for a Map receiver.
This law does not establish the class, ownership or lifetime of an entry result.
The synchronous `checked_map_field_has_v1` ABI borrows the exact field before
validating/decoding its Text descriptor using the existing String operand owner.
Static UTF-8 and live owned Text pairs are borrowed without stringify, retain or
End. Only Normal writes Bool 0/1; refusal/Fault leaves out unchanged. No Map view
escapes. This does not authorize evaluating a computed key before its receiver:
the original source and both final consumers must retain that evaluation order.

Bool conditions use the same scoped scalar-invocation evaluator as Text
comparisons. Field presence retains its exact entry Me read inside that same
packet; this receiver read is also accounted for in original input-use closure.
The current source admission accepts a passive Text leaf (literal or exact
reference). Computed key effects remain unadmitted until receiver-first
execution is retained, rather than being moved ahead of the field read.
Final consumers replay the same original Bool group and the exact Map Birth
assignment/provider/Normal-Fault store before lending the emitted FieldHas.
An arbitrary physical FieldHas with no original packet is not source authority.
A finite Text input protocol selects an ordinary scalar Call source demand only
with the same passive original scalar Return census. Input membership alone
cannot classify a result. This does not replace its exact original target,
scalar-result proof, completed incoming actuals or non-scalar-family veto.

Key preparation consumes exact UTF-8 bytes, including embedded NUL. Preserve
canonical i64 versus noncanonical numeric text through the existing MapKeyDomain
owner. No strlen, String-handle/cache lookup or post-child conversion is allowed.

`nyash.object.checked_map_field_get_v1` shares that same synchronous field/Text
admission with presence, then uses the existing class-qualified indexed Map
borrow. Receiver class and requested payload class are separate canonical inputs.
Missing alone returns Normal/zero; exact live indexed payload returns its borrowed
identity. Wrong kind/class Faults, invalid/stale input preserves its existing
refusal, and every non-Normal outcome leaves out untouched. This grants no Home,
claim, retention, Call/Return or End authority. The original source result witness
must still retain the exact holder, field, key, payload class and slot lifetime
through the final borrowed use; Map replacement/End invalidates that support.

The original result solver can retain a distinct Map-held source origin after
the existing field claims, before borrowed SUM or Completion. This origin keeps
the exact field/entry loan, symbolic key, payload construction class, complete
original Map-use observations and each get/has or set/local Return derivation.
The container field-use walk is shared with Array's existing element proof;
Array keeps its own selector/integer policy. Map closure must additionally
exclude foreign field receivers, aliases/escapes, captured receivers, unknown
mutators and conflicting payload classes, including constructor-only Birth.
The set-to-Return interval retains proved disjoint-field effects and refuses
unproved calls or constructions; absence of a direct set alone proves nothing.
This passive origin is absent from legacy owned-result projections and old
formal-return substitution. Executable entry, Text actuals, committed set/Home,
complete Normal/Fault cleanup, receiver/key substitution and both final consumers
remain separate obligations; retaining the source origin does not discharge them.
The same LOCAL borrowed-result loan may retain a storage-backed Call edge.
Its support separates callee receiver to caller holder from key formal to the
exact original argument read; a stable caller Text local is not a forwarded
payload formal. Every original Return root keeps its source identity and the
rewritten key correspondence. Formal-only root/ordinal accessors return none
for storage support, and generic Return composition cannot drop this LOCAL
support. This grants neither a result ABI nor slot liveness: completed Text
actuals, nonnull/Normal/Fault, holder/slot lifetime and final replay remain owed.
Borrowed Call results separate the non-owning payload kind from its support:
`Formal(ordinal)` or `ReceiverFieldSlot(field, key_ordinal, object)`. The latter
projects the SAME original Map slot loan; its Text-key ordinal is not a payload
formal, and its holder is not the payload's nominal class. Physical roles retain
this same relation. Declaration and Call JSON share one support encoder; the
current C contract accepts only Formal and explicitly refuses storage support.
A descriptor alone grants no completed get/set Normal transfer, Home, liveness,
Return producer or Ready slot. Those original execution and final-consumer
obligations must close before a storage-supported Call is admitted.
Finite entry source uses one original SUM for Text, signed I64, Bool and Null.
Scalar seeds retain their exact kind; Bool literals and canonical ExactBool
results remain Bool through Forward/Join, never Integer or an object view.
Every formal and incoming source must close in the existing finite-input owner;
Other/Object/unknown domains grant no scalar entry. Assignment RHS references
reuse the same checked-reference proof as other expressions, retaining the
original formal read and SUM identity. Source qualification alone grants no
physical operand: entry tag/payload checks, original producer correspondence
and both final consumers must close before execution is admitted.
Existing source-only Static scalar protocol membership keeps selection priority;
actual completion cannot select a different issuer when its proof is missing.
A singleton source domain alone does not change the old guarded input ABI.
New Integer/Bool parameter views require the completed FiniteInput purpose,
corroborated against that same original entry. Scalar-only demand comes from
original Field RHS/condition uses; an otherwise unsupported direct Return is
not selected just because its incoming literals have finite domains. Finished
Field RHS and Bool prefix/outer-Branch bindings retain exact coordinates and
rooted Copy tracking in both independent scans. Bool entry checks require tag2
and payload0/1 before body effects; Bool never becomes an Integer view.
A method receiver may retain that same LOCAL Map-slot correspondence in its
original lexical target. Its nominal class is the payload class, never the
holder class or an owning-result projection. Selection requires the exact sole
initializer and an unrebound, uncaptured destination; all original Map roots,
holder/key substitution and target/argument identities are rechecked. This is
source census only: co-seal and every old slot finisher keep this receiver
pending until the result-slot law and holder/key liveness are complete. Unit
Completion alone cannot turn this source relation into an executable packet.
The same retained Map key request selects the existing SourceInstance input
phase before domain/Completion success. A Binding actual is admitted only at
that exact original key ordinal/read and an opaque formal; it is not relabeled
as a forwarded formal, Integer or Text. Completed reconstruction still requires
the existing argument-expression callback and exact TextResidence frame/source
validation. No legacy incoming row or result ABI is fabricated by this selection.
The shared Static result source loan retains Text or Bool explicitly; Bool
never acquires a Text Home or an I64/String initializer-expression frame.
Its canonical target's unconditional ExactBool result is the source authority;
an optional original call-site row must agree, but instance callers need not
have that auxiliary row. The same ordered arguments, full input cohort and
callee Completion still precede execution. The ordinary packet additionally
requires ExactBool publication and the same source loan; the existing Bool
writer and final consumers remain responsible for the physical result.
Document publication passes that same retained final root into its existing
Document-policy verifier, so original Text argument occurrences are replayed.
Source-less callers retain their strict API and gain no inferred loans.

A null bytes pointer is allowed at zero length (empty key); other regions must
be non-null. Returned allocation failure records reason100 and leaves Empty; malformed UTF-8
or pointer/length contract returns InvalidContract without installing a key.
Allocator fatal termination is not represented as a returned source Fault.
Child Fault cancels the Ready key with key dispose; this is native cleanup and
must not synthesize a source String Home or finalizer.

Install preflight contract rejection leaves Map/key/outcome unchanged. It checks
profile/lifecycle and storage contracts before moving the Ready key. After that
move the key is Consumed on both Normal and returned Fault. Exact indexed
residence preparation is then part of the attempt: unavailable/dead identity or
returned storage failure records the existing physical diagnostic (reason100 for
storage/capacity, reason101 for identity), never transfers the candidate and
leaves the outcome Unissued. Root install failure likewise drops only the native
key/wrapper, leaving the prior source owner responsible for its indexed payload.
Normal transfers to Map and publishes ReadyNoOld/ReadyOwned before returning.
A new candidate wrapper is prepared before commit; no allocation, hook or fallible
operation is allowed between membership commit and outcome publication.

Unknown/profile mismatch, invalid lifecycle, malformed/null/overlapping region
arguments and incorrect key/outcome state are preflight InvalidContract. Order
capacity exhaustion is a returned capacity Fault after key consumption. These
status rules do not weaken the unsafe valid-pointer contract. No ordinary Box
or missing-value zero is a checked Map projection.

Frame validation uses a short shared borrow. Do not retain mutable Map/outcome/
FaultFrame borrows or locks across any callback-capable end. Consume the detached
outcome first, run end, then reborrow the frame and record the returned physical
failure. Map end records its finite report only after callbacks. Previously
recorded primary Fault remains primary. Merge the actual stored diagnostics and
mark omission for additional failures without inventing a diagnostic or indexing
beyond eight slots. End consumes its obligation even when it reports a Fault;
there is no retry or rollback after committed install.

Init requires fresh unique storage and may not read uninitialized bytes to detect
prior use. Compiler lifetime validation must reject live reinitialization/copy;
this is not a promise that runtime init detects arbitrary misuse. Prepare rejects
Ready overwrite, end rejects Unissued/double consumption, and dispose rejects
live obligations at runtime. Disposed storage has no live Rust value; a second
call needs a new valid initialized lifetime, not a fabricated header.

Descriptor/transport uses the 236-byte V2 record/ELF section/export, carries all
three opaque layout triples through the Rust C row and C session revision2, and
rejects older revisions before extended-field reads. Required symbols, driver
initialization and launcher symbol assertion are updated. Selected C allocation,
opaque projections and mixed cleanup consume these layouts; actual callable
source cases reach direct EXE and linked OBJ. No unused region is allocated
just to claim consumption of a layout field. Existing native birth_h
compatibility is separate. Common install selects only proved source readiness;
unsupported source and Local annotations retain pre-effect rejection. Selected
source execution is not a claim of whole-Map compatibility retirement.
