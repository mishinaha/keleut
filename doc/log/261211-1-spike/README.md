# 261211-1 のスパイク

`doc/log/261211-1-simplify.md` が使った材料である。

## examples/

本書 5 節の食い違い V264、V268〜V275 の例と、本書 2.3 節の補助関数の例（`finally.kel`）。
リポジトリのビルド済みの `diktor` と `keleut run` で走らせる。
`v274/` は `main.kel` を走らせる。

## 試作（本書 4.1 節と 4.2 節）

`diktor` ee4ce70 の `lib/elab.ml` への差分が 3 つある。
どれも Diktor だけの試作で、keleut-front、期待値、仕様は変えていない。

- `open-a.patch`：無名関数以外のどの式でも、型の最も外側の閉じたエフェクト行を開く（本書 4.1 節の「開くだけの版」）。
  1 行の変更。
- `open-b.patch`：`open-a.patch` に加えて、一般化しない束縛の終わりの閉じ直しを、型のどの位置にも適用する（本書 4.1 節の「閉じ直しを足した版」）。
  `open-a.patch` を含む差分なので、どちらか一方だけを当てる。
- `sig.patch`：`let rec` の群で、完全なシグネチャを持つ束縛を、群の中から一般化したシグネチャで参照する（本書 4.2 節）。
  シグネチャは、トップレベルの前方参照のための `signature_of_binding` で作る。

写しの作り方は `doc/log/261009-3-spike/README.md` と同じである。
`diktor` の作業ツリーを `.git` と `_build` を除いて作業用の場所へ写し、patch を 1 つ `patch -p0` で当てて `dune build` する。
リポジトリの中では `dune` を走らせない。
測ったのは `dune runtest` とコーパスの実行だけで、`@runtest-via-ir` は走らせていない。

写しで `dune runtest` を走らせたときに変わる期待値は、次のとおりである。

| patch | 拒否から受理 | 受理から拒否 | そのほか |
| --- | --- | --- | --- |
| `open-a.patch` | 5 ブロック（`annot_rows.t` の nonnamelist、`ctor_field_row.t` の ctortp と ctorrowvar、`spec_gaps.t` の orderfirst と orderargs2） | 0 | 型の表示が 1 ブロック（`spec_gaps.t` の orderlist） |
| `open-b.patch` | 7 ブロック（上の 5 つと、`pub_effect_note.t` の pubrunleak と runleak） | 1 ブロック（`annot_rows.t` の noheadref） | 型の表示が 1 ブロック（同上） |
| `sig.patch` | 10 ブロック（`annot_rows.t` の recrejtpflow、recrowfwd、recrowclosed、recrowmutual、recrowmutualrev、recrowclosedmutrev、recrowonews、recrowargeff、recrowlamcall、recrowlamkeep） | 0 | `invariants.t` の reorderrectp が `differ` から `same`。`annot_rows.t` の recrowoneprint は診断の位置が 2:35 から 2:5 |

## trial/

試作の振る舞いを示す例である。
`trial-results.txt` は、各例を 4 つのバイナリ（変更前、`open-a.patch`、`open-b.patch`、`sig.patch` の順）で走らせたときの終了コードである。
0 は受理して実行が成功、1 は型エラーである。

- `open-d1.kel`、`open-d3.kel`：§13.2 の制限 1 に当たる形（リストの要素、条件式の節）。試作で受理に変わる。
- `open-t2.kel`、`open-t2swap.kel`：呼び出しの結果を型変数の仮引数を通して受け取り、ハンドラの中と外で呼ぶ形。2 つは文の順序だけが違う。
- `open-j01.kel`、`open-j01ann.kel`：返り値の注釈を省いた関数がフィールドの関数を返す形と、返り値を注釈した対照。
- `open-k05.kel`：呼び出しの結果をタプルに入れてパターンで束縛し、行の違う文脈で使う形。
- `open-n02.kel`、`open-n03.kel`：純粋な関数で初期化した参照に、後でエフェクトを起こす関数を入れる形。初期値が名前のものと、呼び出しの結果のもの。
- `open-h02.kel`：純粋な関数を入れたリストを束縛し、後から行の広い関数を足す形。
- `sig-r1.kel`、`sig-r1swap.kel`：§6.3 の、書く順序で受理が変わる 2 つの関数。
- `sig-d02.kel`：`let rec` の多相再帰。
- `sig-r01.kel`、`sig-r16.kel`：制約つきの型パラメータを持つ束縛が、自分を `Nil` で呼ぶ形と、型を注釈した対照。
- `sig-m07-12.kel`、`sig-m07-21.kel`：不完全な束縛が、完全な束縛を `Nil` と引数の 2 通りで呼ぶ群の、2 つの順序。
- `sig-m03-12.kel`、`sig-m03-21.kel`：返り値の注釈のない束縛と完全な束縛の群の、2 つの順序。
