# プラグイン ABI(Plugin ABI。プラグインとの境目の正本)

Status: A は採用した目標(2026-12-31、ユーザー決定)で、まだ動いていない。B は今動いている形で、A へ移した後に消す。
Scope: `.hako` から、外部のプラグインが持つ箱の method と static method を呼ぶ時の、C の形。寿命の決まりは [ADR-007](../../development/adr/adr-007-plugin-calls-follow-the-ordinary-lifecycle.md)、言語の決まりは [lifecycle.md](../language/lifecycle.md) と [ownership.md](../language/ownership.md) が正本。kernel と EXE の境目は [カーネル ABI](../abi/kernel-abi.md) で、別の物。

プラグインの作り方の入口は [plugin-system/README.md](../plugin-system/README.md)。

## 呼び名(2026-12-31、ユーザー決定)

| 呼び名 | 指す物 |
|---|---|
| **プラグイン ABI**(`Plugin ABI`) | Hakorune とプラグインの境目。この文書の A |
| [カーネル ABI](../abi/kernel-abi.md) | 作った EXE と kernel の境目。別の物 |
| **旧 TypeBox 形式** | 今動いている形。この文書の B。前の文書と code の `TypeBox ABI v2`・`Nyash ABI v2`・`TLV` はこれ |

`BID-FFI`・`NYASH_ABI_MIN_CORE`・`hako_abi_v1`・`TypedFast`・`ring2 provider` は、前の案や説明の名前。もう使わない。

---

# A. 目標の形

**宣言を 1 つ書くと、method ごとに、型の付いた C の関数が 1 本できる。共通の呼び出し口は無い。**

```c
/* 宣言から作る header の例。版 v1 は、この型付きの契約の版 */
typedef struct hako_demo_CounterBox_v1 hako_demo_CounterBox_v1;

int32_t hako_demo_CounterBox_v1_birth(hako_demo_CounterBox_v1 **out);
int32_t hako_demo_CounterBox_v1_inc(hako_demo_CounterBox_v1 *self, int64_t *out);
int32_t hako_demo_CounterBox_v1_fini(hako_demo_CounterBox_v1 *self);

/* 箱の無い static method。self が無いだけで、同じ形 */
int32_t hako_demo_IntOps_v1_max(int64_t a, int64_t b, int64_t *out);
```

形は 1 つ: `int32_t f([self,] 引数を宣言の順に [, out])`。`[ ]` は、要る時だけ付く。名前は `hako_<提供元>_<Box>_v<版>_<method>`(承認済み)。具体的な署名は、作る前に承認を取る。

## 決まり

1. **0 が成功、0 以外は Fault。** 成功した時だけ `out` を必ず書く。失敗した時、呼ぶ側は `out` を読まない。
2. **1 度の評価で、本体は 1 度だけ走る。** 「置き場が足りないので、もう 1 度呼んで」は無い。失敗した後に、別の実装や別の道でやり直さない。
3. **入力は借り物。** 呼び出しの間だけ使える。残すなら写す。同じ箱が 2 つの引数に来てもよい。
4. **プラグインの pointer を見せない。** `.hako` の値にも、欄にも、公開 MIR にも出さない。host の箱が、見えない所に 1 つだけ持つ。
5. **持ち分を数えるのは host だけ。** プラグインは、自分が開いた資源だけを片付ける。箱を浅く `copy` すると同じ資源を 2 度片付けるので、プラグインの箱の `copy` は、複製の契約ができるまで断る。
6. panic や例外を、境目の外へ出さない。相手が確保した memory を、自分の allocator で解放しない。

## 照合は、使う前に 1 度だけ

- 型・所有・効果・失敗の正本は、型付きの宣言 1 つ。C の header と、呼ぶ側の情報は、そこから作る。番号を手で書く表は持たない。
- 提供元・版・署名・要る入口・中身の SHA-256 を、本体を動かす前に全部調べる。1 つでも違えば全体を断る。箱の無い method だけのプラグインも、同じように調べる。
- 開いたプラグインは、process が終わるまで閉じない。途中の差し替えはしない。
- 型とハッシュが合う事は、**信用してよい事の証明ではない。** プラグインは同じ process の中で動く。

## 呼ぶ度に残る仕事

箱の method は「箱が生きている事の保証・関数を 1 回呼ぶ・status を見る」。static method は後ろの 2 つだけ。`instance_id`・TLV・表引き・名前の照合・全体の lock は、ここから無くす。今の全体の lock は、最後の解放と新しい借用がぶつかるのも防いでいるので、同じ保証ができてから外す。

## 静的な組み込みとインライン化

| 配り方 | 呼び出しは消えるか |
|---|---|
| `.so` を開く | 消えない。関数 pointer で 1 回呼ぶ |
| 静的に link するだけ | 消えない。直に 1 回呼ぶ |
| LLVM の bitcode も渡し、合わせてから最適化 | 消えうる。LLVM の系列・target・data layout を合わせる |
| 本体も `.hako` で書く | 消えうる。この ABI も要らない |

- C だけの小さい実験(2026-12-31、clang 18 `-O1`、1 回あたりの命令数。loop を含み、持ち分の数えは含まない): 箱なしは 16・16・7、箱ありは 18・18・8(上の 3 つの順)。
- **インライン化は最適化の結果で、ABI の約束ではない。** LLVM の版、bitcode を配る事、命令数も約束しない。
- 静的に組み込んでも、プラグインはプラグインのまま。特別な権限は増えない。
- 小さくて何度も呼ぶ物は `.hako` で書く。プラグインにするのは、外の世界(窓・通信・ほかの言語の library)に触る所。

## まだ決めない事

- 文字列・bytes・配列の C での形、長さの上限、長さの変わる結果の受け取り方(始める前に、外の査読を 2 つ受ける)。
- 片付けの入口を `fini` 1 本にするか、`fini`(後始末)と `destroy`(memory の解放)の 2 本にするか。
- 別の thread、プラグインから Hakorune を呼び返す形、箱を持ち続ける形。
- 照合の情報を、プラグインの中にどう置くか。

## 順

種 → `.hako` の LLVM の書き手 → 整数だけの `CounterBox` と static method を、端から端まで(`.so`)→ 文字列 → 窓(`apps/egui-hello`)→ 使っているプラグインを移す → B を消す。公開の header・export・CLI を消す時は、その都度メンテナの許可を取る。

---

# B. 旧 TypeBox 形式(今動いている形。A へ移した後に消す)

新しい機能を、この形に足さない。header は [`include/nyash_abi.h`](../../../include/nyash_abi.h)。

- プラグインは、箱ごとに `nyash_typebox_<Box>` を 1 つ公開する。中の `invoke_id(instance_id, method_id, args, args_len, out, out_len)` が、全部の method を受ける。library 全体の初期化 `nyash_plugin_init` は、あれば 1 度呼ばれる。
- `birth` は `method_id = 0`・`instance_id = 0`。結果は TLV でなく、生の 4 byte(little endian)の `instance_id`。`fini` は `method_id = 4294967295`。
- ほかの引数と結果は TLV。先頭に `u16` の版(1)と `u16` の個数、その後に `[tag: u8, 0: u8, 長さ: u16, 中身]` を並べる。

| tag | 中身 | tag | 中身 |
|---:|---|---:|---|
| 1 | bool(1 byte) | 6 | UTF-8 の文字列 |
| 2 | i32 | 7 | bytes |
| 3 | i64 | 8 | プラグインの箱(`type_id: u32`・`instance_id: u32`) |
| 4 | f32 | 9 | header では host の handle(u64)。プラグインによっては「結果なし」に使う |
| 5 | f64 | | |

| 戻り値 | 意味 | 戻り値 | 意味 |
|---:|---|---:|---|
| 0 | 成功 | -4 | 引数が違う |
| -1 | 置き場が足りない | -5 | プラグインの中の失敗 |
| -2 | 型が違う | -8 | handle が違う |
| -3 | 知らない method | | |

閉じた EXE からは [`nyrt_plugin_invoke_checked_v1`](../../../include/nyrt_plugin_invoke_checked_v1.h) を通る。呼べる普通の method は、引数なしで、結果は `i64` だけ。

## B の分かっている傷(直さずに、A で無くす)

- 長さが 16 bit なので、文字列と bytes は 65,535 byte まで。共通の書き手は、超えた分を黙って切る。
- `resolve` は、知らない名前にも `birth` にも 0 を返せる。
- method の番号と型を、設定とプラグインの code の両方に手で書く。`CounterBox` は宣言が `i64`、実物は `i32` を書き、host がそれに合わせて読む。
- 仕事をした後で -1 を返せるので、呼び直すと 2 度動く。閉じた EXE の道は呼び直さない。
- `birth` を持たないプラグインを調べる口が無い。
- 前の世代の入口 `nyash_plugin_invoke(type_id, method_id, instance_id, …)` を、診断の道具 `plugin-tester` がまだ探す。
