# Type System (SSOT)

Status: Draft / active
Decision: accepted normative type-law owner

Mutable implementation, carrier, backend-capability, and migration status is
tracked separately in
`docs/development/current/main/workstreams/type-contract-status.md`.

This document defines normative type semantics for Nyash/Hakorune. A backend
that cannot preserve an active semantic contract must reject before effects;
successful execution on another backend is not fallback authority.

Coercion SSOT status:
- Decisions: `docs/development/current/main/phases/phase-274/P3-DECISIONS.md`
- Implemented (VM + LLVM parity): Phase 275 P0

---

## 1. Big Picture

- Nyash is **dynamically typed**: runtime values carry a tag (Integer/Float/Bool/String/Void/BoxRef/Future).
- `local` declares a variable; **re-assignment is allowed** (single keyword policy).
- A binding, parameter, result, or field without a type annotation has the contract **Dynamic**: its type is checked at run time. A type annotation is a contract that is always kept. See "Static contract checks" below.
- Some parts of MIR carry **type facts** as metadata for optimization / routing, not for semantics. They never decide acceptance.

### Static contract checks

Decision: accepted (maintainer, 2026-11-17). This replaces the earlier statements "there is no static type
checker" and "a value is never Dynamic unless written so".

1. **No annotation means Dynamic.** `local a = 1` gives `a` the contract
   Dynamic, so `a = "x"` is allowed. Dynamic means "checked at run time"; it is
   not "unknown, so accepted". An undefined name is still a compile error, and
   ownership responsibilities are never Dynamic.
2. **Statically known type.** The type of an expression is statically known
   only from these sources: a literal; a binding, parameter, or field with a
   type annotation; a call whose callee declares a result type; `new T(...)`.
   Nothing else — in particular no flow analysis and no optimizer fact — makes
   a type statically known. A smarter optimizer never changes what compiles.
3. **One rule for every typed position and every operator.** For a field
   store, an argument, a `return`, a typed `local`, and an operator operand:

   | What the statically known types say | Result |
   |---|---|
   | the contract is satisfied | accepted |
   | the contract is definitely violated | compile error |
   | it depends on a Dynamic value | accepted with a run-time check; a failed check is a `TypeError` Fault |

   So `1 + true` is a compile error, and `local c: i64 = a` (with `a` Dynamic)
   compiles with a run-time check. An Integer `/` or `%` whose divisor is not
   proven positive (`1 / 0`, a negative or unproven divisor) is refused at
   compile time (decision 2026-12-15, see
   [dynamic-operators.md](dynamic-operators.md)); it is not a run-time Fault.
4. **Checking is not converting.** No implicit `Bool` → `i64` or `String` →
   number conversion. `T` and `T?` are different contracts. Knowing that a
   value is a `Map` says nothing about the type of its elements.
5. **Members.** If the receiver type is statically known and the Box declares
   no such field or method, that is a compile error. If the receiver is
   Dynamic, it is a run-time check. A write never creates a field. A typed
   field keeps its contract when written through a Dynamic receiver.
6. **`local` always has an initializer.** `local x` without `= expr` is a
   compile error; write `local x = null` for a Dynamic binding that starts
   empty. There is no uninitialized-local state.

Enforcement: the builder applies these rules when its Resolve responsibility
is consolidated (builder blueprint §13, §23). Until that round, current
acceptance is unchanged. Rule 6 is
applied already where Resolve runs (`decl/local-initializer-required`); a
source kept on the compatibility route (for example one declaring a `record`
or an `interface box`) is not yet refused.

An ordinary call through an exact resolver-proven Dynamic receiver uses the
single selector-independent contract in
[`dynamic-invocation.md`](dynamic-invocation.md). Runtime tags may select
physical storage/drop mechanics, but they do not choose effect, Fault,
suspension, or Home meaning.

### Language v1 annotation guarantee matrix

Decision: accepted.

Canonical `x: T` has one eventual meaning: the value must satisfy semantic
contract `T` at the site's boundary. A metadata-only annotation is an explicit
transitional non-guarantee, not a second meaning for `: T`. Representation,
storage, planner, and Rune facts remain separate axes.

The closed annotation-site vocabulary and implementation projection live in
`src/mir/type_contracts/guarantee_matrix.rs`. Their mutable activation status
belongs to the type-contract status ledger, not this normative document.

At every active site, enforcement is either a runtime check or a fresh
verifier-backed proof. `MirType`, storage/layout metadata, route facts, and
Plan/Rune hints are not semantic proof. Unsupported backends reject before
execution rather than falling back to another backend.

For an exact numeric local, initialization and each reassignment are separate
contract boundaries. The runtime check can be elided at a write only when
fresh verification of the finished MIR establishes that the source of that
write satisfies the declared type on every incoming path.

### Integer values and implementation boxes

Decision: accepted. Source integer values and object identity are distinct.
`Integer` denotes the existing integer value kind; use `i64` when the active
exact-numeric annotation contract is required. These spellings do not have
identical annotation activation (see the type-contract status ledger).

`IntegerBox` is not a primitive alias, including in a non-weak stored field.
Do not unbox a field merely because its declaration says `IntegerBox`, or infer
its value contract from an i64 storage plan. Explicit object/compatibility uses
retain their identity and existing rules; the truthiness bridge below is not
permission to coerce arbitrary BoxRef operands in arithmetic.

Numeric application fields using historical `IntegerBox` annotations migrate
explicitly to `i64` through the existing declaration, field-write check, and
FieldGet result owners. This is a source-contract migration, not a mechanical
representation rename: invalid writes must fail before mutation. Initialization,
copy/rebind and backend preservation obligations remain required. Runtime/ABI
IntegerBox implementation removal is separate and requires caller-zero evidence.

### Record vs Box

Hakorune keeps `record` and `box` as separate source surfaces.

```text
record:
  identity-free value aggregate
  fixed typed data
  replacement via `with`
  no lifecycle / behavior boundary in v0
  no methods / fini / dynamic dispatch in v0

box:
  identity object
  behavior / methods
  mutable state / ownership / lifecycle boundary
```

The Box type surface does not imply that every local name is a strong owner.
Home slots/tokens, ordinary handles, result relations, and explicit Shared
entry are defined independently in `docs/reference/language/ownership.md`.

Use the short rule:

```text
data/value:
  record

thing/owner/behavior/lifecycle:
  box
```

Do not read `record` as a faster `box`.  `record` is the source-level word for
identity-free named data.  Optimization is handled by the compiler's aggregate
and object storage plans where proofs allow it.

Examples:

```hako
record Point {
    x: i64
    y: i64
}

box Counter {
    value: i64 = 0

    inc(delta: i64): void {
        me.value = me.value + delta
    }
}
```

`with` is record-only:

```hako
local moved = point with { x: point.x + 1 }
```

Record field annotations are semantic contracts at both construction and
`with` replacement boundaries. Explicit field expressions evaluate exactly
once in source order; missing defaults evaluate exactly once in declaration
order. Each active field contract is checked immediately after its final value
is produced, and the record value is published only after all checks pass.
`with` produces a replacement and never mutates its base value. Storage layout,
`MirType`, and packed-record plans cannot prove these contracts.

Ordinary boxes do not support `with` copy/update semantics.

Value versus object (decided 2026-12-12, user decision recorded in ADR-003):

```hako
box Counter { n: i64 = 0 }
local a = new Counter { n: 1 }
local alias = a                   // same object
local b = copy a                  // new outer object; child Boxes stay shared
b.n = 10                          // a.n and alias.n stay 1

record Point { x: i64, y: i64 }
local p = Point { x: 1, y: 2 }    // records are built without `new`
local q = p with { x: 10 }        // p.x stays 1

a == alias                        // true: same object
a == b                            // false even with equal fields
q == Point { x: 10, y: 2 }        // true: records compare by content
```

- `=` passes the value; for a box that value is the same object.
- `copy a` on a box makes one new outer object (shallow). Fields follow the
  ordinary `=` rule, so child Boxes are shared; declaration initializers are not
  re-run. Copy the child explicitly, or make it a record, when it must be
  independent.
- `with` is record-only and builds a new value from the named fields.
- `==` compares records by content and boxes by identity (§4.3).
- Record fields hold immutable values only. Implementation order: numbers
  (`i64`, `usize`), then Bool, data-free enums and finite nested records, then
  immutable `String` through the existing Text acquire/End owners. Mutable Boxes
  are not record fields. Records have no methods; functions over records live
  in static boxes.
- Current reach: the canonical public MIR to closed EXE route does not yet
  carry records, and box `copy` is not implemented (only numeric and Bool
  `copy`).

Design SSOT:

- `docs/development/current/main/design/record-box-two-surface-one-substrate-ssot.md`
- `docs/development/current/main/design/object-storage-plan-boundary-ssot.md`
- `docs/development/current/main/phases/phase-296x/296x-734-AGG-STORAGE-PLAN-000.md`

### Builtin box names and user declarations

Decision (2026-11-14):

- A builtin box name (`MapBox`, `ArrayBox`, `StringBox`, ...) is not a reserved
  word. A program may declare a `box` or `static box` with the same name.
- A name that resolves to a user declaration denotes that declaration. With
  `box MapBox { ... }`, `new MapBox()` constructs the user box and `m.get(k)`
  calls the user method.
- With `static box MapBox { ... }`, `new MapBox()` is rejected because a static
  box is not constructible, exactly as `new` of any other static box. The
  compiler does not retry the builtin of the same name.
- [ADR-006](../../development/adr/adr-006-static-box-holds-only-static-methods.md) (maintainer decision 2026-11-26): this rejection has its own name,
  `call/new-static-box`, separate from `new` of an undeclared name. A static
  box only groups static methods by name and holds no state; state belongs in
  an ordinary `box`. The compiler reports this name for a static box
  declared in the program (ADR-006 step 3 is implemented). `new` of an
  undeclared name keeps its own rejection.
- Builtin construction, operation, ownership and destruction contracts come only
  from a reference that resolves to the builtin, or from syntax that carries the
  builtin meaning directly (`%{}`). A user declaration of the same name inherits
  none of them (see also the named Array provider in `ownership.md`).
- Open: aligning name resolution in positions other than `new`, such as type
  annotations.

### Numeric Substrate Vocabulary (M0)

Decision: accepted for the type-name/storage lock only.

The following fixed-width and pointer-sized integer names are reserved and now
classified by MIR metadata when they appear as type annotation text:

```text
i8 i16 i32 i64 isize
u8 u16 u32 u64 usize
```

Current live semantics are intentionally narrow:

- The parser treats these as ordinary `TYPE_REF` identifiers when they appear
  in annotations.
- Decimal integer literal suffixes such as `0usize`, `1u8`, and `42i64` are
  historical Rust-parser evidence only and are rejected by both Language v1
  grammar profiles. Exact numeric contracts come from declaration annotations
  plus ordinary literals or dynamic values; suffix spelling is not authority.
- Runtime values still execute on the current dynamic `Integer(i64)` lane.
- The current `>>` operator in that lane is signed i64 arithmetic right shift.
- Typed-object EXE storage planning preserves these names as exact numeric
  storage names in layout plans, while current execution still uses the
  dynamic `Integer(i64)` lane.
- Field, parameter, and accepted return annotations preserve the original
  declared type text in AST metadata so later exact-width rows can refine
  semantics without rediscovering source text. AST JSON and Stage1
  Program(JSON) carry this metadata while keeping names-only `params` for
  compatibility.
- Return type annotation is syntactically optional. Omission means an
  unannotated result contract; it is neither an implicit `void` contract nor
  source-level return-type inference. Explicit `: void` declares a no-value
  contract, and `void` remains valid inside generic types such as
  `Result<void, Error>`. Function fallthrough, explicit-return, and physical
  signature planning are owned by
  `docs/reference/language/function-exit-and-entry-result.md`.
- Pointer-sized names resolve their metadata width through the MIR numeric
  target owner (`src/mir/numeric_substrate.rs`). This is target metadata only;
  it does not enable exact `usize` runtime behavior by itself.
- MIR-side exact numeric metadata records source spelling and target-resolved
  signedness/width distinctly from `MirType::Integer`. It is not attached to
  runtime values yet.
- Exact numeric constant metadata and dynamic `Integer(i64)` conversion helpers
  range-check against signedness and resolved width. Builder-owned exact const
  facts may still exist for imported/historical AST evidence, but canonical
  source does not create them through literal suffixes. The MIR verifier checks
  statically known writes using a structural proof and rejects every unchecked
  dynamic exact-numeric field write. Even `i64` needs a runtime type check when
  the incoming boundary has no active parameter/local proof.
  Function metadata can carry a `DynamicIntegerRange` runtime-check contract
  for those dynamic field writes. MIR semantic refresh attaches those contracts
  for real exact numeric `FieldSet` producers after optimization and before
  verification. The VM interpreter executes existing contracts at `FieldSet`
  sites and rejects non-integer, negative-unsigned, and out-of-range dynamic
  values before mutation. Parameter entry, return exit, local
  initialization/reassignment, and record construction/update have distinct
  boundary contracts as well; their active types and backend consumers are
  recorded in the [type-contract status ledger](../../development/current/main/workstreams/type-contract-status.md).
  These contracts do not require exact-width runtime value storage.
  Unsupported backend routes fail fast instead of silently
  dropping exact numeric runtime-check contracts, exact numeric typed-object
  storage, or exact numeric operation route facts.
- MIR numeric substrate policy now defines checked exact numeric add/sub/mul:
  operands must have the same exact numeric type and results must fit the
  target-resolved range. VM/backend exact arithmetic lowering is still future.
- MIR numeric substrate policy also defines exact numeric comparison and
  unsigned logical right shift. Type mismatch, signed logical shift, and shift
  counts at or above the exact width fail fast. VM/backend lowering remains
  future.
- MIR exact numeric PHI/Select merge policy preserves exact facts only when
  all incoming exact types are identical; exact/dynamic mixes and mismatched
  exact types fail fast in the policy helper.

Deferred and not accepted by this row:

- exact-width runtime value storage, exact runtime unsigned range construction,
  and product-backend unsigned arithmetic execution; boundary-contract
  activation and backend preservation are tracked separately in the status
  ledger above
- route-fact wiring for exact numeric params/locals/control merges
- `u64` values outside signed i64
- product-backend exact numeric arithmetic/compare/shift routes and wrapping /
  checked helper-call syntax
- MIR JSON exact-width numeric const tags
- backend/native typed-object slots for exact numeric widths

Backends must not infer exact unsigned or fixed-width behavior from these names
until the corresponding verifier/lowering rows are live.

### Static Const Tables (M11b live)

Decision: the first declaration, read, and narrow integer const-expression rows
are live. Const fn is still reserved.

Accepted first shape:

```hako
static const SIZE_CLASS: u16[] = [
  8 + 8, 3 * 8, 1 << 5, (40 - 8) | 1,
]
```

Accepted first-row contract:

- Rust parser and `.hako` parser accept the first `u16[]` declaration shape.
- The only accepted element type is `u16`.
- Values must evaluate to the `0..65535` range.
- Initializer elements may use integer literals, unary `-`, parentheses, and
  `+`, `-`, `*`, `/`, `%`, `<<`, `>>`, `&`, `|`, `^`.
- The declaration publishes a source-owned Static Table contract spec. MIR
  `static_data_plans` are a derived readonly representation of that spec.
- Semantic refresh must prove that the source spec, derived plan, and every
  `StaticDataLoad` agree before verifier, JSON, VM, or backend consumption.
- `NAME[index]` reads from a declared static const table and lowers to MIR
  `StaticDataLoad`.
- Static table reads return current-lane `Integer(i64)` values by zero-extending
  the `u16` element.
- VM execution fail-fasts on negative or out-of-range indices.
- Backends emit readonly data from that plan.
- Runtime `ArrayBox` / `MapBox` construction is not an accepted
  implementation strategy for fixed static tables.

Reserved follow-ups:

- general const expression evaluation outside the narrow `u16[]` initializer
  row
- const references to other declarations
- const fn
- additional element types
- explicit length in the type

Design SSOT:

- `docs/development/current/main/design/static-const-table-syntax-ssot.md`

Low-level capability context:

- `docs/reference/language/low-level-capabilities.md`

### First-class enum surface (current landing)

- `enum Name<T> { ... }` now parses as a first-class declaration surface.
- accepted constructor surface now includes:
  - `Type::Variant(...)`
  - narrow record constructors like `Type::Variant { name: expr }`
- Stage1 Program JSON now carries:
  - `enum_decls`
  - `EnumCtor`
  - synthetic hidden payload box declarations for narrow record variants
- known-enum shorthand `match` is now landed on the same narrow parser / AST / Stage1 lane:
  - shorthand patterns like `Some(v)` / `None`
  - narrow record shorthand like `Ident { name }`
  - Stage1 `EnumMatch`
  - exhaustiveness against the known enum inventory
  - exact field-set checking for record constructors / patterns
- canonical enum MIR lowering is now landed too:
  - `EnumCtor` lowers to `VariantMake`
  - `EnumMatch` lowers to `VariantTag` + compare/branch + `VariantProject`
- VM/LLVM fallback runtime semantics are landed on the current route too:
  - variant values use the existing synthetic enum runtime box `__NyVariant_<Enum>` where fallback representation is needed
  - narrow record payloads use synthetic hidden payload boxes `__NyVariantPayload_<Enum>_<Variant>`
  - LLVM recovers erased/generic payloads back to typed `Integer` / `Bool` / `Float` when local payload facts are known
- Current guardrails:
  - unknown/genuinely dynamic payloads still stay on boxed-handle fallback
  - record shorthand block bodies and multi-payload variants are still deferred

Terminology (SSOT):
- **Runtime type**: what the VM executes on (`VMValue`).
- **MIR type facts**: builder annotations (`MirType`, `value_types`, `value_origin_newbox`, `TypeCertainty`).

### Null vs Void (SSOT)

Nyash has two surface literals: `null` and `void`.

SSOT policy:
- `null` is the source-level “none” literal used in APIs like `toIntOrNull()` and optional returns.
- `void` is the “no value” literal (and is also the value produced by expressions/statements that do not yield a value).
- At runtime, both are represented as the same “no value” concept (`Void`). Treat `null` as a syntax-level alias of `void` unless a backend explicitly documents a difference (differences are bugs).
- At a function or Script result boundary, explicit `void` contributes Unit
  with explicit-void provenance. `return null` classifies at the
  declared-result boundary: unannotated or non-Void-annotated functions keep
  it as an explicit value return carrying the Void value, while an explicit
  `: void` declaration unifies it into the Unit set with explicit-null
  provenance — so a `: void` function may freely mix `return null`,
  `return void`, bare `return`, and fallthrough. The boundary rules and
  provenance vocabulary are owned by `function-exit-and-entry-result.md`;
  this section continues to own the current `null`/`void` type relation.

Practical consequence:
- `x == null` and `x == void` are equivalent checks.
- `WeakRef.weak_to_strong()` returns `null` on failure (i.e., `void` / none).
- `void` is also an accepted type annotation token. `fn(): void` and
  `fn(): Result<void, Error>` preserve `"void"` in AST/MIR metadata. Omitting
  the annotation instead records an unannotated result contract; it does not
  declare `void`.

### Option<T> / Result<T,E> (current enum prelude, null-free)

`Option<T>` and `Result<T,E>` are public enum prelude surfaces:

```hako
enum Option<T> {
  None
  Some(T)
}

enum Result<T, E> {
  Ok(T)
  Err(E)
}
```

Rules:

- constructors use `Type::Variant`, for example `Option::None` and
  `Result::Ok(value)`;
- dot variants such as `Result.Ok(value)` are rejected for known enum variants;
- prelude `Option<T>` / `Result<T,E>` local constructors need explicit typed
  context when generic parameters would otherwise be ambiguous;
- `Option::None` is not `null`.
- `Option::Some(null)` is forbidden.
- `Option::Some(void)` is forbidden.
- `Option<T>` is not the Stage0/selfhost compiler helper no-match carrier.

Design SSOT:

- `docs/reference/language/option.md`
- `docs/development/current/main/design/hako-option-null-no-match-policy-ssot.md`

---

## 2. Variables and Re-assignment

- `local x = expr` introduces a mutable local variable.
- Every `local` requires an initializer (decision 2026-11-17, "Static contract
  checks" rule 6). `local x` alone is a compile error.
- Re-assignment is always allowed: `x = expr`.
- “Immutable locals” (let/const) are not part of the language today; they can be introduced later as lint/strict checks without changing core semantics.

Stored field initializers (`field = expr` / `field: TypeBox = expr`) run as
constructor prologue assignments before the user `birth` body. An active field
annotation is a semantic contract, while storage and planner projections remain
derived facts. See `docs/reference/language/lifecycle.md`.

---

## 3. Boolean Context (truthiness)

Boolean context means:
- `if (cond) { ... }`
- `loop(cond) { ... }`
- `!cond`
- branch conditions generated from `&&` / `||` lowering

Conditions accept any value; truthiness is applied. A Bool-only restriction is not part of the language.

The truthiness rules apply to these values.

- `Bool` → itself
- `Integer` → `0` is false; non-zero is true
- `Float` → `0.0` is false; non-zero is true
- `String` → empty string is false; otherwise true
- `Void` (`null` / `void`) → **TypeError** (fail-fast)
- `BoxRef`:
  - bridge boxes only:
    - `BoolBox` / `IntegerBox` / `StringBox` are unboxed and coerced like their primitive equivalents
    - `VoidBox` is treated as `Void` → **TypeError**
  - other BoxRef types → **TypeError**
- `Future` → error (`TypeError`)

This is intentionally fail-fast: “any object is truthy” is **not** assumed by default today.

Current EXE limit: where a condition (`if`, `loop`, `!`, `&&`, `||`) is not on
the checked route and its value is statically a Float, String, `null`, Array or
Box, the build is refused (`float-execution/unsupported` for Float,
`condition-truth/unsupported` for the others). The rules above are unchanged.

---

## 4. Operators: `+`, comparisons, equality

### 4.1 `+` (BinaryOp::Add)

The normative Dynamic operand/outcome/lifecycle boundary is defined in
[dynamic-operators.md](dynamic-operators.md). The Rust VM (`eval_binop` in
`src/backend/mir_interpreter/helpers.rs`) is implementation evidence and must
conform to that contract; it is not the semantic authority.

- Numeric addition:
  - `Integer + Integer` → `Integer`
  - `Float + Float` → `Float`
- Numeric promotion:
  - `Integer + Float` / `Float + Integer` → `Float` (promote int→float)
- String concatenation:
  - Decision: accepted (Phase 29bq selfhost unblock; keep fail-fast for Void/Null)
  - `String + <any>` → `String` (the right operand is formatted by the runtime display table below)
  - `Void`/`Null` on either side → **TypeError** (fail-fast)
  - source-style note: new code should still prefer explicit `x.toString()` when stringify intent matters; broad `"" + x` residue is legacy compatibility still used by selfhost/compiler owners
- Other combinations are `TypeError` (e.g., `Integer + Bool`, `Bool + Bool`, `BoxRef + ...`): a compile error when both operand types are statically known ("Static contract checks" above), a run-time `TypeError` Fault when it depends on a Dynamic value.
  - Backends that do not implement `String + <any>` must fail-fast with a `TypeError`.

#### Runtime display for `String + any`

This table is the one display contract for built-in values. String addition
uses it for the right operand and rejects Null and Void before display with a
TypeError. [`print`](function-call-evaluation.md#what-print-displays) uses the
same table and shows a missing value as `null`. The runtime tags display as:

| Runtime tag | String contribution |
| --- | --- |
| Integer | Base-10 signed decimal |
| ExactNumeric | Its exact base-10 integer value |
| Float | Shortest round-trip decimal, never with an exponent: `1.5`, `1` for `1.0`, `-0`, `NaN`, `inf`, `-inf` |
| Bool | `true` or `false` in lowercase |
| String | Its contents unchanged |
| BoxRef | Only a kind with a safe built-in display, such as a StringBox's contents; [Array and Map](function-call-evaluation.md#how-an-array-or-a-map-displays) have none yet |
| Future | `to_string_box().value` |
| WeakBox | `WeakRef(alive)` while its target is usable; otherwise `WeakRef(dead)` |

BoxRef and Future formatting uses the box's display operation; it does not
invoke a source-level `toString` method. WeakBox display does not stringify or
retain its target. A nullish BoxRef is rejected by the same TypeError rule.

Dev-only note:
- `NYASH_VM_TOLERATE_VOID=1` (or `--dev` paths) may tolerate `Void` in some arithmetic as a safety valve; do not rely on it for spec.

#### Mixed Integer and Float arithmetic (decision 2026-12-15)

Decision: accepted (maintainer, 2026-12-15). This is the final rule for the
numeric `+ - * / %`; it is implemented by FL-2.

- `Integer op Integer` keeps the Integer rules (truncating `/`, `%` with the
  sign of the dividend, the proven positive divisor of
  [dynamic-operators.md](dynamic-operators.md)).
- When either operand is a Float, the Integer operand is converted to a Float
  (nearest, ties to even) and the operation is computed as a Float, giving a
  Float. The promotion belongs to that one operation only: `7 / 2 * 1.0` is
  `3.0`, `7 / 2.0` is `3.5`.
- Float division follows IEEE 754: `7 / 0.0` is `+∞`, `0.0 / 0.0` is NaN, and
  division by a Float zero does not Fault. Float `%` is the fmod remainder of
  the quotient truncated toward zero; it keeps the sign of the dividend.
- Bool and String are never converted to a number, and a Float is never
  truncated implicitly into an Integer position.

A Float can be carried without computing with it. A literal, a local and an
Array element keep their kind, `print` and String addition show the display
text, and a condition reads the truth of an element. Current behaviour of a
Float read from an Array element (`a.get(i)`):

| Operation | Outcome |
| --- | --- |
| `print`, `"s" + element` | the display text |
| `if element`, `not`, `and`, `or` | false for `0.0` and `-0.0`, otherwise true |
| `element == 1` (an exact Integer) | exact comparison |
| `element == null` | false |
| `element == "1"` or `== true` | runtime TypeError |
| `element + 1`, `element + element` | runtime TypeError |
| `element == 1.5` (a Float literal) | refused |

Until FL-2, no EXE route computes with a Float: a program whose finished MIR
has an arithmetic, comparison or unary operation with a Float operand is
refused before any physical output, object or EXE with `[freeze:contract][float-execution/unsupported]`, naming the
function, block, instruction, operator and operand types. This is an execution
capability, not a TypeError; `--dump-mir` keeps its result.

### 4.2 `< <= > >=` (CompareOp)

The profile-neutral Dynamic comparison contract is defined in
[dynamic-operators.md](dynamic-operators.md). Runtime behavior in `eval_cmp`
is conformance evidence:

- `Integer <=> Integer`
- `Float <=> Float`
- `String <=> String` (lexicographic Unicode scalar-value order; proper prefixes
  precede extensions, with no normalization or locale-specific collation)
- Other combinations are `TypeError`.

For two exact Integers or Strings, all six comparisons produce only a Normal
Bool and do not themselves suspend or Fault. Exact Bool equality and inequality
have the same contract; Bool ordering remains unsupported. A checked Integer
view still checks its operands and can TypeError. Evaluating either operand can
still Fault;
source order, borrowing and ownership remain unchanged. Mixed classes and null
keep their separate checked contracts in [dynamic-operators.md](dynamic-operators.md).

Decision (2026-12-15, implemented by FL-2): `Integer <=> Float` in either order
is compared exactly, without rounding the Integer to a Float, so
`9007199254740993 > 9007199254740992.0` is true. Comparisons with NaN are
false except `!=`. Until FL-2 the Float execution refusal of 4.1 applies to
comparisons as well.

### 4.3 `==` / `!=`

Equality follows these rules.

- Same-kind equality for primitives: `Integer/Float/Bool/String/Void`.
- `String == String` is exact Unicode scalar-value sequence equality: the
  sequences must have the same length and scalar order. It is
  case-sensitive, performs no normalization, and is locale/collation-free.
- The logical `Text` class used by the typed Loop Recipe follows this same
  content law. A `StringBox` participates in that law only when an explicit
  source contract admits the `StringBox-as-Text` bridge; this does not change
  ordinary `BoxRef` equality.
- `String != String` is the logical negation of the same String/Text equality.
- Cross-kind coercions (Number-only):
  - `Integer` ↔ `Float` only, with a precise rule (avoid accidental true via float rounding)
- `BoxRef == BoxRef` is object identity (decided 2026-12-12, ADR-003; this
  replaces the 2026-11-03 compile-error target of ownership.md §0 rule 7).
  Content comparison is written field by field or in an ordinary method such
  as `equals`.
- `Record == Record` compares content (decided 2026-12-12): both operands are
  evaluated once, left to right; records of the same declared type compare
  each field with its own `==` in declaration order; different declared types
  are not equal.
- `Void` is treated as equal to `BoxRef(VoidBox)` and `BoxRef(MissingBox)` for backward compatibility.
- Other mixed kinds are `false` (not an error).

Precise rule for `Int == Float` (or `Float == Int`):
- if Float is NaN → false
- if Float is finite, integral, and exactly representable as i64 → compare as i64
- otherwise → false

---

## 5. `is` / `as` and TypeOp

Source patterns like `x.is("TypeName")` / `x.as("TypeName")` are lowered to MIR `TypeOp(Check/Cast)` (see `src/mir/builder/exprs.rs`).

Runtime behavior (Rust VM):
- `TypeOp(Check, value, ty)` produces a `Bool`.
- `TypeOp(Cast, value, ty)` returns the input value if it matches; otherwise `TypeError`.

Backend note:
- LLVM (llvmlite harness) must match this SSOT; if it differs, treat it as a bug.
- Tracking: Phase 274 P2 (`docs/development/current/main/phases/phase-274/P2-INSTRUCTIONS.md`).

---

## 6. MIR Type Facts (non-semantic metadata)

MIR has a lightweight type vocabulary (`MirType` in `src/mir/types.rs`) and per-value metadata:
- `value_types: ValueId -> MirType` (type annotations / inferred hints)
- `value_origin_newbox: ValueId -> BoxName` (origin facts for “Known receiver”)
- `TypeCertainty::{Known, Union}` used by call routing (`src/mir/definitions/call_unified.rs`)

Important rule:
- These facts are for **optimization/routing** (e.g., Known-only rewrite, callee resolution) and must not be treated as semantic truth.

If a semantic row is missing, define it in the owning language contract and
then verify runtime/backend conformance. Do not infer language meaning from MIR
facts or the VM implementation.

---

## 7. Implementation Navigation

Mutable implementation anchors and migration debt are listed in
`docs/development/current/main/workstreams/type-contract-status.md`. Those
paths are navigation evidence and do not override this type law.

### Source-call Bool normal-result proof

The source result catalog may prove that every normal return of a callable is
Bool from Bool literals, comparisons and logical operators. This does not prove
termination, successful evaluation or purity. Comparisons and logical operators
are classified explicitly; bitwise and shift operators do not produce this
proof. Mixed Bool/Integer or Bool/String returns are not exact Bool results.

The existing source-bound publication owner projects this proof to a Bool MIR
Call destination. Composite loop source publication can carry exact Integer or
Bool results; direct I64-only loop contracts retain their restriction. Source
proof visits call sites in both logical operands, while the existing condition
owner retains runtime short-circuit evaluation. MIR publication does not prove
a backend return ABI or executable acceptance.
