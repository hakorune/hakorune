# Phase ドキュメント

> **2026-12-24 の整理:** どの生きた文書・コード・検査からも呼ばれない古い記録を、メンテナの決定で消した。
> このページの一部のリンクは切れている。読む時は git の履歴から戻す: `git checkout 24d3a40d4f -- <path>`

> **Historical(2026-11-17、メンテナ決定):** この文書は、古い設計か作業の記録である。**新しい作業を選ぶ根拠にしない。** MirBuilder(source → MIR)の設計は [MirBuilder の設計図](../design/mirbuilder-blueprint.md) を読む。食い違う時は、設計図が勝つ。

このフォルダは、実装フェーズ（Phase 131, Phase 33 等）ごとの詳細記録を保管します。

## Current

- **Current (ACTIVE)**: Phase 296x mimalloc benchmark contract
- **Recently Landed**: Phase 295x mimalloc comparison execution
- **Parent (PAUSED)**: Phase 293x real-app / mimalloc `.hako` bringup
- **Sibling (ACTIVE GUARDRAIL)**: Phase 137x main kilo reopen selection (observe-only)

## Planned / Parked Successors

- **Phase 289x（PROPOSED PLANNING）**: runtime-wide value/object boundary rollout
  - parent SSOT: `../design/lifecycle-typed-value-language-ssot.md`
  - design brief: `phase-289x/289x-90-runtime-value-object-design-brief.md`
  - taskboard: `phase-289x/289x-91-runtime-value-object-task-board.md`
  - guard: phase-137x string lane remains the first proving ground; no runtime-wide implementation starts before that lane is judged

## Recent Landed

- **Phase 295x（LANDED）**: mimalloc comparison execution and remote-free production-facade presentation
- **Phase 294x（LANDED）**: exact `usize` semantic foundation for comparison-quality allocator fields
- **Phase 291x（LANDED）**: CoreBox surface catalog and first legacy cleanup
- **Phase 290x（LANDED）**: ArrayBox surface catalog
- **Phase 277x（LANDED）**: optimization lane closeout judgment
- **Phase 276x（LANDED）**: IPO PGO generate/use first cut
- **Phase 275x（LANDED）**: IPO PGO scaffold
- **Phase 274x（LANDED）**: IPO ThinLTO first cut
- **Phase 273x（LANDED）**: IPO callable-edge contract owner seam
- **Phase 272x（LANDED）**: IPO build-policy owner seam
- **Phase 271x（LANDED）**: closure split thin-entry specialization owner seam
- **Phase 270x（LANDED）**: closure split env scalarization owner seam
- **Phase 269x（LANDED）**: closure split capture classification owner seam
- **Phase 268x（LANDED）**: numeric loop / SIMD compare-select widening
- **Phase 267x（LANDED）**: numeric loop / SIMD integer sum reduction widening
- **Phase 266x（LANDED）**: numeric loop / SIMD integer map widening
- **Phase 265x（LANDED）**: numeric loop / SIMD LoopSimdContract owner seam
- **Phase 264x（LANDED）**: numeric loop / SIMD reduction recognition proof seam
- **Phase 263x（LANDED）**: numeric loop / SIMD induction proof seam
- **Phase 262x（LANDED）**: numeric loop / SIMD policy owner seam
- **Phase 261x（LANDED）**: escape / barrier -> LLVM attrs first seam
- **Phase 260x（LANDED）**: memory-effect owner seam and stats surface
- **Phase 259x（LANDED）**: SimplifyCFG closeout judgment and handoff
- **Phase 258x（LANDED）**: SimplifyCFG single-input-PHI constant propagation
- **Phase 257x（LANDED）**: SimplifyCFG edge-arg trampoline threading
- **Phase 256x（LANDED）**: SimplifyCFG trivial-PHI-target jump threading
- **Phase 249x（LANDED）**: sibling failure runtime wiring
- **Phase 248x（LANDED）**: sibling-failure policy pin
- **Phase 247x（LANDED）**: detached / root-scope policy pin
- **Phase 246x（LANDED）**: await cancelled first cut
- **Phase 245x（LANDED）**: await failure first cut
- **Phase 244x（LANDED）**: VM await contract pin
- **Phase 242x（LANDED）**: task-scope structured-concurrency vocabulary alignment
- **Phase 227x（LANDED）**: semantic simplification owner seam

## Parked Corridors

- **Phase 96x（PARKED）**: vm_hako LLVM acceptance cutover

### Deeper History

- older landed phases remain in their `phase-*` folders
- use the phase folder directly when you need historical detail; this index is not a full landed ledger
- `phase-29cc` remains the long-range Rust -> `.hako` migration orchestration track

## Phase フォルダ構成（推奨）

```
phases/phase-142x/
└── README.md

phases/phase-141x/
├── README.md
├── 141x-90-string-semantic-boundary-review-ssot.md
└── 141x-91-task-board.md
```

## 参照方法

1. **現在の Phase を知りたい** → [../10-Now.md](../10-Now.md)
2. **該当 Phase を詳しく知りたい** → フォルダを開く
3. **設計背景を知りたい** → [../design/](../design/README.md)
4. **調査ログを見たい** → [../investigations/](../investigations/README.md)

---

**最終更新**: 2026-04-22
