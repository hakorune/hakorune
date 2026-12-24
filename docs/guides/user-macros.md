# User Macros (MacroBoxSpec) — Phase 2

> Historical: user macros do not compile to an executable today: the compiler stops with an error when a user macro is registered. The `--backend vm`, `--profile lite` and `--macro-top-level-allow` options below do not work. Current page: [macro-profiles.md](macro-profiles.md).

Status: PoC complete; legacy PyVM sandbox route available as opt-in. This guide explains how to author and run user macros in Nyash, with Rust VM kept only as an explicit compat/proof route.

## Quickstart

- Register user macros (recommended minimal env):
  - `NYASH_MACRO_ENABLE=1`
  - `NYASH_MACRO_PATHS=apps/macros/examples/echo_macro.hako`
- Run your program through the explicit compat/proof lane (macro expansion happens once before MIR):
  - `./target/release/hakorune --backend vm apps/tests/ternary_basic.hako`（explicit compat/proof keep）

Environment overview (recommended minimal set)
- `NYASH_MACRO_ENABLE=1`（既定ON）
- `NYASH_MACRO_PATHS=...`（カンマ区切りのNyashマクロファイル）
- `NYASH_MACRO_STRICT=1`（既定: 厳格）
- `NYASH_MACRO_TRACE=0|1`（開発用トレース）

- Runner route follows the current mainline selfhost path. Internal child route is preserved only for compat/proof keep (`NYASH_MACRO_BOX_CHILD_RUNNER=0` でのみ有効）。

Backward compat (deprecated)
- `NYASH_MACRO_BOX_NY=1` + `NYASH_MACRO_BOX_NY_PATHS=...` → 今後は `NYASH_MACRO_PATHS` を使ってね

## Philosophy
- Hybrid approach: built-in (Rust) for minimal/core derives; user macros in Nyash (legacy PyVM sandbox route available for flexibility).
- Deterministic, sandboxed execution: default denies IO/NET/ENV.
- Unified interface: AST JSON v0 + MacroCtx. Expansion occurs pre-MIR.

MacroCtx (MVP)
- Rust側に最小の `MacroCtx` と `MacroCaps` を用意（将来のAPI統合のため）。
- フィールド/メソッド（MVP）:
  - `MacroCtx::from_env()` → 環境からcapabilitiesを組み立て（親プロセス）
  - `ctx.gensym(prefix)` → 衛生識別子生成
  - `ctx.report(level, message)` → 開発用レポート（標準エラー）
  - `ctx.get_env(key)` → 環境取得（`NYASH_MACRO_CAP_ENV=1` のときのみ）
- 実行契約（PoC）：ランナーは `expand(json, ctx)` を優先し、失敗した場合は `expand(json)` にフォールバックします（後方互換）。

## Authoring a Macro

Create a Nyash file that defines `static box MacroBoxSpec` with an `expand(json[, ctx])` method returning a JSON string (AST JSON v0). Methods of a static box are static; do not write `static function` members ([ADR-006](../development/adr/adr-006-static-box-holds-only-static-methods.md), 2026-11-26):

```nyash
static box MacroBoxSpec {
  expand(json, ctx) {
    // json: string (AST JSON v0)
    // ctx:  string (JSON; {caps:{io,net,env}} MVP). Optional for backward compatibility.
    // return: string (AST JSON v0)
    return json  // identity for MVP
  }
}
```

Whole-file compilation contract:

- source-file expansion receives a `Program` root and must return a `Program`
  root
- returning another AST kind is a macro contract error before MIR compilation
- the runner does not wrap the node in a Program or retry the unexpanded/Legacy
  route
- generic AST JSON tooling remains node-generic

Example (repo): `apps/macros/examples/echo_macro.hako`.

Editing template (string literal uppercasing)
- Example: `apps/macros/examples/upper_string_macro.hako`
- Behavior: if a string literal value starts with `UPPER:`, the suffix is uppercased.
  - Input: `print("UPPER:hello")` → Output: `print("HELLO")`

## Running your Macro

Register and run via env (simple):

```bash
export NYASH_MACRO_ENABLE=1
export NYASH_MACRO_PATHS=apps/macros/examples/echo_macro.hako

# Run your program (macro expansion happens before MIR)
./target/release/hakorune --backend vm apps/tests/ternary_basic.hako  # explicit compat/proof keep
```

Self‑host path（NYASH_USE_NY_COMPILER=1）での前展開（開発用）

```bash
NYASH_USE_NY_COMPILER=1 \
NYASH_MACRO_SELFHOST_PRE_EXPAND=1 \
./target/release/hakorune --backend vm apps/tests/ternary_basic.hako  # explicit compat/proof keep
```

Notes: selfhost pre-expand は Rust VM compat/proof keep。historical PyVM 比較は `tools/historical/pyvm/*.sh` を使う。

CLI プロファイル（推奨）
- `--profile dev`（既定相当: マクロON/厳格ON）
- `--profile lite`（マクロOFFの軽量モード）
- `--profile ci|strict`（マクロON/厳格ON）
  - 例: `./target/release/hakorune --profile dev --backend vm apps/tests/ternary_basic.hako`（explicit compat/proof keep）

Notes
- Built-in child route (stdin JSON -> stdout JSON) remains available when `NYASH_MACRO_BOX_CHILD_RUNNER=0`.
- Internal child can receive ctx via env: `NYASH_MACRO_CTX_JSON='{"caps":{"io":false,"net":false,"env":true}}'`
- CLI からも指定可能: `--macro-ctx-json '{"caps":{"io":false,"net":false,"env":true}}'`
- Strict mode: `NYASH_MACRO_STRICT=1` (default) fails build on macro child error/timeout; set `0` to fallback to identity.
- Timeout: `NYASH_NY_COMPILER_TIMEOUT_MS` (default `2000`).

Testing
- Smokes (v2): `tools/smokes/v2/run.sh --profile quick --filter "macro"`
- Golden (identity): `tools/test/golden/macro/identity_user_macro_golden.sh`
- Golden (upper string): `tools/test/golden/macro/upper_string_user_macro_golden.sh`
 - Golden (array prepend 0): `tools/test/golden/macro/array_prepend_zero_user_macro_golden.sh`
 - Golden (map insert tag): `tools/test/golden/macro/map_insert_tag_user_macro_golden.sh`
 - Negative (timeout strict fail): covered by v2 smokes (legacy paths removed)
 - Negative (invalid JSON strict/non‑strict): covered by v2 smokes（legacy paths removed）

Array/Map editing examples
- Array prepend zero: `apps/macros/examples/array_prepend_zero_macro.hako`
  - Transforms every `{"kind":"Array","elements":[...]}` into one with a leading `0` literal element.
  - Example input: `print([1, 2])` → Expanded: elements `[0, 1, 2]`.
- Map insert tag: `apps/macros/examples/map_insert_tag_macro.hako`
  - Transforms every `{"kind":"Map","entries":[...]}` by inserting the first entry `{k:"__macro", v: "on"}`.
  - Example input: `print({"a": 1})` → Expanded entries: `[{"__macro":"on"}, {"a":1}]`.

## Inspect Expanded AST

```bash
./target/release/hakorune --dump-expanded-ast-json apps/tests/ternary_basic.hako
```

Outputs AST JSON v0 after expansion; use this for golden comparison.

## AST JSON v0 Schema

See `docs/reference/ir/ast-json-v0.md` for the minimal schema used in Phase 2.

## Troubleshooting

- Child timeout: increase `NYASH_NY_COMPILER_TIMEOUT_MS` or simplify macro code; strict mode fails fast.
- Invalid JSON from child: ensure `expand(json)` returns a valid AST JSON v0 string.
- Wrong whole-file root: ensure the returned JSON has `kind: "Program"`.
- No changes observed: confirm your macro is registered and the runner route is enabled.
- Capability denied: set caps explicitly（デフォルトは全OFF）
  - `NYASH_MACRO_CAP_IO=1` → IO系Box（File/Path/Dir）許可
  - `NYASH_MACRO_CAP_NET=1` → NET系Box（HTTP/Socket）許可
  - `NYASH_MACRO_CAP_ENV=1` → `MacroCtx.get_env` 許可（将来拡張）

## Roadmap
- MacroCtx capabilities (io/net/env) expressed via nyash.toml per-macro.
- Diagnostics: JSONL tracing (`NYASH_MACRO_TRACE_JSONL`) and span/source maps.
- Golden tests for expanded JSON; strict mode as default.

## Capabilities (io/net/env)

Purpose: restrict side‑effects and ensure deterministic macro expansion.

- Default: all OFF (io=false, net=false, env=false)
- Behavior:
  - io=false → no FileBox/FS access inside macro; AST JSON only
  - net=false → no Http/Socket inside macro
  - env=false → MacroCtx.getEnv disabled; child inherits scrubbed env
- Planned configuration (nyash.toml): see `docs/reference/macro/capabilities.md`
- PoC mapping (current child route): plugins OFF (`NYASH_DISABLE_PLUGINS=1`) + timeout (`NYASH_NY_COMPILER_TIMEOUT_MS`)

## Top-level static MacroBoxSpec (safety)
- 既定では無効（`NYASH_MACRO_TOPLEVEL_ALLOW=0`）。Box宣言なしで `static function MacroBoxSpec.expand` を受理したい場合は `--macro-top-level-allow` を指定してください。
- 退役する([ADR-006](../development/adr/adr-006-static-box-holds-only-static-methods.md)、メンテナ決定 2026-11-26)。macro は `static box MacroBoxSpec { expand(json, ctx) { ... } }` だけに揃える。箱の外の `static function MacroBoxSpec.expand` は ADR-005 の compile error に入り、`NYASH_MACRO_TOPLEVEL_ALLOW` と `--macro-top-level-allow` の特例はなくなる。実装は ADR-006 の (3) の回。
