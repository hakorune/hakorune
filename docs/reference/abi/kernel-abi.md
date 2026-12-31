# カーネル ABI(Kernel ABI。作った EXE と kernel の境目の正本)

Status: SSOT
Scope: 作った EXE が、runtime(`crates/nyash_kernel`、できる物は `libnyash_kernel.a`)の関数を呼ぶ時の、C の形。C のプログラムにとっての libc に当たる。関数ごとの細かい約束は [kernel-abi-functions.md](kernel-abi-functions.md)。プラグインとの境目は [プラグイン ABI](../plugin-abi/plugin-abi.md) で、別の物。

## 呼び名(2026-12-31、メンテナ決定)

| 呼び名 | 指す物 |
|---|---|
| **カーネル ABI**(`Kernel ABI`) | この文書 |
| [プラグイン ABI](../plugin-abi/plugin-abi.md) | Hakorune とプラグインの境目 |
| compiler への入口 | Rust が C の backend へ物理 program を渡す `hako_llvmc_*`。EXE には入らないので、ABI には数えない([約束](kernel-abi-functions.md#compiler-transport-boundary-separate-from-the-kernel-and-plugin-abis)) |

前の文書の `Core C ABI`・`NyRT C ABI`・`host surface` は、カーネル ABI の事。古い設計の記録では、そのまま読み替える。境目は、カーネル ABI とプラグイン ABI の 2 つだけ。3 つ目を増やさない。

## 持ち場

- kernel が持つのは、値の入れ物・確保と解放・検査つきの演算・Fault の記録・出力。
- **言語の決まりは、呼ぶ前に compiler が決める。** 持ち分を誰が持つか、いつ片付けるか、失敗した時にどこへ進むか、どの method を呼ぶかを、kernel や C に決めさせない(設計図の決定 34)。
- プラグインの method の意味や、名前での探し直しは入れない。
- EXE は `main` から始まり、kernel の入口(`crates/nyash_kernel/src/entry.rs`)が、作ったコードの `ny_main` を呼ぶ。kernel を立ち上げる関数や、MIR を読ませる関数は無い。

## 関数の形

```c
/* 失敗しうる関数: frame, site, 借りる入力, out の順 */
uint32_t nyash.string.checked_add_v1(void *frame, uint64_t site,
    const NyrtStringOperandV1 *lhs, const NyrtStringOperandV1 *rhs,
    NyrtOwnedStringV1 *out);

/* 失敗しない読み: frame と site が無い。返るのは 0 か 2 だけ */
uint32_t nyash.string.compare_text_v1(uint32_t op,
    const NyrtStringOperandV1 *lhs, const NyrtStringOperandV1 *rhs, int64_t *out);
```

| 返り値 | 意味 | 呼んだ側 |
|---|---|---|
| 0 `Normal` | 成功。`out` を必ず書いた | 正常の道へ |
| 1 `Fault` | プログラムの失敗。`frame` に理由と場所を書いた。`out` は触っていない | Fault の道へ。それまでに得た物を片付ける |
| 2 `InvalidContract` | compiler か kernel の壊れ。元のプログラムの失敗ではない | 続けない |

1. **失敗を値で返さない。** `0`・`-1`・`null` を失敗の印にしない。無い事が正しい答えの時は、値と混ざらない形(tag か別の `out`)で返す。
2. 箱の関数の一部は、frame と site の間に `profile`(箱の置き方の番号)が入る。この形を、ほかの家族へ広げない。
3. **引数は借りるだけ。** kernel が持ち続けたい時は、kernel が自分の持ち分を取る。
4. **持ち分は `out` でだけ渡す。** 渡した持ち分には End の関数が 1 つ決まっていて、呼んだ側が、ちょうど 1 回呼ぶ。
5. **`site` は、元の program の場所の番号。** kernel は、中身を読まずに frame へ写す。
6. **文字列は UTF-8 の pointer と長さ。** 途中の NUL は、ふつうの文字。NUL で終わる `char *` を、新しい関数に使わない。
7. **Bool は 0 か 1 だけ。** Float は `double` か IEEE の bits。null は tag で分け、整数の 0 で表さない。
8. 種類の分からない値は、tag と payload の 2 つ組。tag の番号は `spec/runtime/fault_abi_v1.toml` の `[dynamic_tags]`。

## 持ち分と、End の関数

| 渡される物 | 形 | End |
|---|---|---|
| 文字列 | `{handle, token}` | `nyash.string.checked_end_v1` |
| 種類の分からない値 | token 1 つ | `nyash.dynamic.checked_end_v1` |
| 配列 | handle と、要素の種類ごとの descriptor | `nyash.array.checked_{empty,text,carrier,owned}_end_v1` |
| Map | storage と handle | `nyash.map.checked_end_v1` |
| 箱(持ち主が 1 つと分かる時) | handle | `nyash.object.home_release_*_v1` |
| 箱(共有) | handle と descriptor | `nyash.shared.checked_release_v1` |

呼んだ側の stack に置く入れ物(Fault の frame、Map の storage・key、読んだ結果の outcome)は、`*_init_v1` で始め、`*_dispose_v1` で終える。outcome に入った持ち分は、先に `*_outcome_end_v1` で終える。中の field は、作ったコードから触らない。

## 番号と大きさの正本

| 物 | 正本 | 確かめ方 |
|---|---|---|
| 返り値・Fault の理由・tag・文字列の operand の番号 | [`spec/runtime/fault_abi_v1.toml`](../../../spec/runtime/fault_abi_v1.toml)(Rust と C の定数は生成) | `tools/checks/fault_abi_guard.py` |
| frame と入れ物の大きさ・並び・target | archive の section `.nyash.runtime_abi.v1`(236 byte、`NYRTABI2`)。Rust の型から作る | link の前に、compiler が読んで照らす |
| 関数の本体と署名 | `crates/nyash_kernel/src/exports/` | 名前は link、振る舞いは試験。**署名を静かに照らす検査は、まだ無い** |
| C の宣言 | `include/nyrt_fault_v1.h`・`nyrt_dynamic_invocation_v1.h` ほか | C の試験 |

## 関数を 1 つ足す時

先に「今ある関数で足りない理由」と名前を示し、メンテナの OK を取る(公開の名前なので)。足す所は 4 つで、同じ commit で直す。

1. Rust の本体: `crates/nyash_kernel/src/exports/`
2. C の宣言: `include/nyrt_*.h`
3. LLVM の `declare` の文字: `lang/c-abi/shims/published_mir/`
4. LLVM の `call` の文字: 同じ所

- 名前は `nyash.<家族>.<動詞>_v1`。失敗しうる物には `checked_` を付ける。形を変える時は `_v2` を足し、`_v1` の意味は変えない。
- 正常・失敗・壊れた入力の 3 つを、kernel の試験に書く。
- 意味の決まりを C に足さない。C は、決まった呼び出しを文字にするだけ。

## 古い形(新しく使わない)

archive には、前の世代の関数がまだ約 230 ある。今の道(lifecycle V4)が使うのは、およそ 110。

| 古い形 | 問題 | 片付け |
|---|---|---|
| 名前の終わりが `_h`・`_hi`・`_hii` など | 失敗を 0 や -1 で返す | 呼ぶ人が 0 になったら消す(CG-4・CG-5) |
| `hako.*`・`nyash_*`・`env.*` の別名 | 同じ仕事に名前が 2 つ | 同じ |
| `nyash.array.slot_load_hi` | 範囲外を 0 で返す。**今の道にも残り、field の配列の `me.f.get(範囲外)` が `null` でなく `0` になる** | 配列の回(O3・O4)で直す |

`hako_mem_*`・`hako_osvm_*`・`hako_tls_*`・`hako_atomic_*` は、`.hako` で書くメモリの仕組みのための小さな入口で、使う条件は [substrate-capabilities.md](../runtime/substrate-capabilities.md) が持つ。

## これから

1. 種(seed)の前: 環境変数を読む関数と、ファイルの読み書きを足す。上の「失敗しうる関数」の形で作り、失敗を 0 で隠さない。
2. `.hako` の LLVM の書き手が呼び出しを書き始める前: 署名の表を 1 枚作り、Rust・header・`declare` の文字がそれと同じかを照らす。
3. 書き手を切り替えた後(CG-4・CG-5): 古い形と別名を消す。消す名前の一覧を、先にメンテナへ見せる。
