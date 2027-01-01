# 文書の置き場所

Status: SSOT
Date: 2026-12-31
Scope: `docs/` の置き場所と、文書の書き方の決まり。作業の進め方は [RULES.md](../../RULES.md) が正本。

> 作業の時に読むのは、次の 6 つだけ: `AGENTS.md`(または `CLAUDE.md`)、`docs/development/RULES.md`、`docs/development/current/main/CURRENT_STATE.toml`、[設計図](design/mirbuilder-blueprint.md)、[作業カード](investigations/mirbuilder-blueprint-work-2026-11-17.md)、`src/mir/README.md`。

## どこに何を置くか

| 置き場 | 置く物 |
|---|---|
| `docs/reference/` | 言語・MIR・ABI・runtime の、利用者と実装者が従う決まり |
| `docs/guides/` | 使い方 |
| `docs/development/adr/` | 大きな決定と、その理由 |
| `docs/development/RULES.md` | 作業の進め方(唯一) |
| `docs/development/current/main/` の直下 | 入口だけ。新しい文書を足さない |
| `…/current/main/design/` | 長く参照する設計図。登録は `design/registry/` |
| `…/current/main/investigations/` | 作業カード、記録、調べた事。結論は、設計か reference に書く |
| `…/current/main/workstreams/`、`phases/` | 前の進め方の記録。新しく足さない |
| `docs/development/archive/` | 履歴 |

## 入口の役割

| file | 役割 |
|---|---|
| `CURRENT_TASK.md`・`10-Now.md`・`05-Restart-Quick-Resume.md` | 正本への短い案内。経過を溜めない |
| `CURRENT_STATE.toml` | 今どこか。機械も読む。履歴を足さない |
| [15-Workstream-Map.md](15-Workstream-Map.md) | 今の仕事への案内 |
| 作業カード | 今の順と、これからの仕事。直す時は書き換え、経過を下に足さない |
| 記録 | 終わった回を 1 行ずつ |

## 決まり

1. **1 つの題に、正本は 1 つ。** 別の所には、短い要約と link だけを置く。
2. 新しい文書を作る前に、同じ題の文書を探して、そこを直す。
3. 頭に `Status:`(`SSOT`・`Active`・`Reference`・`Historical`)と `Scope:` を書く。
4. 動かす時・消す時は、参照を同じ commit で直す。札は残さない。外から指される入口だけ、短い札を残してよい。
5. 今の状態を書いた文は、変わった時に書き換える。「前はこうだった」は git に任せる。
6. 入口と作業カードは 1,000 行まで。1 行は 500 字まで。
7. 名前の決まりは `design/hakorune-naming-and-rename-task-order-ssot.md`。
8. smoke の置き場は `tools/smokes/v2/README.md`、`lang/` の置き場は `lang/README.md`。

## 名前だけが残る、今は無い文書

2027-01-01 に、置き換え済みの記録 3,861 本を消した。残した文書や comment に名前だけが出てくる物は、
消す前の commit から読む: `git show 3bc92b2021:<path>`。今の根拠には使わない。
