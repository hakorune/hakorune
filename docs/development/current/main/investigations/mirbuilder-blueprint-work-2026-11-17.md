Status: Active
Date: 2026-12-31
Scope: MirBuilder の整理の、今の順と、これからの仕事。終わった回は[記録](mirbuilder-blueprint-record.md)へ。
Related:
- `docs/development/current/main/design/mirbuilder-blueprint.md`(設計図。設計はここ)
- `docs/development/current/main/investigations/mirbuilder-blueprint-record.md`(回ごとの記録。「記録の表」と書いた所はこれ)
- `docs/development/adr/adr-003-counted-box-default.md`

# MirBuilder: 今の順と、これからの仕事

順はこの文書だけを見る。直す時は書き換え、経過を下に足さない。

## いま(2027-01-01、閉じ 67)

物差しは 6 つ。どれも、間違った値は 0。

| 物差し | 数 | 前 |
|---|---|---|
| 普通に書く小さい program 160 本 | 100 本が動く | 79(12-27) |
| 2 つ目の組 40 本 | 33 | 30(12-29) |
| 演算の形 660 | 435 | — |
| 同じ意味の 2 つの書き方 334 組 | 27 組が違う | 43(12-29) |
| 公開 JSON を出せる `.hako` | 907 | 893(12-31 朝) |
| 乱数の loop 1,200 本 | 730 が動く | 425(12-31 朝) |

進め方は設計図の決定 31〜34: 1 本の流れに乗せ、要る時だけ分け、再帰で下ろす。1 回は 300 行まで。成功 → 拒否は 0、間違った値も 0。

## 順

上から 1 つずつ。

| 順 | 回 | やる事 |
|---|---|---|
| 1 | E2a-3・O2d-3 | 捨てる式の入口を 1 つに(「`print(式)` から表示を除いた物」。`print` なら動くのに式だけだと断る形が、174 本中 73 本)。箱の method の真偽を `local` に置く形。E2a-1 で残した絞り(`comparison_domain_record.rs` の `refuses_v1`)を外し、`true \|\| null`・`!null`・到達しない所の `true - 1` も断る。`true + a`(a は Dynamic)を compile で断るか実行時の誤りかは、types.md の読みが分かれるので Astra に相談。整数の単項 `-`(E2a-2)は loop の回で済んでいた |
| 2 | LP-1 の段 3 | 初めに、loop の頭と後ろの表を分ける(`break` の前だけで種類が変わる形のため)。その後、loop が運ぶ値の種類を、歩く前に決める |
| 3 | O3・O4 | `new` と配列を、`if`・`{ }`・loop の中でも。先に、配列の決まりが何か所にあるかの表。**field の配列の範囲外が `null` でなく `0` になる不具合**も、ここで直す。`new Pair { a: 3, b: 4 }`(名前つきの field で作る形)が `OverridesNotCovered` で断られるのも、ここで通す |
| 4 | E2b → E1 | 始める前に、`return` の無い `main` を閉じると失う本数を測り直す(12-28 は 173 本)。先に、loop の片付けの許可表を原典から引く形に(FC-3 の残り)。別の種類への入れ直し。その後、`return` の無い `main` を新しい道だけにする(失う物の一覧を先にメンテナへ)。`local x = null` で始めて別の種類を入れる 18 本も、ここで通す。閉じた後、診断の道はいつも持ち主の記録を渡す形にして、loop で文字列を足す program を `--verify` が断る不具合を直す |
| 5 | RV-2 | static-v2(残り 10 本)を消す。E1 のすぐ後。失う物の一覧と、公開の CLI・ABI を消す事は、先にメンテナへ |
| 6 | KR-2b・NL-2 | 参照を拾う 5 か所を 1 つに。`.hako` の parser の改行 |
| 7 | K3d-5 → K4b → K3e → K3f → K3c | 先に、呼び出しと配列の一時値の確かめを原典から引く形に(FC-3 の残り)。配列の要素の呼び出し、添字の読み、loop の中の初期値、複合代入、null 比較の証拠。K3f の前に、代入の左側を設計相談 |
| 8 | K6 → K10 | 条件の入口(先に、比較の入力の順を決める 2 つの関数を 1 つに。そのまま寄せると 90 本が断られるので、3 種の検査の穴を先に埋める)、`and`・`or`(先に相談)、再代入、ビットとシフト、別の種類への再代入 |
| 9 | O2e・O2b・O5〜O8 | 型の無い `a + b` と比較(値の位置の借りた整数の比較 `return x > 1` は記録に載らず、`borrowed-integer/source-or-cleanup` で断られる。通す時に記録も足す)、呼び出しの結果の箱、組のままの受け渡し、欄の持ち方(O8 は先にメンテナへ) |
| 10 | OR-6〜8 | 型なし仮引数の旧い条件(始め 10、今 10)と `ordinary_new_borrowed*`(始め 105 file・42,405 行)を減らす。OR-7d で 10 条件を消す。10 条件を解く前に、`x + 1`・`x - 1` と入れ子の呼び出しをつなぐ(失う 15 本を守る) |
| 11 | RV-3〜5 | 宣言だけの file と compat-process → Resolve を通らない入口、の順に消す。`record` が原因で互換の道に入る 325 本も、この中で移す |
| 12 | AC-2・RB と、残った形 | 代入の位置の配列、名前のある配列を入れる形、値だけの文、小数・null の静的な条件、型なし仮引数の再代入。中身は[残りの詳細](#残りの詳細)。入門の紙に「まだ動かない」と書いた 2 つ: `loop i in 0..4` と、`print(p)`(箱をそのまま表示)。動いたら紙も直す |
| 間に | SP-4〜8 | 検査の速さ。同じ入力の探し直しを消す。支配関係の計算(`compute_dominators`)を builder の約 10 か所が読むたびにやり直しているので、1 か所の確かめに寄せる。その後、失敗を握る `ssa::local::ensure` も廃止。型なしの static 呼び出しの実引数の確かめを、FC の後は約 2 倍引いている(閉じ 67: 25 行並べて +6%) |
| 間に | 小さい直し | WAT の書き手は入口の block しか書かないのに、分岐のある program も成功にする(行き先の無い `br_if` が出る。断る形に)、`--backend llvm` の片付けの残り(呼び手の無くなった下流 約 700 行、基点から赤い guard 2 本、mock だけを見る smoke 1 本、OBJ の互換の道は完成時の検査の結果を見ない)、minimal・stage1・wat も「完成時の検査に合格した物だけ出す」にする(先に、今は不合格のまま出ている本数を数える)、`return;` の構文、K3g-2、`- 1` の Fault 400 → 302、比較の片側が失敗しうる時の `fault-frame-required`、入れ替わった Map への書き込みの検査 |

選び方: 1 つの事を直すのに触る本体の file の数が、多い所から。旧い道を減らす回(E1・RV-2・OR)は、失う正しい program が十分に減ったら前に出す。穴を埋める回は、その為に要る物から。

## 種の前

上の後に、この順でやる。

| 順 | やる事 | 詳しく |
|---|---|---|
| 1 | 技術プレビュー(先にメンテナへ) | [プレビュー](#残りの詳細) |
| 2 | 消すだけの回 | 設計図 14 節 |
| 3 | RN-3: Resolve と Lower を経路ごとに分ける(先に設計相談) | [RN-3](#残りの詳細) |
| 4 | 整数の算術: 既定を検査つきにする(切り替えと名前はメンテナへ) | [整数](#残りの詳細) |
| 5 | module の依存の輪をほどく | 設計図 27 節 |
| 6 | 同じ入力から、同じバイトの出力を作る(公開 JSON のバイトを変える前にメンテナへ) | [再現](#残りの詳細) |
| 7 | 小さい WASM(WAT)の出力を `.hako` で作る | [WASM の順](../design/wasm-hako-only-output-roadmap-ssot.md) |
| 8 | `main(args)` の引数を読む形(`args.length()`・`args.get(0)`。追跡している 17 本が、今は全部断られる)、環境変数を読む関数と、ファイルの読み書きを、kernel の組み込みとして EXE で使えるようにする | [カーネル ABI](../../../../reference/abi/ABI_INDEX.md) の、失敗を値で返さない形で作る |
| 9 | SEC-1 と CG-1〜3: 種の読み手と、C へ渡す入口を固める | [SEC-1](#残りの詳細)、[C は接着剤](#残りの詳細) |
| 10 | 種: Stage1 → Stage2 → Stage3 の公開 MIR のバイト一致 | [種](#残りの詳細) |

種の前にやるが、上のどこに入れるかは決まっていない物:

| 印 | やる事 |
|---|---|
| Stage1 の壁 | Stage1 の入口 4 本を EXE まで通す(AB-2〜5、ST-13・18〜21、W-4b・5b、W-rel、CLI-1、PM-2)。[詳しく](#残りの詳細) |
| FL-2 | 整数と小数の算術の規則を実装する。static-v2 の退役と RN-3 の後。[詳しく](#残りの詳細) |
| B0 | payload の無い既知の enum と、網羅の match を通す。`.hako` への移植の前。[詳しく](#残りの詳細) |
| PR-2-U の残り | 公開 MIR JSON を v3 の 1 つにし、形式の選択を消す。[詳しく](#残りの詳細) |
| PT-1 | 種の EXE を別の機械で動かせるように、`llc` の `-mcpu=native` を決まった target にする |
| VR-2b-2 | 局所の handle の別名。Resolve で持ち分と使う区間を扱う回で再開する(記録の表の VR-2b-2) |
| C-1 | `.hako` の MirBuilder の `defs[]` の列挙を、要素ごとの JSON cursor にする |
| DOC-ONR | null・`T?`・`Option<T>`・`Result<T,E>`・void・Fault の、利用者向けの早見表(docs だけ。中の決まりは [option.md](../../../../reference/language/option.md)) |
| KL-2 | 番号を解放する時、`retire_slot_now`(`host_handles/call_lifetime.rs`)が書きの鍵を持ったまま Box を drop する。drop が表に戻る型があると、thread が 1 本でも止まる。表から外して鍵を放した後に drop する(KL-1 で見つけた。再現はまだ無い) |
| CI | PR の CI の赤を直す(Windows の C harness と macOS の build。2026-12-23 の PR でも赤) |

## 種の後

順は、その時に決める。

| 印 | やる事 |
|---|---|
| CG-4・CG-5 | `.hako` の LLVM の書き手を作り、C を小さな接着剤だけにする。先に、kernel の関数の署名の表を 1 枚作る。[詳しく](#残りの詳細) |
| 窓 | `.hako` だけで GUI の窓を開く(目標は [apps/egui-hello](../../../../../apps/egui-hello/README.md))。PX-3 と、プラグインへの文字列の渡し方の後 |
| REPL | `.hako` で REPL を作る。main の無い形は、ここで使う(FM の決定) |
| 表示 | 配列と Map の内容の表示([仕様](../../../../reference/language/function-call-evaluation.md#how-an-array-or-a-map-displays)) |
| ADR-004 | 失敗の書き方(`Result`・`?`・`cleanup`・`catch`)。[詳しく](#残りの詳細) |
| 安全の 3 段目 | parser の fuzz、C の shim の test に ASan・UBSan、kernel の配置・lease・outcome に Miri |
| PX-2〜4 | plugin を広げる・薄くする・ABI を 1 本にする。[詳しく](#残りの詳細) |
| RC-1 | record を公開 MIR から閉じた EXE まで通す(Stage1 の壁の後)。[詳しく](#残りの詳細) |
| DX-1 | 利用者向けのエラー表示(Stage1 の壁の後)。[詳しく](#残りの詳細) |
| 軽い検証 | 今ある `@rune CallableContract(query)` の設計をつなぐ。証明の仕組みは、それまで範囲の外 |
| ME-1 | 段ごとのメモリの山と、同じ文字列の複製を測る(名前の番号化の効き目の見積もり) |
| 名前の番号 | `.hako` のコンパイラに、名前の番号(symbol)の表を入れる |
| DY-1 | selfhost の無注釈の変数で、本当に別の型を入れ直す物を数える(数えだけ)。[詳しく](#残りの詳細) |
| 残りの WASM | 文字列・配列・canvas・binary の出力 |
| `.hako` の道具 | `tools/hako_check` を作り直し、`.hako` を読む Python の道具も移す |
| 文法の比べ | Rust と `.hako` の parser の文法の比べを、EXE で比べる形に戻す(DZ-8a2 で VM の段を外した) |
| CBOR | バイナリの形は、本物の種で大きさ・読む時間・メモリが問題になった時だけ |
| Mac・Windows | 使いたくなった時に、その OS で「公開 MIR → EXE」の道を通す |
| 文字列の写し | `.hako` に残る `_coerce_text_compat` の写しを std へ寄せる(使い手が出た時。TC-2 では診断が変わるので外した) |
| weak | weak の Option を活性にする回で、失効・解放後の不在の証拠を結ぶ。[詳しく](#残りの詳細) |

## メンテナに聞く事

| いつ | 聞く事 |
|---|---|
| O3・O4 の前 | 公開 JSON の操作 `map_install_borrowed_array` は、source から届く形が見つからない。消してよいか |
| E1 | `return` の無い `main` を閉じる時に失う物の一覧 |
| O8 | 欄の持ち方の名前と、C の形の一覧 |
| 値の呼び出し | `local f = 1` の後の `f(2)` が、呼ばれない static method の中では止まらない。言語の決まりにするか(先に設計相談) |
| 演算 | 種類の分からない値どうしの大小と `*` `/` `%` の公開の名前 |
| RV の各回 | 正しい成功を失う入力の一覧と、公開の CLI・ABI(旧い C ABI の 4 引数版など)の削除 |
| 残った形 4 | 公開 JSON に足す綴りの名前 |
| 技術プレビュー | 出してよいか |
| 整数の算術 | 数えた後に、既定を切り替えるか。Fault の番号と、折り返しの演算の名前 |
| 再現 | 公開 JSON のバイトを変えてよいか |
| SEC-1 | 新しい CLI・環境変数が要る時 |
| CG-1・CG-5 | 公開の口(`ny-llvmc --in`、公開 C API)や物理 JSON を閉じる・消す時 |
| PT-1 | 変える target |
| ST-21 | Dynamic の `String.lastIndexOf/1` を足すか(必要になった時だけ。今の exit 70 の実行が変わる) |
| 種 | 印の公開(その都度) |
| 種の後: 表示 | 深さと大きさの上限と、専用の Fault |
| 種の後: ADR-004 | 古い例外の家族(MIR の `Catch`・`Throw` など)を消す範囲 |
| 種の後: DX-1 | エラー表示の形 |
| 種の後: PX-3 | 型付きの C の入口の新しい ABI と、その名前 |

## 残りの詳細

上の行に入らない決定と条件だけを書く。

| 印 | 決定と条件 |
|---|---|
| E | 本文を受けるかは、Resolve が関数ごとに 1 回だけ決める。正常な終わりの一覧は `RootHomeExitKeyV1` の 1 つ。`main` だけ閉じると 173 本、他の本文も閉じるとさらに 221 本を失う(E0 の計測。捨てる式 91、`local x = -1` 42、真偽でない `and`・`or` 16、入れ直し 13 など)。閉じた後の E3: 「記録が無ければ旧い処理」の入口を、入口ごとの回で消す。断りに変わる正しい形の一覧を、先にメンテナへ |
| O7・O8 | 組のままの貸しと受け渡しの後に、欄を、宣言と、種類と中身の組で持つ。値の中身の持ち方は、どちらも先に設計相談 |
| RV | 順と決定は、記録の表の「旧い道を消す順番(RV)」、残りの実測は「P5f」。未対応の機能は、名前付きの拒否でよい。物理 dump だけ成功する入力も守る。FileBox を使う物は、PX-2 の後でもよい。公開フラグの削除・改名はメンテナが決める |
| FM | 決定は、記録の表の「file の top-level の文(FM)」。決まりの持ち主は [repl.md の File Mode](../../../../reference/language/repl.md#file-mode-a-file-holds-declarations-only)。拒否の名前は設計図 23 節の A13 `decl/top-level-statement`(`print`・`if`・`loop` も当てはまると書き足す)。断るのは上流の 1 か所。「まだ適用していない」と書いた文書も、同じ回で直す |
| FP | 決定(2026-12-24、設計相談の後): 注釈の無い仮引数は、宣言から「同期借用の Dynamic」。実引数は、照合と表現の選択にだけ使う。返す時は、借用が有効なうちに呼び先が結果を確保し、呼び手が独立して持つ。順: 宣言から読み位置まで → null・等値・真偽と早い `return` → 全出口が借用の `return x` → 文字の足し算 → 引き算(`a - 1` の契約は既にある)→ method 呼び出し。成功 → 拒否が 0 になったら、宣言だけの file を移す。公開 JSON と EXE は、収める関数の範囲だけ違ってよい |
| OR | 決定(2026-12-24、設計相談 2 回目): 新しい道を横に作らず、失敗したら別の道という試行も入れない。仮引数は tag と payload、一般の結果は所有する carrier。有限性・整数の証明は、値に添える事実。新しい命令・export・公開名は 0。順: OR-1 返却の証拠を 1 つにし、呼び手の local と `print` が同じ証拠を読む / OR-2 入口の再選択を消し、読みを共有 / OR-3 実引数の出所を 1 度で決める / OR-4 全出口が借用の `return x`(4a・4b 計画と現在値の準備、4d 開く) / OR-5 早い `return`・別名・再代入・合流・転送 / OR-6 呼び出しの結果を返す形と、整数の読みの統合 / OR-7 `x + 1`・`x - 1` をつなぎ、整数の上書きを外す(失う EXE 15 本を守る)。形がそろったら、入口の 9 条件を解く(OR-3b の結果で、OR-3 からここへ動かした) / OR-8 `print(x)`。引き算の桁あふれは、今と同じ 64 bit の折り返し |
| SP | 決定(2026-12-25、設計相談): 検査は減らさず、同じ入力の探し直しだけを消す。索引は元の台帳と同じ型の中に置き、重複は 1 度調べて、拒否は今の位置で出す。変換の後の再検査は残す。基点(1 本ずつの測定、dump / EXE の秒): `new` と `print` の 80 組 22.5 / 104.6、型なしの呼び出し 80 行 9.4 / 30.1、`print(1)` 80 行 0.05 / 0.16。`new` の EXE で残る時間の 7 割は C の shim(`hako_physical_block_by_id` の端からの検索など)。seed の前の目標: 80 行の呼び出しは dump 1 秒・EXE 3 秒、`new` 80 組は dump 3 秒・EXE 10 秒。見張りは時間でなく、探した回数を数える |
| 残った形 | 配列の付け替えは P4-1 と RB の調べ(2026-12-24: `local t = ["q"]; a = t` は通る。`a = ["q"]` は、作る場所の名前が初期化の位置にしか無いので断られる。直す所は 6 か所)、loop の中は FX-2 と DT、静的な条件は FC、綴りは PJ-1・P5c-2・P5d の「残り」が元。綴りが要るのは、小数の定数と表示、配列の要素の表示、文字の足し算の結果を local が持つ行。表示の穴の一覧は[仕様の表](../../../../reference/language/function-call-evaluation.md#how-an-array-or-a-map-displays) |
| プレビュー | 今の制限を書く。確かめた例だけを使う言語の案内を 1 本作る。reference の `Status:` の段落を、読める 1〜2 文に直す |
| RN-3 | 局所の束縛 → 呼び出しと引数 → 分岐と loop の終了順、の順に分ける。振る舞いの差は 0。先に、重なる包み(実引数の準備 3 種、compare と mul の 2 群)がどこまで残るかを確かめる。MC-1 の残りの 117 もここで下げる |
| 整数 | 方向は決定済み(2026-12-22): どの build でも、範囲外と 0 の割り算は Fault。`MIN / -1` は範囲外、`MIN % -1` は 0。正と証明できない除数は、compile の拒否から実行時の検査に変える。複合代入は、Normal の時だけ書き戻す。折り返しは、明示の標準の box で書く。先に、折り返しに頼る入力と費用を数えてから、切り替えを決める |
| 再現 | kernel の archive を、build ごとに同じバイトにする。公開 JSON の `source_file` を相対 path にする。「自分で作り直してバイトが一致」を、種と selfhost の合格の線にする |
| SEC-1 | 手元で作った種の JSON も、外の入力として扱う。種の起動側が今ある reader に「plugin 不可」を渡し、plugin の宣言は、設定を読む前に拒否。読み込みの byte と検証の仕事量に上限。保存した JSON だけから、別プロセスで EXE。reader の短い fuzz(別の checkout、1 worker・10 分) |
| C は接着剤: 種の前 | 決定 34。CG-1: 物理 JSON を C へ直に渡す入口を守る。`--backend llvm` は済んだ(CG-1a)。CG-2: C にだけある検査(Map から借りた配列の失効、PHI の完全な型、Birth の途中の失敗の逆順、block をまたぐ借り)を、不正な MIR の試しと一緒に段 5 に置く。CG-3: 比べるための `.ll`・実行結果・Fault の位置を保存する |
| C は接着剤: 種の後 | CG-4: `.hako` の LLVM の書き手を作る(整数 → 分岐と PHI → 呼び出しと Fault → 文字列・配列・Map → 箱)。試しは族ごと、切り替えは 1 度に。15〜23 回の見積もりで、整数の族の後に見積もり直す。Rust 版の書き手は作らない。CG-5: C の旧い書き手・検査・物理 JSON を消す(先にメンテナへ) |
| 種 | plugin なし。`.json.zst` の Release と manifest を作り、Rust の frontend を印で固める |
| Stage1 の壁: 配列 | AB-2〜5 は、返す → 貸して書く → `func_scanner.hako:626` の Text → 実物の helper と 4 入口、の順に 1 回ずつ EXE で確かめる。A〜F は承認済み、G・H は本物の Dynamic Add が出た時だけ。W-5b(配列を返す関数の要素の証明)も `:626` |
| Stage1 の壁: `using_collector_box.hako` | ST-18: 分岐の両腕で逆の取得順(`:62`・`:98`)を、1 つの Bool の Phi で選ぶ(正本は Resolve の `HomesV1`)→ ST-19: 同じ規則を loop と `out` で → ST-20: `:81–89` の `idx + 1`。最後に `:129` を見直す。待っていた RN-1 は閉じた |
| Stage1 の壁: ほか | ST-13: 解決済みの `env.get` の結果を引数へ貸す(`Unknown` の救済はしない)。CLI-1: 欠けた env の null を、`stage1_cli_env.hako` の clean の先頭で空にする。W-4b: Dynamic Add の実引数(`i2s(pos + 1)`)。W-4a の一時 carrier の借用を使う。W-rel: `release_source.hako:12` の、`else` で `break` する loop。どれも、先頭に来た時にやる |
| Stage1 の壁: 公開 MIR | PM-2: Stage1 が使う操作を、公開 MIR に 1 組ずつ足す(残りは Map・入出力など) |
| FL-2 | 整数どうしは今のまま(`7 / 2 = 3`、`-7 % 2 = -1`)。片方が小数なら `+ - * / %` は小数。0.0 割りは IEEE、`%` は fmod 型。整数と小数の大小は丸めずに比べる。型の規則の持ち主は `dynamic_operator_contract/issuer.rs` の 1 つ(`operator_law_v1`)。定数・変換・算術・比較を EXE まで一緒に通して、FL-1 の拒否を外す |
| B0 | 承認済み(2026-12-17)。最初の利用者(種類で分ける本体)を選んでから、3〜5 回の見込み。番号の比較と分岐へ下ろし、種に新しい命令は足さない。`enum_match_demand.rs` に成功形を足さず、置き換えた旧判定は同じ回で外す。payload 付きは種の後 |
| PR-2-U の残り | 決定は、記録の表の「PR-2-U」と「SEED-V3」。plugin の root と内部の読み手は、まだ v2。Generic の往復は 237/312(PR-2-U6)。v2 の読みと、保存した 45 本は残す |
| ADR-004 | 順: 型付きの `Result` と `?` → 単独の `cleanup` → 後ろに付ける `catch`・`cleanup`(初版は、式と `Result` を返す method だけ。新しい語は 0)→ Stage1 の失敗の値(`return null`・`.status()`・`[freeze:contract]`)を、呼び出しごとに移す。最初の確かめは BoxTorrent mini の確保の失敗(`""` を返し、`store.put` の結果を見ない): 途中の登録の片付け、成功時の引き渡し、cleanup 中の Fault でも元の失敗を保つ事を書けるか |
| PX-2 | **PX-3 の ③(整数だけの型付きの入口)の後にする**(2026-12-31、外の査読 2 つ)。引数と結果を広げる: 文字列を貸す(ptr と len)→ 決まった長さの結果 → 所有の文字列・bytes(token と解放関数)→ handle。「短ければもう一度呼ぶ」は使わない。`CounterBox.inc` の E_SHORT と、`FileBox.read` の型の食い違いも直す。広げる相手は、Text → FileBox → Map・Array → python の parser |
| PX-3 | 正本は [plugin-abi.md](../../../../reference/plugin-abi/plugin-abi.md) の A。① `birth → inc/get の反復 → fini` を測る ② 宣言の照合を prepare に集める(TLV は直さない)。箱の無い method だけの提供元も照合する ③ 型付きの C の入口を `.so` で ④ 条件を証明できる Box だけ、全体のロックを外す ⑤ 同じ入口を静的リンク・LTO。MIR は `PluginInvoke` 1 種類のまま |
| PX-4 | 型付きの C の入口だけにする。名前は `hako_<提供元>_<Box>_v<版>_<method>`(承認済み)。header と包みは、型付きの宣言から作る。使う plugin を移す → 使わない plugin を消す → TypeBox の TLV の道と、古い呼び出し口を消す |
| RC-1 | 意味は [ADR-003](../../../adr/adr-003-counted-box-default.md)。欄は、数 → Bool・enum・入れ子 → `String` の順。最初の 3 歩: 宣言だけの record で `equals`・`toString` が作られて止まる所を直す → 構築・`with`・読み → 等値 |
| DX-1 | 内部の拒否名と Fault reason は残す。別の層で「どの行の、どの引数が、何の型を要るのに、何を渡したか」を見せる |
| DY-1 | Dynamic でないと書きにくい処理と、Dynamic のためのコンパイラの複雑さも、分けて数える |
| weak | 不在は言語の決まり([failure-outcome-relations.md](../../../../reference/language/failure-outcome-relations.md))だが、製品の道に実装の証拠が無い。DZ-8a3 で外した site は `runtime_backend.weak.weak_upgrade.dead_freed_absence` |

## 文書

| # | やる事 | 状態 |
|---|---|---|
| D-2 | 入口(`DOCS_LAYOUT.md`、設計の README、`15-Workstream-Map.md`、`RULES.md` の 0〜3 節)を、今の進路に合わせて短くする | 次 |
| D-3 | 中身の無い札 155 本、`design/archive/` 46 本、元の場所の札 40 本を消す(入口の link と台帳を同じ commit で) | D-2 の後 |
| D-4 | `phases/`(5,426 本)と `design/fixtures/`。`tools/checks` の約 500 file が path を見ているので、script と同じ塊で | 後 |
