# Hakorune Reference Documentation 📖

このディレクトリには、Hakorune プログラミング言語の正式な技術仕様が含まれています。

仕様には、決めたけれどまだ動かない機能もあります。今動く範囲は
[ルート README の Status](../../README.md#status) と
[機能の状態](language/status-index.md) を見てください。先頭に `Historical` とある頁は当時の記録です。

## 📚 サブディレクトリ

### language/
- 入口: [language/README.md](language/README.md)
- 言語仕様（構文、型システム、Box仕様、デリゲーション）
- 正式な言語リファレンス
- Home / handle / transfer / `share` の正本:
  `docs/reference/language/ownership.md`
- bootstrap / phase-1 で使える `.hako` surface profile:
  `docs/reference/language/stage-profiles.md`

### architecture/
- 旧アーキテクチャの記録が多い（Rust VM、llvmlite、plugin の移行）。今の compiler の設計は
  [設計図](../development/current/main/design/mirbuilder-blueprint.md)
- Rust ownership / borrow / Drop migration reference:
  `docs/reference/architecture/rust-to-hako-lifecycle-projection.md`

### mir/、ir/
- MIR の命令セット: [INSTRUCTION_SET.md](mir/INSTRUCTION_SET.md)
- MIR の入口: [mir-unified-reference.md](architecture/mir-unified-reference.md)
- AST JSON v0: [ast-json-v0.md](ir/ast-json-v0.md)

### abi/、plugin-abi/
- ABI の入口: [ABI_INDEX.md](abi/ABI_INDEX.md)

### config/、環境変数
- `hako.toml`: [hako-toml.md](config/hako-toml.md)
- 環境変数: [environment-variables.md](environment-variables.md)

### concurrency/
- `co` / `task_scope` / `nowait` / `await` / `Channel` / `sync box` / `context` / `worker_local` の reference
- current structured-concurrency CONC status and semantics manual

### runtime/
- runtime/kernel/substrate reference manuals
- current substrate capability manual: `docs/reference/runtime/substrate-capabilities.md`
- runtime threading substrate reference:
  `docs/reference/runtime/threading.md`
- runtime plugin loadset selection:
  `docs/reference/runtime/plugin-loadsets.md`
- standalone EXE route vocabulary:
  `docs/reference/runtime/standalone-exe-routes.md`
- provider package v0 command/output/preflight:
  `docs/reference/runtime/provider-package-v0.md`

### boxes-system/
- Box システムの歴史資料が中心: [boxes-system/README.md](boxes-system/README.md)
- `.hako` app file input quick reference:
  `docs/reference/boxes-system/filebox.md`

### plugin-system/
- 入口: [plugin-system/README.md](plugin-system/README.md)
- BID-FFI（Box Interface Definition - Foreign Function Interface）
- プラグイン開発ガイド

### execution-backend/、jit/、`pyvm-usage-guidelines.md`
- 退役した VM、JIT、PyVM の記録

### invariants.md、constraints.md、macro/、testing-quality/
- 不変条件、制約、マクロの権限（設計）、golden dump の試験（旧）

## 📝 注意事項
開発中の設計は [`docs/development/`](../development/README.md) にあります。

Concurrency note:
- new concurrency Boundary model owner は `docs/reference/concurrency/boundary-model.md`
- implementation taskboard / compat archive rule owner は
  `docs/development/current/main/design/concurrency-boundary-migration-taskboard-ssot.md`
- current user-facing concurrency manual owner は `docs/reference/concurrency/semantics.md`
- `lock` / `scoped` / `worker_local` の historical/provisional state-model SSOT は `docs/reference/concurrency/lock_scoped_worker_local.md`

Runtime substrate note:
- current capability manual owner は `docs/reference/runtime/substrate-capabilities.md`
- runtime ThreadApi / Scheduler / ThreadRegistry reference owner は
  `docs/reference/runtime/threading.md`
- language-facing low-level capability entry は
  `docs/reference/language/low-level-capabilities.md`

Language stage profile note:
- canonical grammar owner は `docs/reference/language/EBNF.md`
- bootstrap / phase-1 support manual owner は
  `docs/reference/language/stage-profiles.md`
- practical current syntax summary は
  `docs/reference/language/quick-reference.md`
- accepted target ownership semantics は
  `docs/reference/language/ownership.md`。構文の parser-live 状態は EBNF と
  grammar registry を優先する
- old guide / cheat-sheet files outside `docs/reference/language/` may be
  historical stubs. Do not treat them as canonical language surface.
