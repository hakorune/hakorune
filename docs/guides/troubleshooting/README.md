# Troubleshooting Guides

このディレクトリには、Hakorune を使うときに遭遇しがちなトラブルと、その対処方法をまとめたガイドを置いているよ。

## 現在のガイド

- `stage3-local-keyword-guide.md`  
  - 履歴。`local` に環境変数は、もう要らない。
- `using-resolution.md`  
  - 大部分は履歴。モジュール未解決の時の `NYASH_DEBUG_USING=1` は今も使える。

## 今よく出る拒否

- `[decl/local-initializer-required]`: `local x` には初期値が要る。`local x = null` のように書く。
- `unknown backend; use mir or llvm`: `--backend vm` は退役した。`--backend mir --emit-exe OUT FILE` を使う。
- `Use an explicit EXE/AOT emit route`: 直接実行は無い。`--emit-exe` を付ける。
- `[WARN] [plugin/init] plugins disabled`: `hako.toml` が無い時の警告。plugin を使わないなら問題ない。

ほかの名前付きの拒否は、多くが「まだコンパイルできない」という意味。[機能の状態](../../reference/language/status-index.md)を見る。

## 置き場所のルール（提案）

- 開発者やユーザーが「実際にハマった時にすぐ読みたい」内容は、`docs/development/` ではなくここ（`guides/troubleshooting/`）に置く。
- フェーズ固有の一時メモは `docs/development/issues/` に置き、広く役立つノウハウになったらこちらに昇格させる、という二段構えにする。
