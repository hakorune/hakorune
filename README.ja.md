# 🐱 Hakorune

**小さい構文、強い境界。**

Hakorune は、超真面目に作っている趣味の実験的なプログラミング言語とコンパイラです。目標は自己ホスト、つまり Hakorune で書いたコンパイラが自分自身をコンパイルできる状態です。

構文は小さく保ちます。所有・共有・待ち・失敗・低レイヤの操作は、黙って起きるのではなく、必ず明示された境界を越えて行います。

*[🇺🇸 English](README.md)*

> 名前について：バイナリは `hakorune` です。script や文書では、build した場所（たとえば `target/quick/hakorune`）か `$HAKO_BIN` で呼びます。古い `nyash` バイナリと `$NYASH_BIN` は、互換用の別名として残っています。設定は `hako.toml` を優先し、`nyash.toml` も互換のために読みます。

> **状態：公開前の開発中です。** コンパイラはネイティブの実行ファイルを作れますが、今は言語のごく一部だけです。
> 言語リファレンスには、予定の機能も書かれています。試す前に[今の状態](#今の状態)を読んでください。

---

## 今の状態

*2026 年 12 月時点です。*

- **コンパイルの道は 1 本です。** ソース → 解決 → MIR → 検査 → LLVM → Hakorune の runtime とリンクした、閉じたネイティブ実行ファイル、の順に進みます。
  - このコンパイラは Rust で書いた、立ち上げ用のコンパイラです。
  - 古い Rust VM・PyVM・インタプリタ・Cranelift・JIT の道は引退しました。
- **公開 MIR JSON：** `--emit-mir-json` は、コンパイラの MIR を版つきの JSON 文書として書き出します。`--mir-json-file` は、保存した JSON から実行ファイルを作ります。
  - この形式が、自己ホストの「種（seed）」になる予定です。
- **今コンパイルできるもの：**
  - 整数、文字列とその基本のメソッド
  - `if`・`loop`・表示
  - ローカルの配列
  - `Main` の箱を書かない、上から順に実行するスクリプトのファイル（今は通りますが、後で断るようになります。[実行](#実行)を見てください）
- **まだコンパイルできないもの：** リファレンスにある多くの書き方は、まだ断られます。たとえば、欄を持つユーザーの箱、record、再帰するメソッド、並行処理です。
  - 断る時は、名前のついた診断を出します。推測で通すことはしません。
  - 断られている物は、開発の記録で 1 つずつ追っています。
- **次の段階：**
  1. 残りのプログラムを新しい lifecycle の道へ移し、古い static の道を引退させます。
  2. 種の形式を固めます。
  3. Hakorune で書いたコンパイラを立ち上げ、自分自身を作り直しても同じ結果になる事を確かめます。
- **WebAssembly** は、保守していない実験です。

---

## ビルド

必要なもの：
- Linux x86-64
- Rust（版は `rust-toolchain.toml` で固定しています）
- `clang` と `lld`
- LLVM 18（`llc`）

コンパイラ、ネイティブの道具、runtime を、1 つのディレクトリ（`target/quick`）に作ります。

```bash
git clone https://github.com/hakorune/hakorune.git
cd hakorune

cargo build --profile quick --bin hakorune
cargo build --profile quick -p nyash-llvm-compiler      # ny-llvmc
cargo build --profile quick -p nyash_kernel             # runtime
cargo build --profile quick -p nyash_lifecycle_kernel   # runtime
bash tools/build_hako_llvmc_ffi.sh --out-dir target/quick
```

コンパイラは、runtime・`ny-llvmc`・FFI のライブラリを、**実行中の `hakorune` と同じディレクトリ**から探します。`PATH`・作業ディレクトリ・プロジェクトのルートは探しません。
- 別のディレクトリの runtime を使う時は、`--emit-exe-nyrt DIR` を渡します。
- 別の道具を使う時は、`NYASH_NY_LLVM_COMPILER` と `HAKO_AOT_FFI_LIB` を設定します。

## 実行

```hako
// hello.hako
static box Main {
    main() {
        print("Hello, Hakorune!")
        return 0
    }
}
```

```bash
target/quick/hakorune --backend mir --emit-exe hello hello.hako
./hello
# Hello, Hakorune!
# Result: 0
```

`hako.toml` が無い時、コンパイラは stderr に「plugin は無効」という警告を出します。plugin を使わないプログラムでは、これで正常です。

ループと文字列のメソッド：

```hako
static box Main {
    main() {
        local total = 0
        local i = 1
        loop(i <= 10) {
            total = total + i
            i = i + 1
        }
        print("sum = " + total)          // sum = 55

        local s = "Hakorune"
        print(s.length())                // 8
        print(s.substring(0, 4))         // Hako
        return 0
    }
}
```

ファイルに書けるのは宣言だけなので、プログラムの文は `Main` の中に書きます。この[ファイルの決まり](docs/reference/language/repl.md#file-mode-a-file-holds-declarations-only)は決定済みですが、コンパイラはまだ適用していません。今は、ファイルの一番外側に書いた文も通ります。

公開 MIR JSON を通す場合：

```bash
target/quick/hakorune --emit-mir-json hello.json hello.hako
target/quick/hakorune --mir-json-file hello.json --emit-exe hello
```

---

## 言語の設計

Hakorune は、越える所すべてに名前のついた境界を置きます。この表は設計です。今コンパイルできるものは[今の状態](#今の状態)を見てください。

| 書き方 | 境界 |
|---|---|
| `record` | 身元を持たない値 |
| `box` | 身元・ふるまい・寿命 |
| `sync box` | 順番に触る共有の状態 |
| `co`・`nowait`・`await`・`Channel<T>` | タスクと所有の受け渡し（実験中） |
| `Result<T,E>`・後置の `catch` / `cleanup` | 失敗 |
| `brand`・capability の道 | 意味と低レイヤの権限 |

古い文書は「Everything is Box」と書いていました。今の設計はもっと広く、箱は大事な境界の 1 つですが、唯一の境界ではありません。

## 文書

- 言語リファレンス：[`docs/reference/language/README.md`](docs/reference/language/README.md)
  - その中の[機能の状態の索引](docs/reference/language/status-index.md)は、「parser が受ける」と「コンパイルして実行できる」を分けて書いています。
- 今の開発の状態：[`docs/development/current/main/CURRENT_STATE.toml`](docs/development/current/main/CURRENT_STATE.toml)
- コンパイラの設計図（MirBuilder blueprint）：[`docs/development/current/main/design/mirbuilder-blueprint.md`](docs/development/current/main/design/mirbuilder-blueprint.md)
- 開発の決まり：[`docs/development/RULES.md`](docs/development/RULES.md)
- 検査 script の索引：[`docs/tools/check-scripts-index.md`](docs/tools/check-scripts-index.md)

---

## 歴史

| 時期 | 出来事 |
|---|---|
| 2025 年 8 月 | **Nyash** として始まり、20 日後に最初のネイティブ実行ファイルを作りました。 |
| 2025 年 9 月 | plugin の ABI の仕事。「Everything is Box」の時代です。 |
| 2026 年 2 月 | **Hakorune** として最初に公開しました（`nyash` のバイナリは別名として残っています）。 |
| 2026 年 | 閉じたネイティブ実行ファイルへのコンパイルの道 1 本に作り直し、VM とインタプリタの道を引退させました。 |

詳しい経緯は、git の履歴と [`CHANGELOG.md`](CHANGELOG.md) にあります。

## 参加

issue と pull request を歓迎します。先に [`docs/development/RULES.md`](docs/development/RULES.md) を読んでください。

## ライセンス

[MIT](LICENSE) © charmpic

AI の協力者（Claude・ChatGPT・Codex）と一緒に開発しています。
