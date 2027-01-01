# design/

長く参照する設計図の置き場。作業の記録は `../phases/`、調べた記録は `../investigations/` に置く。

登録(どの文書が、何の持ち主か)は [`registry/`](registry/README.md) が正本で、引き方は [`INDEX.md`](INDEX.md)。この README は navigation-only(案内だけ)で、載せても持ち主にはならない。

## まず読む

| 題 | 文書 |
|---|---|
| **MirBuilder(source → MIR)** | [設計図](mirbuilder-blueprint.md)。設計の文書どうしが食い違う時は、これが勝つ |
| 構文ごとの今の入口と、残っている道 | [道案内](mirbuilder-route-guide.md) |
| 所有・失敗・関数と static box | [ADR-003](../../../adr/adr-003-counted-box-default.md)、[ADR-004](../../../adr/adr-004-failure-surface-catch-and-cleanup.md)、[ADR-005](../../../adr/adr-005-file-functions-live-in-static-boxes.md)、[ADR-006](../../../adr/adr-006-static-box-holds-only-static-methods.md) |
| プラグイン | [ADR-001](../../../adr/adr-001-no-corebox-everything-is-plugin.md)、[ADR-007](../../../adr/adr-007-plugin-calls-follow-the-ordinary-lifecycle.md)、[プラグイン ABI](../../../../reference/plugin-abi/plugin-abi.md) |
| EXE と kernel の境目 | [ABI の案内](../../../../reference/abi/ABI_INDEX.md) |
| 種(seed)と selfhost の順・始める条件 | [作業カードの「種の前」](../investigations/mirbuilder-blueprint-work-2026-11-17.md#種の前) |
| 配列・Map のリテラル | [collection-literal-construction-ssot.md](collection-literal-construction-ssot.md) |
| 箱の生成と片付けを LLVM へ | [constructor-lifecycle-llvm-lowering-ssot.md](constructor-lifecycle-llvm-lowering-ssot.md) |
| 小さい WASM の出力 | [wasm-hako-only-output-roadmap-ssot.md](wasm-hako-only-output-roadmap-ssot.md) |
| 名前の決まり | [hakorune-naming-and-rename-task-order-ssot.md](hakorune-naming-and-rename-task-order-ssot.md) |

## 古い文書について

ここには約 700 の文書があり、多くは前の進め方(JoinIR、CorePlan、Recipe、kernel の置き換えなど)の時の物。「active」「SSOT」「唯一」と書いてあっても、上の表と食い違う時は、上の表が正しい。`Status: Historical` の文書と `archive/` は、作業の根拠にしない。

前にここに並んでいた一覧は、git の履歴(2026-12-31 より前)にある。
