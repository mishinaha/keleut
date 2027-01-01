# kir-fixtures

KIR の各バージョンのフィクスチャである(IRSpec 14 節)。
マイナーバージョンごとにディレクトリを 1 つ置き、そのバージョンのライタが書き出した正しいプログラムを入れる。
後のマイナーバージョンのリーダも、前のマイナーバージョンのフィクスチャをすべて読めなければならない。
そのため、フィクスチャは書き換えずに残し、新しいマイナーバージョンを定めたときは、そのバージョンのディレクトリを追加する。

## 1.0

| フィクスチャ | 作成元 | 内容 |
| --- | --- | --- |
| `closure`、`dict`、`handle`、`loop` | `doc/ir/examples/*.kel` | IRSpec の例。変数のキャプチャ、辞書、ハンドラ、末尾再帰 |
| `strings` | `crates/kir/tests/fixtures/src/strings.kel` | 文字列リテラルと数値の表示 |
| `never-ops` | `diktor/test/never_ops.t` の 10 番目のヒアドキュメント | `never` の印が付いた操作 |
| `sample` | `diktor/test/sample/stubs.kel`、`sample.kel` | 言語仕様のサンプルプログラムの全体 |
| `import` | `diktor/test/import.t` の `dia/` のファイル群 | 複数の単位(コンパイル単位)と初期化の順序 |
| `ops` | `1.0/ops.kel` | 式の `not` と `or`、範囲外の数値リテラル(`lit_error`。実行すると終了コード 3 で終了する)、型クラスの制約を持つ値の束縛(初期化手順 `def_dictabs`) |
| `loop-noncanonical.kir` | `loop.kir` | セクションのサイズをすべて 5 バイトの LEB128 で書き、スキップできるセクション 0x80、0x81、0x82 を追加した、正準でないバイナリ。対になる `.kirt` はない |

`ops.kir` と `ops.kirt` は、KIR 1.0 を書き出す Diktor が、`1.0/` の中で `ops.kel` から書き出したものである(`--emit-ir` と `--emit-ir-text`)。
`ops.kel` は範囲外の数値リテラルを含むので、いまの Diktor と keleut は型エラーにする。`ops.kir` と `ops.kirt` は、`ops.kel` からは書き出し直せない。
`ops` は、ほかのフィクスチャに現れない構文を補う。

`loop-noncanonical.kir` と `ops` 以外の `.kir` と `.kirt` は、`crates/kir/tests/fixtures/` にある同じプログラムのファイル(Diktor 2f9300a の `--emit-ir` と `--emit-ir-text` の出力)の、ヘッダのバージョンを 1.0 に書き換えたものである。
KIR 1.0 を書き出す Diktor で同じ入力から書き出し直すと、単位の `paths` のファイル名以外はバイト単位で一致する。

## 1.1

`1.1/std.kel` は、スカラー値からの文字列の生成、切り出し、バイトの参照、空配列の生成を試す。
Diktor `583c6da` で `1.1/` から `diktor --no-prelude --emit-ir std.kir std.kel` と
`diktor --no-prelude --emit-ir-text std.kirt std.kel` を実行して作った。
`extern std` があるので、必須機能ビット 0 が立っている。
`1.1/fixtures.t` は読み書きの一致と実行結果を調べ、1.0 の `extern prim` に同名の宣言があっても未実装のままであることを確かめる。

## 1.2

`1.2/cli.kel` は、引数があれば先頭の引数を標準エラーに書いて個数を終了コードに指定する。
`1.2/prelude.kel` は `extern cli` だけを含むので、必須機能ビットは 1 だけが立つ。
Diktor `ab7a39d` で `1.2/` から次のコマンドを実行して作った。

```sh
diktor --prelude prelude.kel --emit-ir cli.kir --emit-ir-text cli.kirt cli.kel
```

## 1.3

`1.3/line.kel` は行を読み取り、入力の終わりまで標準出力に書き出す。
`1.3/prelude.kel` にある外部関数は `__stdin_read_line` だけなので、必須機能ビット 2 だけが立つ。
Diktor `4092e80` で `1.3/` から次のコマンドを実行して作った。

```sh
diktor --prelude prelude.kel --emit-ir line.kir --emit-ir-text line.kirt line.kel
```

## 確かめ方

`1.0/fixtures.t`、`1.1/fixtures.t`、`1.2/fixtures.t`、`1.3/fixtures.t` で各版の標本を確かめる。

- 各フィクスチャが `keleut kir verify` に通る。
- `.kir` と `.kirt` を、`keleut kir dis` と `keleut kir asm` で相互に変換できる。
- 各 `.kir` を実行した結果が期待出力と一致する。
- `1.0/fixtures.t` では、マイナーバージョンを 1 にしてスキップできるセクションを追加したファイルを実行できる。
- `1.1/fixtures.t` では、`extern std` と必須機能ビットが一致しないファイルと、未知の `std` の実装名を拒否する。
- `1.2/fixtures.t` では `extern cli`、`1.3/fixtures.t` では `extern text` についても版、ビット、実装名を照合し、旧版の同名の `extern prim` は未実装のままであることを確かめる。

`kconform --suite all` は、ペア `dk`、`dk-ir`、`kf`、`x-ir` で `keleut run FILE.kir` を `diktor --run-ir` に渡すので、Diktor のリーダも同じフィクスチャを読む。
`kconform kir-roundtrip` は、コーパスを確かめた後に、このディレクトリの下のすべての `.kir` を `diktor --run-ir` と `keleut run` で実行して出力を比較し、すべての `.kir` と `.kirt` を `keleut kir verify` で検証する。

```sh
target/release/kconform expect conformance/kir-fixtures/*/fixtures.t
target/release/kconform kir-roundtrip
```
