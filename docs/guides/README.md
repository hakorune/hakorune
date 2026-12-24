# Hakorune User Guides

読み物の入口です。仕様の正本は [`docs/reference/`](../reference/README.md) です。

## 今の頁

はじめる:
- [getting-started.md](getting-started.md): ビルドして、最初のプログラムを動かす

書く:
- [style-guide.md](style-guide.md): `.hako` の書き方
- [exception-handling.md](exception-handling.md): 失敗の扱い(決定済み。実装はまだ)
- [box-design-checklist.md](box-design-checklist.md): Box を設計する時の確認表
- [dev-local-alias.md](dev-local-alias.md): 開発用の `@name = expr`
- [contributing-docs.md](contributing-docs.md): 文書の書き方

調べる:
- [troubleshooting/](troubleshooting/README.md): 困った時
- [macro-profiles.md](macro-profiles.md): `--macro-profile` の意味
- [scope-hints.md](scope-hints.md)、[scopebox.md](scopebox.md): scope の補助情報
- [perf/benchmarks.md](perf/benchmarks.md): MIR と EXE の計測
- [comparison/hakorune-vs-others.md](comparison/hakorune-vs-others.md): ほかの言語との比較

実験:
- [wasm-guide/](wasm-guide/README.md): WebAssembly(保守していない実験)

## 履歴

次の頁は当時の記録です。各頁の先頭に、今見る頁を書いてあります。

- ビルド: [build/](build/README.md)、[cranelift_aot_egui_hello.md](cranelift_aot_egui_hello.md)、[exe-first-wsl.md](exe-first-wsl.md)
- 開発: [development-practices.md](development-practices.md)、[dev-mode.md](dev-mode.md)、[selfhost-pilot.md](selfhost-pilot.md)、[testing-guide.md](testing-guide.md)、[testing-matrix.md](testing-matrix.md)、[phi-off-troubleshooting.md](phi-off-troubleshooting.md)
- マクロ: [macro-system.md](macro-system.md)、[macro-box.md](macro-box.md)、[macro-box-nyash.md](macro-box-nyash.md)、[user-macros.md](user-macros.md)、[template-unification.md](template-unification.md)、[loopform.md](loopform.md)、[if-match-normalize.md](if-match-normalize.md)、[controlflow-builder.md](controlflow-builder.md)、[pattern-builder.md](pattern-builder.md)
- 言語と Box: [language-guide.md](language-guide.md)、[language-core-and-sugar.md](language-core-and-sugar.md)、[core-principles.md](core-principles.md)、[box-patterns.md](box-patterns.md)、[operator-boxes.md](operator-boxes.md)、[source-extensions.md](source-extensions.md)、例外構文の互換メモ(`exceptions-` で始まる頁)、[c-abi-bridge-v0.md](c-abi-bridge-v0.md)、[p2p-guide.md](p2p-guide.md)
- 例と教材: [examples/](examples/README.md)、[tutorials/](tutorials/)
