# Hakorune Strings: UTF‑8 First, Bytes Separate

Status: Design committed. This document defines how Hakorune treats text vs bytes and the minimal APIs we expose in each layer.

## Principles
- UTF‑8 is the only in‑memory encoding for `StringBox`.
- Text operations are defined in terms of Unicode code points (CP). Grapheme cluster (GC) helpers may be added on top.
- Bytes are not text. Byte operations live in a separate `ByteCursorBox` and byte‑level instructions.
- Conversions are explicit.

## Implementation Note (Current Runtime)

The Rust runtime currently supports a legacy performance/compatibility switch:

- Default: **byte** indexing for `length/indexOf/lastIndexOf/substring`
- `NYASH_STR_CP=1`: **code point** indexing for the same APIs

This applies to both primitive `String` and `StringBox` paths. Long-term, the language-level SSOT is CP semantics; the env toggle exists to keep migrations reversible while the VM/runner paths are being unified.

## Selected canonical String length

The existing `StringLen/0 -> CodePointCount` source law is connected to the
normal `StringLength` MIR row. It counts Unicode code points, including combining
marks separately; it does not count bytes or grapheme clusters. This path does
not consult `NYASH_STR_CP`. The legacy byte/compatibility APIs above remain a
separate boundary.

The common expression evaluator borrows the receiver once and sends the I64
result to the existing consumer. Length itself has no source Fault edge and
changes no ownership. Receiver acquisition, concatenation, calls, Print and End
keep their own Fault/cleanup responsibilities. A non-root function needs no
FaultFrameEnter when length was its only reason for a frame; Root ABI duties
remain. The runtime borrows Text without cloning its full backing.

## Selected canonical String indexOf

The existing `StringIndexOf/1 -> CodePointSearchFromZero` source law selects a
normal `StringIndexOf` row. It returns the Unicode code-point position, 0 for
an empty needle and -1 for absence, independently of `NYASH_STR_CP`. Combining
marks count separately and supplementary-plane characters count once. Both
receiver and needle are evaluated once in source order. The read borrows both
backings without cloning or changing ownership; concatenation, calls and End
retain their existing Fault and cleanup responsibilities. This transport change
leaves the byte-oriented compatibility API in place.

The selected canonical `indexOf/2` and both `lastIndexOf` arities use the same
CP indexing. An empty needle returns the clamped starting position.
`lastIndexOf/2` finds the last match whose start is at or before the clamped
position. `contains/1` returns Bool as `indexOf(needle) >= 0`. The selected
`substring/1` uses the same checked slice as `substring/2`, with the end
defaulting to the CP length. These operations also have an executable public
MIR v2 representation for the portable String entry profile.

## Selected canonical String comparisons

For two exact source Strings, `==`, `!=`, `<`, `<=`, `>` and `>=` select
normal `StringCompare` MIR and return Bool. They compare Unicode scalar
sequences without normalization or locale: `é` and `e` followed by U+0301
are unequal, prefixes sort before longer strings, and supplementary characters
follow code-point order rather than UTF-16 code-unit order.

The issuer marks comparison itself NoSourceFault and NonSuspending. Both
operands are evaluated once in source order and borrowed without acquisition,
transfer or End. Concatenation, calls and field materialization retain their
own Fault/cleanup responsibility. Comparison alone no longer requires a
FaultFrameEnter; a fallible operand can still require the existing shared frame.

Dynamic/String and null keep their checked contracts. Both checked and normal
comparison borrow ordinary Text backing through the same helper; opaque
Dynamic carriers retain their existing snapshot boundary. A valid Text lease
is checked even when the opposite side is null or another value. This changes
transport, not the accepted source contexts or their expected output/exit.

## Selected AOT TextScan profile

The selected `hako.text.scan@1` AOT capability fixes the CodePoint/clamped
profile for its two-role cohort (`substring/2` and `indexOf/1`). This is a
capability contract projection, not a new global runtime toggle: the
`CoreMethodContractBox` rows remain the result/effect authority, and the
provider/export admission is a later step. It does not authorize Rust-VM
parity or generic String compatibility fallback.

## `String` fields

A `String`, `StringBox` or `String?` field is a dynamic slot that takes Text only. Reading a `String` or `StringBox` field never
moves the field string: the read materializes one independent copy owned by the enclosing expression,
which ends it once. Measured as connected: `print(t.f)`, `print(t.f + "x")`, `local s = t.f + "x"`,
`local n = t.f.length()` (and `me.f` in a method), and an unannotated `get() { return me.f }`
that returns the copy. A field with no type that only receives Text is readable the same way (`print(a.v)`).
Other shapes are refused, mostly with a generic tag that does not name the form (`artifact-source-unavailable`
and similar): reading a `String?` field (storing one through an unannotated `birth(n)` formal is connected, through a `String?`-annotated formal it is not), `local s = t.f`, `return t.f.length()`, `print(t.f.length())`, comparing the
field, passing the field to `new`, a read in a loop, and a write after publication. Only a `: String` result
annotation is refused by name. See the [status index](status-index.md#ownership-forms-measured) for the rows.

## CoreMethod semantic-law projection

The `.hako` `CoreMethodContractBox` is the callable semantic owner. Its v2
generated row contains a complete law entry for every declared arity; the
exact-arity `CoreMethodManifestRowRefV2` is the only projection boundary.

```text
StringLen/0          -> CodePointCount
StringSubstring/2    -> CodePointHalfOpenClamped
StringSubstring/1    -> CodePointHalfOpenClamped
StringIndexOf/1      -> CodePointSearchFromZero
StringIndexOf/2      -> CodePointSearchFrom
StringLastIndexOf/1  -> CodePointSearchBackward
StringLastIndexOf/2  -> CodePointSearchBackward
StringContains/1     -> CodePointContains
```

`CodePointSearchFromZero` fixes the one-argument CP search: empty needle
returns `0`, a match returns its CP index, and a miss returns normal `-1`.
The typed laws are consumed by the selected canonical compiler path before
physical admission. The scalar-scan corridor uses the separate relation proof
described below.

## Scalar-scan corridor boundary

The first S6C source corridor is a compiler-side relation view over the
existing typed/Facts/Recipe/Join cohort. It proves the CodePoint laws and the
`substring(i, i + 1) == needle` relation before physicalization; it does not
create a StringEquals source call, a V9 runtime object, or a new Text meaning.
The eventual fast route may represent V9 as a derived scalar slice over the
subject root, while the subject and needle remain the two existing ExactText
base roots. No byte cursor, pointer, runtime frame, Bool result, or production
switch is authorized by this language reference yet.

The portable Text-kernel/fastpath region discussed for expert source remains
parked design only. If reopened, it must be a checked, closed leaf vocabulary
that converges on the same verified corridor plan; it must not expose raw
pointer syntax or become a second optimizer/physical authority.

## Source-call normal-result proof

Decision (2026-09-22; source-to-MIR contract, runtime activation separate): an
exact String result proof means that every normal value returned by the
selected source callable is String. It does not prove successful evaluation,
termination, purity, or absence of Fault. A proved String left operand in
concatenation can establish this result independently of the right operand's
result class; the right operand must still be evaluated and its source calls
must remain covered.

The existing same-module result catalog is the canonical issuer. Literal,
generated String Core result, local and branch/loop merge evidence may compose
inside that owner; names, runtime tags and MIR types cannot substitute for
source proof. Only agreeing normal-return representations merge as exact.

The existing static-result publisher projects that source demand to a generic
MIR Call destination with `MirType::String`. A completed MIR emission receipt
is a compiler event, not runtime normal-return evidence. It neither selects an
OwnedText/handle ABI nor creates ownership, cleanup or effect authority.
Executable activation requires the selected runtime's call/return and ownership
contract in addition to this proof; unsupported backends remain rejected.

## Model
- `StringBox`: immutable UTF‑8 string value. Public text APIs are CP‑indexed.
- `Utf8CursorBox`: delegated implementation for scanning and slicing `StringBox` as CPs.
- `ByteCursorBox`: independent binary view/holder for byte sequences.

## Invariants
- Indices are zero‑based. Slices use half‑open intervals `[i, j)`.
- CP APIs never intermix with byte APIs. GC APIs are explicitly suffixed (e.g., `*_gc`).
- Conversions must be explicit. No implicit transcoding.
- CP slice endpoints are clamped independently to `[0, length]`; after
  clamping, `start >= end` yields the empty string rather than swapping the
  endpoints or raising a range Fault.
- `indexOf("")` returns the clamped starting position (`0` for the one-argument
  form). A search miss is the normal value `-1`, never a Fault sentinel.

## Core APIs (MVP)

Text (UTF‑8/CP): implemented by `StringBox` delegating to `Utf8CursorBox`.
- `length() -> i64` — number of code points.
- `substring(i,j) -> StringBox` — CP slice.
- `indexOf(substr, from=0) -> i64` — CP index or `-1`.
- `lastIndexOf(substr, from=length()) -> i64` — last CP index at or before `from`, or `-1`.
- Optional helpers: `startsWith/endsWith/replace/split/trim` as sugar.

`String.substring(start, end)` requires each index to have the runtime Integer
tag. An unannotated/dynamic index is checked at the call boundary; other tags
produce TypeError without coercion or a result. Bounds clamping applies only
after both index values pass this type check.

Bytes: handled by `ByteCursorBox`.
- `len_bytes() -> i64`
- `slice_bytes(i,j) -> ByteCursorBox`
- `find_bytes(pattern, from=0) -> i64`
- `to_string_utf8(strict=true) -> StringBox | Error` — strict throws on invalid UTF‑8 (MVP may replace with U+FFFD when `strict=false`).

## Errors
- CP APIs clamp out‑of‑range indices (dev builds may enable strict). Byte APIs mirror the same behavior for byte indices.
- `to_string_utf8(strict=true)` fails on invalid input; `strict=false` replaces invalid sequences by U+FFFD.

## Interop
- FFI/ABI boundaries use UTF‑8. Non‑UTF‑8 sources must enter via `ByteCursorBox` + explicit transcoding.
- Other encodings (e.g., UTF‑16) are future work via separate cursor boxes; `StringBox` remains UTF‑8.

## Roadmap
1) Provide Hakorune-level MVP boxes: `Utf8CursorBox`, `ByteCursorBox`.
2) Route `StringBox` public methods through `Utf8CursorBox`.
3) Migrate Mini‑VM and macro scanners to use `Utf8CursorBox` helpers.
4) Add CP/byte parity smokes; later add GC helpers and normalizers.

## Proposed Convenience (design only)

Parsing helpers (sugar; documented during feature‑pause, not implemented):
- `toDigitOrNull(base=10) -> i64 | null`
  - Returns 0..9 when the code point is a decimal digit (or base subset), otherwise `null`.
  - CP based; delegates to `Utf8CursorBox` to read the leading code point.
- `toIntOrNull() -> i64 | null`
  - Parses the leading consecutive decimal digits into an integer; returns `null` when no digit at head.
  - Pure function; does not move any external cursor (callers decide how to advance).

Notes
- Zero new runtime opcodes; compiled as comparisons and simple arithmetic.
- `Option/Maybe` may replace `null` in a future revision; documenting `null` keeps MVP simple.
