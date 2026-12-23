# Keleut

Keleut は、静的型付けの関数型プログラミング言語です。
型推論、行多相のレコードと構造的ヴァリアント、型クラス、代数的エフェクトとハンドラ、リージョンで範囲を区切った可変状態を備えています。
関数が起こしうるエフェクトは型に現れ、処理系が検査します。

このリポジトリには、言語仕様と 2 つの処理系があります。

- Diktor(`diktor/`、git のサブモジュール): OCaml で書いた参照インタプリタです。
- RustKeleut(`rustkeleut/`): Rust で書いた主な実装です。インタプリタ、LLVM の JIT、WasmGC の 3 つのバックエンドを持ちます。

## ビルド

Diktor のビルドには、OCaml 5.2 以降の opam スイッチを使います。

```sh
git submodule update --init --recursive
cd diktor
opam install dune menhir sedlex
dune build
```

続けて、RustKeleut をビルドします。Rust 1.98 以降と LLVM 22 を使います。
ビルドできるのは、x86_64 のターゲットだけです。
ランタイムの C のコードをコンパイルするので、`clang`、`llvm-ar`、`wasm-ld` も要ります。
コマンドの名前は、環境変数 `KELEUT_CLANG`、`KELEUT_AR`、`KELEUT_WASM_LD` で替えられます。
LLVM 22 の共有ライブラリと `llvm-config` がないときは `--no-default-features` を付けると、JIT を除いてビルドします。
このときも、上の 3 つのコマンドは要ります。
WasmGC バックエンドの実行には、Node 26.9.0 以降が要ります。

```sh
cd ../rustkeleut
cargo build --release
```

## 例

次のプログラムは、リストの正の数だけを足します。
関数 `sum_positive` は、`run` の中の可変状態に合計を置き、正でない数を見つけるとエフェクト `Skip` の操作で呼び出し元に知らせます。
可変状態は `run` の外に出ないので、関数の型に現れるエフェクトは `Skip` だけです。
呼び出し元のハンドラは、数を表示してから、中断した計算を `resume` で再開します。

```keleut
effect Skip = { skipped: (Int32) => Unit }

// 正の数だけを足し、ほかの数は Skip の操作で呼び出し元に知らせる
let sum_positive(xs: List[Int32]): Int32 @ Skip = run h {
  let total = Ref.new(0)
  let rec loop(ys) = ys match {
    case Nil => ()
    case Cons(x, rest) => {
      if x > 0 then Ref.set(total, Ref.get(total) + x) else perform Skip.skipped(x)
      loop(rest)
    }
  }
  loop(xs)
  Ref.get(total)
}

let numbers = Cons(3, Cons(-1, Cons(4, Nil)))

// 知らせを受けたら表示し、resume() で中断した計算を続ける
let total = sum_positive(numbers) handle {
  case Skip.skipped(n) => {
    echoln("skipped " + show(n))
    resume()
  }
}

echoln("total " + show(total))
```

このプログラムを `skip.kel` に保存し、リポジトリの直下で次のどちらかを実行します。

```sh
rustkeleut/target/release/keleut run skip.kel
diktor/_build/install/default/bin/diktor skip.kel
```

どちらも次の 2 行を出力します。

```text
skipped -1
total 7
```

## 仕様と文書

- `doc/LangSpec.md`: 言語仕様です。処理系が実装している構文、型規則、評価規則、標準環境を定めます。
- `doc/sample.kel`: 言語設計の原典です。注釈付きのプログラムで設計を示し、まだ実装していない機能も含みます。
- `doc/IRSpec.md`: 2 つの処理系が共有する中間言語 KIR の仕様です。
- `doc/log/`: 設計の判断と作業の記録です。
- `AGENTS.md`: 開発の手引きです。ビルド、試験、コミットの決まりをまとめています。

`doc/sample.kel` は、まだ実装していない `Instant` などの型を使うので、単独では型検査がエラーで止まります。
足りない宣言を補うスタブと一緒に渡すと、型検査に通ります。

```sh
diktor/_build/install/default/bin/diktor --type-check diktor/test/sample/stubs.kel doc/sample.kel
```
