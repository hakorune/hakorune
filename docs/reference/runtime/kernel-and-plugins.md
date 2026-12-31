# kernel とプラグインの分け方

Status: 方向は採用済み。どこまで動くかは、下の「今」を見る。

| 物 | 置き場 | 例 |
|---|---|---|
| 基本の箱 | kernel に組み込み | 文字列・配列・Map |
| コンパイラが必ず使う入出力 | kernel に組み込み | ファイル・環境変数 |
| 外の世界に触る箱 | プラグイン | 窓・通信・ほかの言語の library |

- `.hako` からは、どちらも普通の箱に見える。型名は、提供元で変わらない。
- 1 つの process の中で、1 つの型の提供元は 1 つ。プログラムが動き出す前に決め、途中で変えない。
- 静的に組み込んでも、プラグインはプラグインのまま。

## 今

閉じた EXE から呼べるプラグインの method は、引数なしで結果が `i64` の物だけ。ファイルと環境変数の操作も、EXE ではまだ一部しか動かない。

## 正本

- 決めた理由: [ADR-001](../../development/adr/adr-001-no-corebox-everything-is-plugin.md)
- 寿命: [ADR-007](../../development/adr/adr-007-plugin-calls-follow-the-ordinary-lifecycle.md)
- C の形: [box-method-abi.md](../plugin-abi/box-method-abi.md)
- どのプラグインを読むか: [plugin-loadsets.md](plugin-loadsets.md)
- 設定の file: [hako-toml.md](../config/hako-toml.md)
