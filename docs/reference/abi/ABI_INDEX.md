# ABI の案内

外との境目は 2 つだけ。3 つ目を増やさない。

| 境目 | 正本 | header |
|---|---|---|
| 作った EXE と kernel の間(**カーネル ABI**) | [カーネル ABI](kernel-abi.md)、[関数ごとの約束](kernel-abi-functions.md) | `include/nyrt_*.h` |
| Hakorune とプラグインの間(**プラグイン ABI**) | [プラグイン ABI](../plugin-abi/plugin-abi.md)(A が目標、B が今動いている旧 TypeBox 形式) | `include/nyash_abi.h`(B の間だけ) |

変える時は、上の正本を先に直してから、code を直す。移す間の橋渡しが要る時は、この 2 つから作る薄い物だけにする。

メモリの割り当てを差し替える実験の関数表([provider-abi-v1-ssot.md](../../development/current/main/design/provider-abi-v1-ssot.md))は、箱の method とは別の物。
