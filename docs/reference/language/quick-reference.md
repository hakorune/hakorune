# Hakorune Quick Reference

Status: Syntax and target summary; not yet a verified executable guide.

This page includes planned features and implementation notes. To understand a
construct, follow its topic reference; to check implementation progress, use the
[status index](status-index.md). Neither parser acceptance nor an example here
guarantees EXE support. The [verified-guide task](../../development/current/main/workstreams/language-v1-convergence-current.md#7-langv1-conformance-closeout-001)
will replace this mixed summary with tested examples and reproducible commands.

Purpose
- Compact navigation for current Hakorune syntax and accepted target contracts.
- Keep grammar minimal; clarify rules that often cause confusion.

Ownership note
- Accepted direction lives in `ownership.md`: every independently living Box
  is supported by a Home, ordinary locals/parameters are non-owning handles,
  a sealed destination demand transfers one Home, and only explicit `share`
  may add an independent owner.
- Declaration `take` and non-group postfix expression `share` are accepted
  contextual targets. The Rust parser accepts them and a bounded set reaches an
  EXE (`birth(take x: T)` whose argument is stored with `me.f = move x`;
  `share new T()`, `share move x` and `share h` as local initializers; the
  measured list is in the status index, section "Ownership forms measured").
  Hako parser parity is unverified (it cannot be run today); `Shared(...)` is
  rejected by the Rust and the `.hako` parser. Result `from` remains
  provisional. Do not infer EXE support from the target reference.
- Contextual statement `release root` has a live Rust/Hako syntax and
  parser-owned source carrier. Home capability, availability, DropPlan, and
  execution remain inactive, so parser acceptance alone does not release an
  object. Ordinary `release(value)` has no Home authority and `drop` is no
  alias.
- Former `move/view/shared` target spellings are historical and remain
  unsupported. Inactive ownership lookalikes must continue to fail fast.

Feature status and gates
- Check the [language status index](status-index.md) before treating an example
  or parser path as live support. Grammar status and profile availability are
  separate axes.
- `@rune CallableContract(query)` is an accepted target for receiver-reading,
  non-mutating/non-suspending instance queries, but parser/resolver activation
  remains 0. Types and arity stay in the method signature. See
  [callable contracts](callable-contracts.md).
- `throw` is prohibited and parser-rejected with a stable freeze tag. It is not
  a feature that can be enabled by a compatibility toggle.
- **2026-11-16 ([ADR-004](../../development/adr/adr-004-failure-surface-catch-and-cleanup.md), maintainer decision):** the trailing `catch` and `cleanup` forms stay in the language, redefined over `Result` (`catch` handles `Result::Err`, not exceptions). They are not built yet; `throw` and exceptions do not return. The next bullet describes the current rejection.
- source `try`, `throw`, `catch`, exception `finally`, and
  `RecoverableFailure` are rejected target
  surfaces. Typed Result-only postfix `?` is the accepted unchanged-error
  propagation marker; Option `?` and implicit conversion are rejected. Its
  verified production route remains 0. See the
  [Result/exit C′ SSOT](../../development/current/main/design/language-result-propagation-and-exit-transaction-ssot.md).
- standalone `cleanup {}` owns lexical exit. Box-member `fini {}` is the
  non-callable last-Home hook; direct `obj.fini()` is a retirement target.
  `close()`/`shutdown()` are ordinary methods. See
  [scope-exit-semantics.md](scope-exit-semantics.md) and
  [lifecycle.md](lifecycle.md).
- `co` / `nowait` / `await`, `Channel<T>`, and `sync box` are
  concurrency-profile surfaces, not a general Stage1/selfhost promise. See
  [the concurrency status](../concurrency/semantics.md).

Selected current reserved keywords
- control: `if`, `else`, `guard`, `loop`, `match`, `break`, `continue`, `return`
- decl: `static`, `box`, `record`, `enum`, `brand`, `type`, `local`, `using`, `delegate`, `as`
- lit: `true`, `false`, `null`, `void`

Selected contextual forms
- declaration header: `uses`
- accepted Home targets, partly connected in Rust (see the status index):
  declaration `take` and expression `share`; provisional result `from` (none
  is a current reserved keyword, and `share(...)` remains an ordinary call)

Expressions and Calls
- Function call: `f(a, b)`.
- [Reserved call forms](function-call-evaluation.md#reserved-bare-call-forms)
  include the statement `print(expr)` and `mem.name(...)` within a
  `fastmem ContractName { ... }` region. Bare `exit`, `str`, and `Range`
  follow ordinary name resolution.
- Accepted target, production 0: `panic(message)` uses the ordinary function
  call syntax but is a reserved terminal builtin with semantic signature
  `panic(String) -> Never`. It is not shadowable, returns no value, cannot be
  caught, and still runs lexical cleanup/Home release before the final Fault.
  `Never` has no source type spelling in v1. Use `Result<T,E>` for expected or
  caller-actionable failure; `throw`/`try`/`catch` are not alternatives.
- Method call: `obj.m(a, b)` — typed `Method(Some(receiver))` を通常の
  canonical target として保持する。
  - receiver は `callee` に一度だけ保持し、`args` は明示的な source 引数だけを持つ。
  - 各 nominal Box の visible method 名は一意。static/instance、arity違い、
    delegate forwarding は同名overloadを作らず、衝突は引数評価前にrejectする。
    別Boxの同名methodはowner/receiverが異なるため許可する。
  - file の関数は static box の中だけに書く([ADR-005](../../development/adr/adr-005-file-functions-live-in-static-boxes.md)、
    メンテナ決定 2026-11-26)。box の外の `function`・`static function` は
    compile error。呼び方は、箱の中で `me.f(x)`、外から `Box.f(x)`。
  - 名前は箱ごとに 1 つ。`f/1` と `f/2` は、1 つの箱に並べられない。
  - 実装済み。box の外の `function`・`static function` は、parser が
    `decl/function-outside-box` で拒否する。決まりの持ち主は
    [repl.md の File Mode](repl.md#file-mode-a-file-holds-declarations-only)。
  - `CallableContract(query)` が無い通常の declared-instance call は、source
    declaration に基づく accepted `OpaqueObservable` effect contract を持つ。
    resolver facts issuer は着地済みだが、physical production issuer はまだ 0。
    これは最適化barrierの仕様だけを固定する。
    Dynamic invocation の result/Home/suspension 契約を流用する意味ではない。
  - 旧 Known/Unique instance→function rewrite は退役済みで、名前・header・suffix
    から別の Global target を再構築しない。
  - Unknown/core の BoxCall routing と明示的な `toString` 系 early route は維持する。
  - バックエンド（VM/LLVM/NyRT）は統一形状の呼び出しを受け取る。
- Member: `obj.field` or `obj.m`

Display & Conversion
- Human‑readable display: `x.toString()`（推奨）
  - ユーザーBoxで表示をカスタムしたい場合は `str()` または `stringify()`（互換）を実装する。`toString()` を `str()/stringify()` に再ルーティングしていたのは、退役した Rust VM（2026-12-09 に削除）である。
- Debug表示（構造的・安定）: `repr(x)`（将来導入、devのみ）
- JSONシリアライズ: `toJson(x)`（文字列）/ `toJsonNode(x)`（構造）

Operators (precedence high→low)
- Unary: `! ~ - weak` (`weak <expr>` produces a `WeakRef`; `weak(expr)` is invalid)
- Multiplicative: `* / %`
- Additive: `+ -`
- Compare: `== != < <= > >=`
- Logical: `&& ||` (short‑circuit, side‑effect aware)

Semicolons and ASI (Automatic Semicolon Insertion)
- Allowed to omit semicolon at:
  - End of line, before `}` or at EOF, when the statement is syntactically complete.
- Not a statement end ([statements.md](statements.md) owns the rule):
  - Line break immediately after a binary operator: the expression continues (e.g., `1 +\n2`)
  - Ambiguous continuations; parser must Fail‑Fast with a clear message.

Truthiness (boolean context)
- SSOT: `reference/language/types.md`（runtime truthiness）
- 実行上は `Bool/Integer/Float/String/Void` が中心。`BoxRef` は一部のコアBoxのみ許可され、その他は `TypeError`（Fail-Fast）。
- `null` は `void` の別名（構文糖衣）。どちらも boolean context では `TypeError`。

Equality and Comparison
- SSOT: `reference/language/types.md`（`==`/`!=` と `< <= > >=` の runtime 仕様）
- `==` の cross-kind は **`Integer↔Float` のみ**（精密ルール）。それ以外の mixed kinds は `false`（エラーではない）。
- `< <= > >=` は `Integer/Float/String` の **同型同士**のみ（異型は `TypeError`）。

String and Numeric `+`
- SSOT: `reference/language/types.md`（runtime `+` 仕様）
- `Integer+Integer` は加算、`Float+Float` は加算、`Integer↔Float` は `Float` に昇格して加算。
- 文字列連結は、左が `String` のときだけ: `String + <non-void>`。右は types.md §4.1 の表示表で文字列化される。`<非String> + String`（例: `1 + "a"`）は `TypeError`。
- ただし `Void` / `Null` を文字列 `+` に混ぜるのは `TypeError`。
- 新規コードで文字列化して連結したい場合は明示的に `x.toString()` を使う。`"" + x` は legacy compatibility としてまだ残っているが、推奨スタイルではない。

Blocks and Control
- `if (cond) { ... } [else { ... }]`
- `guard cond else { ... }` — early-exit branch
- `loop cond { ... }` — condition loop
- `loop i in start..end { ... }` — range loop header, end-exclusive.
  The standalone `start .. end` expression sugar has been retired.
- `loop { ... }` — infinite loop
- `match expr { pattern => expr, _ => fallback }` — MVP match form; no `case` keyword

Collections and failure values
- `record Name { field: Type = default }` declares an identity-free aggregate
  shape; scalar literal defaults are construction defaults, not runtime record
  storage.
- `local r = Name { field: value }` constructs a local record value; `Name {}`
  fills declared defaults, and `Name { field }` means `Name { field: field }`.
  Field reads such as `r.field` are accepted for tracked local records.
- Constructor lookup is type-namespace based, so `local Name = 1; Name { Name }`
  still means “construct record `Name` with shorthand value `Name`”.
- `local next = r with { field: value }` copies a tracked local record and
  replaces selected fields without mutating `r`. `with` is record-only; boxes
  use explicit `new Box { field: expr }` or named copy/update methods.
- Narrow same-owner helper calls may accept a local record argument when the
  helper parameter declares the exact record type. This is compiler-local
  scalarization only: no runtime record object, no record return value, no
  storage escape, and no backend record lowering.
- `record` is not an ordinary mutable owner replacement. Use `box` for
  identity, lifecycle, methods, and DirectArray ownership; use `record` for
  identity-free state/data bundles that remain inside an accepted record lane.
- `local xs = []` — ordinary `AnyDefault` Array; an explicit supported
  `local xs: Array<T> = []` attaches a typed element contract
- `xs.push(v)`, `xs.get(i)`, `xs.set(i, v)`, `xs.insert(i, v)`, `xs.length()` — Array operations
- direct literal / `push` / `set` / `insert` values are checked against typed `Array<T>` when known
- unresolved generic element contexts such as `Array<T>` fail-fast until a later generic row
- ordinary `Array<T>` literals use JSON v0 `ArrayLiteral` / ArrayBox route; `PackedArray<T>` has no fallback
- `PackedArray<T>` — packed residence request; no silent fallback
- source `PackedArray<Record>` field declarations emit metadata-only pilot rows when eligible; backend lowering remains closed
- `local opt: Option<T> = Option::Some(v)` / `Option::None`
- `local res: Result<T,E> = Result::Ok(v)` / `Result::Err(e)`
- `guard let Result::Ok(v) = res else { ... }` — narrow enum-variant guard sugar
- `Result.Ok(v)` is not canonical; dot is object/member access

Array write contract
- Evaluate the receiver, index when present, and value once in that order. Let
  `n` be the array length when the write takes place.
- `insert(i, v)` accepts `0 ≤ i ≤ n`, including zero in an empty array and
  `n` at the end. It inserts at `i`, shifts later elements one slot to the
  right, and leaves length `n+1`. The operation returns no value.
- Set replaces an existing element for `0 ≤ i < n` and appends at `i = n`.
  Insert and Set signal a Fault at the write site for `i < 0` or `i > n`.
  A rejected write, including a failed Set or append, preserves the array's
  length, elements, and installed element contract.
- Earlier completed effects remain visible. The Fault successor runs the
  required cleanup and preserves the first Fault. A catch follows the
  [function exit rules](function-exit-and-entry-result.md). An uncaught Fault
  reports a diagnostic and exits with status 70.
- This is the checked source contract. Activation in the compiler and its
  executable paths is tracked separately.

Return type annotations
- `name(args): Type { ... }` declares a semantic result contract and preserves
  its source spelling in metadata.
- Return type annotation is optional, but omission means an unannotated result
  contract rather than implicit `void` or source-level type inference.
- Write `: void` when the no-value contract should be explicit. Ordinary
  function/method fallthrough is Unit; only explicit `return expr` returns a
  value. See `function-exit-and-entry-result.md`.
- `void` is valid inside generic annotations, e.g. `Result<void, Error>`.

Declaration metadata
- `@rune ...` attaches declaration-local metadata. It is not statement syntax.
- Canonical inline metadata:
  - `@rune Inline(prefer)` — best-effort inline request.
  - `@rune Inline(avoid)` — avoid soft inline.
  - `@rune Inline(required)` — fail-fast required inline; the MIR verifier must
    accept the supported required leaf shape before the optimizer consumes it.
- No rune is the normal policy. Default automatic leaf inline is a parked
  target and will add no `Inline(auto)` syntax. Module-wide residual-Call-zero
  proof for `required` is also parked behind its named callsite-plan row.
- `@rune Hint(hot)` / `@rune Hint(cold)` remain advisory tuning metadata.
- Compat spellings such as `@hint(inline)` and
  `@rune Lowering(inline_required)` are accepted during migration but are not
  the preferred source surface.
- See: [runes.md](runes.md).

MIR observability (`__mir__`, dev-only)
- `__mir__.log("label", v1, v2, ...)` records MIR-level debug values.
- `__mir__.mark("label")` records a label-only marker.
- The hook is for observation and debugging; it does not change program meaning.
- Scope-wide MIR / assembly dumps are handled by tooling and `hako_check`,
  not by adding a dump syntax to ordinary `.hako` code.

Using / SSOT
- Dev/CI: file‑based `using` allowed for convenience.
- Prod: `hako.toml` preferred; `nyash.toml` remains a compatibility config
  name. Duplicate imports or alias rebinding is an error.

Errors (format)
- Always: `Error at line X, column Y: <message>`
- For tokenizer errors, add the reason and show one nearby line if possible.

Dev/Prod toggles (indicative)
- `NYASH_DEV=1` — developer defaults (diagnostics, tracing; behavior unchanged)
- `NYASH_ENABLE_USING=1` — enable using resolver
- The entry is `static box Main { main() { ... } }`. A top-level `main()` is not an entry ([file rule](repl.md#file-mode-a-file-holds-declarations-only)); `NYASH_ENTRY_ALLOW_TOPLEVEL_MAIN` does not change this rule.

Notes
- Keep the language small. Prefer explicit conversions (`x.toInteger()`, `x.toString()`, `x.toBool()`) over implicit coercions. The one implicit step is the numeric promotion of an Integer operand to Float inside an operation that has a Float operand (types.md, decision 2026-12-15); nothing converts Bool or String to a number.
- Builder rewrites method calls to keep runtime dispatch simple and consistent across backends.

## LoopRange profile status (2026-05-15)

Canonical range loop:

```hako
loop i in start..end {
    use(i)
}
```

Current phase-1 selfhost profile: entry-bound capture, end-exclusive range,
fixed step `1`, continue-safe step routing, and read-only index facts. Fresh
body-local writes are accepted; loop-carried writes remain fail-fast under the
current carrier policy.

Bootstrap/profile readers must not desugar this shape to
`local i; loop i < end; i += 1`. For the full bootstrap / phase-1 support
manual, see
[stage-profiles.md](stage-profiles.md).
