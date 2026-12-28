# Statement Separation and Semicolons

Status: Current rules. Newline separation and optional `;` are live in the Rust parser; bare `return` is not live yet.

Function, Script-result, and entry-result boundary semantics are owned by
`docs/reference/language/function-exit-and-entry-result.md`.

Statements belong inside a function body, not at the top level of a file: see
the [file rule](repl.md#file-mode-a-file-holds-declarations-only). The examples below are
fragments of a body.

- A newline can end a statement at the outer level or inside `{...}`.
  Inside `(...)`, `[...]`, or `%{...}`, line breaks are whitespace.
- Outside those groups, a newline ends a statement when the preceding token
  can end an expression or statement. It stays a continuation before `.`,
  `else`, `=>`, or `:`, and between `}` and `catch` or `cleanup`.
- Put a binary operator at the end of the line or group the expression across
  lines. `>` and `>>` at the end of a line continue onto the right operand.
  The parser suggests moving a line-leading operator or wrapping the entire
  expression in parentheses when it rejects the new statement.
- The grammar allows a line break before a required opening `{`, for example
  after an `if` condition. After a complete expression such as `new MapBox()`,
  a block on the next line starts a separate statement.
- `return` takes its expression on the same line. Start a group on that line
  to continue the expression on later lines. `return` followed by a newline
  and a value is rejected while the standalone return statement is pending.
- A semicolon is a separator even inside a group, where it cannot continue an
  expression. With `NYASH_PARSER_ALLOW_SEMICOLON=0`, it is a lexical error.
- A semicolon cannot separate `}` from the `else` of the same `if`.
- Nested `if` statements remain ordinary recursive statement syntax. The
  current canonical resolved nested-If profile is a one-level proof boundary,
  not a restriction on parser nesting or a promise that every deeper/effectful
  shape uses that recipe.
- One‑line multi‑statements are allowed with semicolons: `x = 1; y = 2; print(y)`.
- Method chains can break across lines after a dot: `obj\n  .method()` (newline treated as whitespace).

Style guidance
- Prefer newline separation (no semicolons) for readability.
- Use semicolons only when placing multiple statements on a single line.

Examples
```nyash
// Preferred (no semicolons)
local x = 5
x = x + 1
print(x)

// One line with multiple statements (use semicolons)
local x = 5; x = x + 1; print(x)

// Line continuation by operator
local n = 1 +
          2 +
          3

// Grouping across lines
return (
  1 + 2 + 3
)

// if / else on separate lines without inserting a semicolon
if cond {
  x = x - 1
}
else {
  print(x)
}

// Dot chain across lines
local v = obj
  .methodA()
  .methodB(42)

// Grouped assignment as expression (Stage‑3)
local y = (x = x + 1)    # (x = x + 1) が 1 を返す式として扱われる
if (x = next()) != null {
  print(x)
}
```

Notes（locals）
- `local x` だけの宣言は compile error（`decl/local-initializer-required`）。値がまだ無いときは `local x = null` と書く（決まりの持ち主: [types.md](types.md#static-contract-checks) の規則 6）。
- `null`/`Void` に対するメソッド呼び出し・フィールドアクセスは **TypeError（fail-fast）**（SSOT: `docs/reference/language/types.md`）。

The Rust parser classifies newlines once, before parsing. The Hako parser
follows in a separate round. See the [grammar contract](grammar-contract.md#separator-list-and-precedence-convergence-queue).

## Assignment Expressions（Stage‑3 追加仕様）

Stage‑3 では、制御構造や短絡評価との相性を良くするために「**括弧付き代入を式として扱う**」最小拡張を導入するよ。

Rules
- `x = expr` は従来通り **代入文（statement）** として扱う。
- `'(x = expr)'` のように **括弧で囲まれた代入** だけを、値を返す式（expression）として扱う。
  - 値と型は右辺 `expr` と同じになる（`(x = 1)` の値は `1`）。
- Function/Script result boundaries therefore treat bare `x = expr` as Unit.
  Only the grouped assignment expression can supply an expression value, for
  example as an explicit return expression or a source-classified Script tail.
- この拡張は syntax-3 パーサー surface のみで有効（Rust: `NYASH_FEATURES=stage3` / selfhost: `--syntax-3`、互換 alias `--stage3`）。

Examples
```nyash
# 依然として「文」
x = x + 1

# こちらは「値を返す式」
local y = (x = x + 1)   # y と x の両方が 1 増える

if (x = next()) != null {
  print("got: " + x)
}

return (counter = counter + 1)
```

Notes（実装指針）
- EBNF 上は `assignment_expr := IDENT '=' expr` を定義し、`factor` に ` '(' assignment_expr ')'` を追加する形で表現する。
- lowering では「代入命令 + その結果値を表す SSA 値」を 1 セットで生成し、その ValueId を式の値として返す。
- 仕様を広げすぎないため、当面は「括弧付き代入のみ式扱い」とし、裸の `x = expr` を expression 文に自動昇格するような拡張は行わない。
