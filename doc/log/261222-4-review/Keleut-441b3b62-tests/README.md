# Keleut レビューの再現資料

対象は [mishinaha/keleut 441b3b62](https://github.com/mishinaha/keleut/tree/441b3b625b2331d8859585fba7f63230f3c7772e) と、そこから参照される [mishinaha/diktor 769f9a76](https://github.com/mishinaha/diktor/tree/769f9a768894752125a3fcef0d236c35c5460f8a)。2026年12月22日の観察を保存した。Python 3.10 以降の標準ライブラリを使う。実行ファイルは含めていない。

## 固定入力の再現

対象版をサブモジュール込みで用意し、リポジトリの README に従って両処理系をビルドする。JIT は使わないので、Rust 側は `--no-default-features` のビルドでもよい。以下の作業ディレクトリはこの README のある展開先。`repo` はチェックアウトしたルートの絶対パスに置き換える。両コマンドが PATH にあれば環境変数の指定は省略できる。

```sh
repo=/absolute/path/to/keleut
export DIKTOR="$repo/diktor/_build/install/default/bin/diktor"
export KELEUT="$repo/rustkeleut/target/release/keleut"
python3 run.py > local.jsonl
python3 compare.py local.jsonl
```

`cases/` の 39 ファイルには、意図的に拒否される例、実行時エラー、import される補助ファイルがある。`observations.jsonl` の各行は 1 件の観察であり、現行仕様に対する合否の判定とは別である。`compare.py` はテスト名と実行方式をキーにして、255 件の記録との差を表示する。差があると終了コード 1。診断の文言、環境ごとの数学関数の差、正当な修正でも差が出る。

- `Dcheck` と `Rcheck` はそれぞれ Diktor と RustKeleut の型検査。`Dast` は Diktor の通常評価、`Dkir` は `--via-ir`、`Rinterp` は Rust インタプリタ。
- `Dstrict` と `Rstrict` は `--strict-exhaustive`、`Drepl` と `Rrepl` はファイル内容を REPL の標準入力に与えた記録。
- `kir-byte-equal` は両フロントエンドが出した KIR のバイト単位の一致と長さ。`sin` の `shared-D` と `shared-R` は一つの KIR を両者で実行した結果。
- `mix` の `depth-N` は論理的な深さの上限 N での Diktor の KIR 評価結果。Rust の `--gc-stress` と `--no-yield-prune` をそれぞれ照合してから 1 行を出す。終了コード、標準出力、標準エラーを個別に比較する。
- `python3 run.py --wasm > local-wasm.jsonl` は追加で WasmGC を生成し、Node の `WebAssembly.validate` で二つのモジュールを検証する。最後の 1 行に件数を記録する。この集計だけは `compare.py` の比較外。モジュールは実行しない。

## 報告書の各節との対応

- §1　`forward-*.kel`、`part.kel` と `main.kel`、`discard*.kel`。例として `"$KELEUT" emit-kir --text cases/forward-late.kel` で `main/f` の本体、`main/x`、`main/x#1` を確認できる。
- §2　`row*.kel`、`variant-*.kel`。`row-as-suggested` は表示された反例をパターンとして書き足したもの。`row-reverse-copy` は逆方向の型を書き戻したもの。
- §3　`index*.kel`、`effect-*.kel`、`rec-*.kel`、`type-*.kel`。
- §4　`capture*.kel`、`caller.kel` と `init.kel`、`mix.kel`、`cleanup.py`。
- §5　`dict.kel`、`measure.py`。
- §6　`sin.kel`、`repl-order.kel`、`repl.py`。

## 独立試験と測定

```sh
python3 cleanup.py
python3 spec.py "$repo"
python3 repl.py "$repo"
python3 measure.py "$repo"
```

- `cleanup.py` は言語仕様 §13.6 と §16.5 に基づき操作の列から期待値を計算し、234 本を一時ディレクトリに生成して計 702 回実行する。不一致の場合は先頭の例を表示し、終了コード 1 になる。`cleanup.log` が結果。
- `spec.py` は `doc/LangSpec.md` の各 Keleut コードブロックを個別に型検査する。`spec.log` の左端は最初の行番号。二つの終了コードは Diktor、Rust の順。模式図と拒否例を含む。
- `repl.py` は V387 にある 2 件の変換前コーパスと、独自に拡張を 1 行追加した形を照合用に出力する。`repl.log` の長い行は中間を省略してある。元の開発作業で実際に追加された行は不明。
- `measure.py` は Linux の `wait4` でプロセス全体の最大 RSS を測る。引数にリポジトリを渡すと GCC でその版の `shape.c` を一時ディレクトリにコンパイルし、整列済みの入力で登録処理単体の CPU 時間も測定する。`measure.log` の数値は環境に依存する。

## リポジトリの既存試験

`acceptance.log` は今回選んだ 6 構成の試験と KIR 往復の集計。`transform.log` は変換試験の集計。比較にはリポジトリの `kconform` を使う。既存のビルド配置を使う場合の実行例を示す。`transform.py` は作業場所にファイルを生成する。

```sh
(
  cd "$repo/rustkeleut" || exit 1
  cargo build --release -p kconform
  export KELEUT_DIKTOR="$DIKTOR"
  export KCONFORM_KELEUT="$KELEUT"
  kc="$repo/rustkeleut/target/release/kconform"
  "$kc" extract-corpus --root "$PWD" --check
  "$kc" --root "$PWD" --pairs dk,dk-ir,kf,ki,x-ir,kr-ki --jobs 4 --timeout 300 ../diktor/test/*.t
  "$kc" kir-roundtrip --root "$PWD" --jobs 3
  work=$(mktemp -d)
  python3 conformance/transform.py --impl "$DIKTOR" --impl "$KELEUT run --backend interp" --seed 44133 --jobs 4 --work "$work"
)
```

今回の実行には CI 51009939485 の `kbin` を使った。LLVM 22 がなかったため、LLVM の関数が呼ばれると終了コード 98 で止まる代替ライブラリでロードした。JIT は起動していない。WasmGC の検証は Node 24.24.0 上で行った。実際の実行に必要な Node の版とビルド条件は、対象コミットの README にある。
