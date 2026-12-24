# Hakorune ドキュメント

ここは docs の入口です。目的から選んでください。

> 言語リファレンスには、決めたけれどまだ動かない機能も書いてあります。
> 今コンパイルできる範囲は、[ルート README の Status](../README.md#status) を先に見てください。

## プログラムを動かす

1. ビルドする: [ルート README の Build](../README.md#build)([日本語版](../README.ja.md))
2. 最初のプログラムを動かす: [Getting Started](guides/getting-started.md)

`.hako` ファイルは、実行ファイルにコンパイルしてから動かします。

```bash
target/quick/hakorune --backend mir --emit-exe hello hello.hako
./hello
```

- ファイルには宣言だけを書きます。文は `static box Main { main() { ... } }` の中に書きます
  ([File Mode](reference/language/repl.md#file-mode-a-file-holds-declarations-only))。
- 箱の外に関数は書けません。`local` には初期値が要ります。
- オプションの一覧は `hakorune --help` で見ます。

Rust VM、PyVM、vm-hako、`--backend vm`、`--repl` は退役しました。これらを使う手順は、今は動きません。

## 言語を調べる

- [言語リファレンス](reference/language/README.md): 仕様の入口
- [機能の状態](reference/language/status-index.md): 「parser が受け付ける」と「コンパイルして動く」を分けた表
- [構文早見表](reference/language/quick-reference.md)
- [文法(EBNF)](reference/language/EBNF.md)
- [言語以外のリファレンス](reference/README.md): MIR、runtime、ABI、plugin など

## 今の開発を知る

- [CURRENT_STATE.toml](development/current/main/CURRENT_STATE.toml): 今の作業。その `latest_card_path` が今のカード
- [開発ルール](development/RULES.md)
- [コンパイラの設計図](development/current/main/design/mirbuilder-blueprint.md)
- [文書の置き場所](development/current/main/DOCS_LAYOUT.md)
- [道具の入口](tools/README.md)と[検査 script の一覧](tools/check-scripts-index.md)
- [環境変数](reference/environment-variables.md)([開発用 toggle のメモ](ENV_VARS.md))

## フォルダの見分け方

| 場所 | 中身 | 読み方 |
|---|---|---|
| [`reference/`](reference/README.md) | 仕様 | 正本。退役した VM の頁など、古い記録も残っている |
| [`guides/`](guides/README.md) | 読み物 | 今の頁と履歴を、入口で分けてある |
| [`how-to/`](how-to/README.md) | 手順書 | 今の手順 |
| [`tools/`](tools/README.md) | 開発の道具 | 今の道具 |
| [`development/`](development/README.md) | 開発の記録と設計 | 今の作業は `development/current/main/` |
| `architecture/`、`abi/`、`checklists/`、`quick-reference/` | 補助のメモ | 仕様と食い違う時は `reference/` が正しい |
| [`assets/`](assets/) | 画像 | — |

## 履歴

次の場所は、当時の記録です。今の仕様や手順として使わないでください。

- [`archive/`](archive/README.md): 古い文書
- [`design/`](design/): Rust VM の時代の設計メモ
- [`updates/`](updates/)、[`releases/`](releases/): 当時の変更の報告
- [`specs/`](specs/README.md): 古い仕様案
- `development/archive/`、`development/roadmap/`: 終わった段階の記録

ほかの場所でも、先頭に `Historical` か「履歴」と書いてある頁は、当時の記録です。
Nyash はこの言語の前の名前です。古い頁にはこの名前が残っています。

## 文書を書く

- 置き場所は [DOCS_LAYOUT](development/current/main/DOCS_LAYOUT.md) に従います。
- 仕様を変える時は、先に `reference/` を直します([開発ルール 7 節](development/RULES.md))。
- 書き方は [Contributing Docs](guides/contributing-docs.md) を見ます。
