# コードの地図

どこを見ればよいかの入口。設計は[設計図](../development/current/main/design/mirbuilder-blueprint.md)が正本。

| 場所 | 中身 |
|---|---|
| `src/parser/` | 構文の読み取り |
| `src/mir/resolved_semantics/` | 名前・型・原典の証拠(Resolve) |
| `src/mir/normal_callable_semantic_package/` | 所有と片付けの証明、普通の program の束 |
| `src/mir/builder/` | MIR を作る(Lower) |
| `src/mir/passes/`、`src/mir/verification/` | MIR の変換と検査 |
| `src/runner/` | CLI から各出力への入口 |
| `crates/nyash-llvm-compiler/`、`lang/c-abi/` | LLVM で object を作り、link する |
| `crates/nyash_kernel/` | EXE が使う実行時の関数 |
| `lang/src/` | `.hako` で書いたコンパイラ(セルフホスト用) |

Rust の VM は 2026-12-09 に撤去した。実行は `--emit-exe` で EXE を作る。
