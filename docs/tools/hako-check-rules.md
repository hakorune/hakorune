# 旧 hako_check の規則

退役した .hako lint の記録。規則と検査例は、基点 `26fd7707e2` の旧 lint fixture の入力と期待値に基づく。行ベースの走査は `method ` を前提にしており、現在の `name(args) {` を一貫して数えられなかった。以下の ok/ng は当時の期待を示す。

| ID・名前 | 意味 | 旧入力の ok / ng |
| --- | --- | --- |
| HC011 未到達メソッド | 入口から到達できないメソッドを検出する。HC012 で箱全体を出した場合は重ねて出さない | `tests/HC011_dead_methods`。ok は `Main.main` が `helper()` を呼ぶ。ng は `Main.unused/0` が未到達 |
| HC012 未参照 static box | 参照されない static box を検出する | `tests/HC012_dead_static_box`。ok は `HelperBox` を参照。ng は `UnusedBox` が未参照 |
| HC013 メソッド重複 | 同じ箱の同名・同引数数のメソッドを検出する | `tests/HC013_duplicate_method`。ok は `add/2` と `add/3`。ng は `add/2` の二重定義。間に空行やコメントがある形も ng |
| HC014 入口なし | `Main.main` または `main` が無い入力を検出する | `tests/HC014_missing_entrypoint`。ok は `Main.main` がある。ng は `Main.run` だけ。補助箱だけの例も ng |
| HC015 引数数不一致 | 呼び出しの引数数を見つかった宣言と照合する | `tests/HC015_arity_mismatch`。ok は `Calculator.add(1, 2)`。ng は `Calculator.add()` と `Helper.double(1, 2)` |
| HC016 未使用 alias | `using … as` で宣言した別名が使われていないときに検出する | `tests/HC016_unused_alias`。ok は `Str` を使う。ng は宣言だけ |
| HC017 非 ASCII 引用符 | スマート引用符を探す | `tests/HC017_non_ascii_quotes`。ok は ASCII の引用符、ng はスマート引用符。規則は skip され、期待 JSON は空の診断だった |
| HC018 トップレベル local | メソッドの外側にある `local` の宣言を検出する | `tests/HC018_top_level_local`。ok はメソッド内に宣言。ng はファイルの先頭に宣言 |
| HC019 未使用コードのまとめ | 未到達のメソッドと未参照の static box をまとめて診断する | `tests/HC019_dead_code`。ok は helper が参照される。ng は `Main.unused/0` と `UnusedBox` が残る |
| HC020 到達不能ブロック | MIR の CFG に到達情報があれば `reachable = false` のブロックを診断する | 専用 `tests/HC020_*` は無い。旧 CFG smoke は `reachable = false` のタグを検査。到達可能なら診断しない |
| HC021 analyzer の直接 I/O | analyzer rule の直接ファイル I/O やファイル操作を検出する | `tests/HC021_analyzer_io_safety`。ok は渡された本文を処理。ng は rule が `new FileBox` やファイル操作を使う |
| HC022 Stage-3 記法 | 当時 Stage-3 ゲートの対象だった `while` や `for` を検出する | `tests/HC022_stage3_gate`。ok は `loop(...)`。ng は旧 `while`・`for` |
| HC023 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC024 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC025 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC026 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC027 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC028 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC029 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC030 未割当 | 旧 lint に実装なし | ok/ng fixture なし |
| HC031 波括弧の不均衡 | 開く波括弧と閉じる波括弧の釣り合いを調べる | `tests/HC031_brace_heuristics`。ok は釣り合う。ng は開き2、閉じ1 |
| HC032 制限付き loop | 指定時に入れ子 loop、`continue`、末尾以外の step を診断する | `tests/HC032_restricted_loop`。ok は step が末尾の単一 loop。ng は `continue` と入れ子の loop |

範囲外の旧ルールには、static box 直下の代入（HC001）、`include` の禁止（HC002）、引用符無しの `using`（HC003）、グローバル代入（HC010）もあった。JSONFrag の簡易検査も HC020 の番号を使っていた。

.hako のソースを見る新しい道具は .hako で書く。Python の道具は増やさない。

[selfhost の後](../development/current/main/design/selfhost-bootstrap-route-ssot.md#after-selfhost-later-work)に、.hako の parser の AST を読む閉じた EXE の道具として .hako で作り直す。
