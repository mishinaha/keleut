# Keleut 81280eb6　レビュー再現資料

対象は [Keleut 81280eb6](https://github.com/mishinaha/keleut/commit/81280eb620cd0a3c72dd1b0a137811f00b356027) と [Diktor f9658cf](https://github.com/mishinaha/diktor/commit/f9658cfdcf258df73551b3bcefa2a30b6063245c)。2026年12月23日。対象版のソース、処理系の実行ファイル、一時ライブラリは同梱していない。`cases/` はレビューの短い入力群。仕様書の例を再構成したものを含む。`logs/` は実測値である。

## 実行環境

Linux x86_64、Python 3.10 以降を想定する。対象版とサブモジュールを取得し、Diktor と RustKeleut をビルドした状態で、展開したこのディレクトリを作業場所とする。`K` だけは実際のリポジトリの絶対パスに合わせる。LLVM JIT は不要。Rust 側の実行はインタプリタを明示している。ランタイム単体測定だけは C コンパイラと Node も使う。

```sh
export K=/path/to/keleut
export DIKTOR="$K/diktor/_build/default/bin/main.exe"
export KELEUT="$K/rustkeleut/target/release/keleut"
export KCONFORM="$K/rustkeleut/target/release/kconform"
python3 run.py > observed.json
python3 eq_order.py
python3 known.py
python3 more.py "$K/doc/LangSpec.md" "$K/rustkeleut/conformance/corpus"
```

`run.py` は全48本について型検査と評価を両処理系で行い、型検査を通った35本では二つの KIR をバイト比較し、同じ KIR を両評価器に渡す。各ファイル、各実行経路ごとに `code`、`out`、`err` を記録する。対象環境では428回の呼び出し。引数に含むソースの相対パスをそろえるため、絶対パスで各実行ファイルを指定する。`logs/results.json` との比較には `diff -u logs/results.json observed.json` を使える。実行だけの KIR に型検査時の警告は出ない。診断を含む元の結果を記録し、KIR とソースを比較するときだけその警告を別に扱う。`sin.kel` は環境によって変わりうるので処理系間の結果の一致を要求しない。固定の期待値を検証するにはログ自体を比べる。

## 各試験の狙い

- `collision`、`two-results`、`row-name`、`print-type` は名目的な型と生成された型変数の表示を調べる。
- `open`、`tuple-fix`、`record-fix` は警告の反例を使った補完、`opaque` と `opaque-fix` はモジュール境界、`two-warnings` は位置の特定を扱う。`fix` は補完を試みたという意味で、成功を保証しない。
- `abort` と `discard` は同じハンドラで戻り型を一つだけ変える。`capture` は警告を許す既定の設定で実行する。`spawn` と `pinned` は型規則を調べるための定義で、タスクの実行やファイル読み込みはしない。
- `dual-label` と `unselectable` は `_N` と `_item` の関係、`etuple` と `erecord` はパターンの開閉を調べる。`rec-*` の4本は再帰群の順序と最外の行注釈を組み合わせる。`lib` は `module` から読み込むモジュールの例である。
- `eq_order.py` は `cases/eq-trace.kel` の宣言部分を使い、レコードの構築順と比較順を検査する。各条件で左辺の並べ方ごとに60組を一括実行し、分離出力と結合出力の双方を、Python で計算した期待バイト列と比較する。診断の文言を変えた場合には対応する定数の変更が必要になる。
- `known.py` は Diktor の `test/import.t` 296〜300行と V217 の1項目を一時ディレクトリに再現する。元の処理系を使う場合、診断と終了値を変えた場合、登録を外した場合の順に試す。実装や台帳のファイルには書き込まない。対象版では試験器の終了コードが順に0、0、1となる。誤判定を修正した版では2回目の期待が変わる。
- `more.py` は仕様の例を個別に検査し、REPL に失敗入力を挟む。深さの試験ではコーパスの22ディレクトリから短い入力を選び、Diktor が生成した同一 KIR を比較する。対象は全コーパスの部分集合である。

## C と Wasm の単体測定

```sh
work="$(mktemp -d)"
"$KELEUT" build --target wasm -o "$work/app" cases/abort.kel
python3 rt.py "$K/rustkeleut/rtcore" "$work/app/rt.wasm"
```

`rt.py` は C の3ソースを一時領域で共有ライブラリにし、十進表記と形の保持量を測る。`float.cjs` は `rt.wasm` の数値変換関数のみを呼ぶ。WasmGC プログラムの実行試験とは別である。`rt.wasm` は実行対象のプログラムと独立している。

## 既存の試験

次の二つはリポジトリのルートから行ったものに対応する。`logs/suite.log` と `logs/kir-full.log` はその要約で、作業場所の絶対パスは `<repo>` に置き換えた。今回の実行では Diktor のテストから `extract-corpus` を使って2,096本を再抽出した。対象リポジトリに同梱済みのコーパスも利用できる。

```sh
cd "$K"
"$KCONFORM" --root "$K/rustkeleut" --diktor "$DIKTOR" --keleut "$KELEUT" --check-shim --pairs dk,dk-ir,kf,ki,x-ir,kr-ki --jobs 4 diktor/test/*.t
"$KCONFORM" kir-roundtrip --root "$K/rustkeleut" --diktor "$DIKTOR" --keleut "$KELEUT" --jobs 3
```

実測には GitHub Actions 51211328051 の成果物を使った。対象版とこの CI の版は、処理系のツリーと Diktor の参照先が一致している。ローカルでは未使用の LLVM シンボルに呼び出すと停止する代替関数を使った。通常のビルドで追試する際にこの代替は不要である。LLVM JIT と Node 26.9.0 以降での WasmGC 本体の実行は今回のローカル検証には含まない。
