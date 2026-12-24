# Hakorune Style Guide

The samples on this page show layout. Not all of them compile today; see
[feature status](../reference/language/status-index.md).

Goals
- Keep Hakorune sources readable and structured. Favor simple, predictable formatting.

Formatting
- Indent with 2 spaces (no tabs).
- Braces: K&R style (opening brace on the same line).
- Max line length: 100 characters (soft limit).
- One statement per line. Use semicolons only when placing multiple statements on one physical line.
- Blank lines: separate top‑level `box` declarations with one blank line; no trailing blank lines at file end.

Statements and ASI
- Newline is the primary separator. See [statements](../reference/language/statements.md).
- Do not insert semicolons before `else`.
- When breaking expressions across lines, break after an operator or keep the expression grouped.

using
- Place all `using` lines at the top of the file, before code.
- One `using` per line; no trailing semicolons.
- Sort `using` targets alphabetically; group namespaces before file paths.
- Prefer `as` aliases for readability. Aliases should be `PascalCase`.
- Do not use `include` in new code.

String concatenation policy
- Avoid using `"" + id` (implicit to-string) when building map/register keys or control values.
- Use explicit conversion helpers instead, e.g. `StringHelpers.int_to_str(id)`.
- Plain string building for messages or JSON emit is allowed to use `+` for clarity (no key/control impact).

Naming (conventions for Hakorune code)
- Boxes (types): `PascalCase` (e.g., `StringHelpers`, `PathBox`).
- Methods/functions: `lowerCamelCase` (e.g., `length`, `substring`, `lastIndexOf`).
- Local variables: concise `lowerCamelCase` (e.g., `i`, `sum`, `filePath`).
- Constants (if any): `UPPER_SNAKE_CASE`.

Structure
- Top‑to‑bottom: `using` → static/box declarations → helpers → `main`.
- Keep methods short and focused; prefer extracting helpers to maintain clarity.
- Prefer pure helpers where possible; isolate I/O in specific methods.

Box layout
- 順序は、1) フィールド（`name`、`name: Type`、`= expr` つき）、2) メソッド（`birth` を含む）。
- 計算で求める値は、ふつうのメソッド `name()` で書く。`computed` / `once` / `birth_once` は新しく使わない。
- 先頭群の後ろはメソッドのみを記述する。
- メンバ間の空行・コメントは許可。アノテーション（将来）もメンバ直前/行末で許可。
- NG: 最初のメソッド以降に stored を追加すること（リンタ警告／厳格モードでエラー）。

良い例
```nyash
box Employee {
  // データ構造（フィールド）
  name: StringBox
  age: IntegerBox
  department: StringBox

  // ここからメソッド
  birth(n, a, d) { me.name = n; me.age = a; me.department = d }
  promote() { }
}
```

悪い例（NG）
```nyash
box Bad {
  id: IntegerBox
  method1() { }
  name: StringBox  // フィールドをメソッドの後に置かない
}
```

ツール
- 警告: 既定は警告（`NYASH_CLI_VERBOSE=1` で詳細を表示）。
- 厳格化: `NYASH_FIELDS_TOP_STRICT=1` でエラーに昇格（Runnerでチェック）。

Examples
```nyash
using core.std as Std
using "apps/examples/string_p0.hako" as Strings

static box Main {
  escJson(s) {  // lowerCamelCase for methods
    local out = ""
    local i = 0
    local n = s.length()
    loop(i < n) {
      local ch = s.substring(i, i+1)
      if ch == "\\" { out = out + "\\\\" }
      else if ch == "\"" { out = out + "\\\"" }
      else { out = out + ch }
      i = i + 1
    }
    return out
  }

  main(args) {
    print("ok")
    return 0
  }
}
```

CI/Tooling
- There is no formatter yet.
- Keep smoke scripts small and fast; place them under `tools/`.
