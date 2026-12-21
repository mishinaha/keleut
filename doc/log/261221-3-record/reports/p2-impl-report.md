# 案 2(2a、2b)の試作の報告

作業ツリーは `~/keleut-runs/261221-spike/wt-p2`(ブランチ p2)、最後のコミットは `0210b49`(出発点は `064449a`)である。
バイナリは `bin-p2/diktor`(`bin-p2/rev` は `0210b49`、作業ツリーに未コミットの変更はない)。
切り替えは環境変数 `KSPIKE` のトークン `2a` と `2b` で、`2b` は `2a` を含む。

## 1. 変えた箇所と考え方

変えたのは `lib/elab.ml` と `lib/driver.ml` だけである。パーサ、`syntax.ml`、`prelude.kel`、`test/` は変えていない。行番号は `0210b49` のものである。

**補助の関数(`elab.ml` 882〜928 行)。**

- `spike_tokens`、`spike_2a`、`spike_2b`(888〜894 行): `KSPIKE` を起動時に 1 度だけ読む。
- `spike_kind_of_word`(900 行): 綴りからカインドへの読み替えを、この関数 1 つにまとめた。`EffectRow` と `Row` は `KRow`、`Region` は `KStar` である。案 3 と結合するときは、ここだけを変えればよい。
- `spike_annot`(904 行): 制約の並びが 1 語で、その語がカインドの綴りなら、カインドを返す。`2a` がなければ常に `None` を返す。
- `spike_classes`(909 行): 注釈を除いた制約の並び。
- `spike_written_kind`(912 行): 書いた形だけで決まるカインド。何もなければ `Type`、`F[_]` は `k_arrow`、注釈があればそのカインド。
- `spike_decl_kind`(920 行): newtype と型エイリアスのパラメータのカインド。`2a` なら書いた形、なければ元の式。
- `spike_fn_kind`(925 行): 関数、メソッド、extern のパラメータのカインド。`2b` なら書いた形、なければ元の式。

**呼び出しを替えた箇所。**

| 箇所 | 行 | 内容 |
| --- | --- | --- |
| `class_names_of` | 3648 | 制約の並びから注釈の語を除く |
| `make_rigids` | 3657 | `kinds` を渡さない呼び出し(関数、extern)のカインドを `spike_fn_kind` で作る |
| `register_class` のメソッドの型パラメータ | 5352〜5353 | カインドを `spike_fn_kind` で作り、制約から注釈を除く |
| `register_instance` | 5584〜5590 | 2a では、インスタンスの型パラメータに注釈があれば型エラーにする |
| `check_instance_bodies` | 6010〜6020 | 2a では、束縛子のスコーレム定数を、対象の型構成子の対応する位置の引数のカインドで作る(`make_rigids ?kinds`)。本体の中の型注釈が同じカインドで照合される(V362 の直し方) |
| `no_param_constraints` | 6337 | 注釈の語は、制約に数えない |
| パス 1a の `al_kinds` と `con_kinds` | 6368、6390 | `spike_decl_kind` で作る |
| 1a の後の不動点のループ | 6433〜6434 | 2a では呼ばない |
| 1b の後の `speculate_alias` | 6494 | 2a では呼ばない |
| `bare_param`(`type Id[A] = A` の特則) | 6676〜6679 | 2a では使わず、常に `check_alias_body_kind` で調べる |

考え方は、カインドの変数を作る場所だけを替える、である。
パラメータのカインドが初めから決まっていれば、`elab_con_args` と `expand_alias` は、渡す先のカインドの構造で型引数の読み方を決めるので、ほかは変えなくてよい。
`same_kind` は比較だけをし、既定化のループは何もしない。あいまいな `{}` を読み飛ばす分岐は、`speculating` が真にならないので通らない。

**プレリュード(`driver.ml` 708〜730 行の `spike_prelude_source`、使う箇所は 766、810 行)。**
`[E: EffectRow]` は、`2b` がなければ `未知のクラス: EffectRow` になるので、`prelude.kel` には書けない。
`2b` のときだけ、埋め込みの文字列のうち `let with_stdout[A, E](` と `let finally_[A, E](` の 2 か所を、`E: EffectRow` を足した綴りに置き換える。
置き換えは同じ行の中なので、行番号は変わらない。`--prelude PATH` のファイルは書き換えない。`prelude.kel` と `lib/dune` は変えていない。

**要らなくなる行数(2a、出発点の `elab.ml` の行)。** コメントを含めて 198 行、コードだけで 118 行である。

| 仕組み | 行 | 行数(コード) |
| --- | --- | --- |
| `speculating` の旗 | 876〜880 | 5(1) |
| `elab_con_args` のあいまいな `{}` | 1267〜1276 | 10(3) |
| `expand_alias` のあいまいな `{}` | 1456〜1472 | 17(8) |
| `speculate_newtype` | 4923〜4949 | 27(12) |
| `speculate_alias` | 4951〜4969 | 19(16) |
| 1a の後の不動点のループ | 6337〜6372 | 36(31) |
| 1b の後のエイリアスの試し読み | 6421〜6432 | 12(2) |
| 既定化と、行を返すカインドの検査 | 6435〜6496 | 62(38) |
| `bare_param` の特則 | 6607〜6616 | 10(7) |

コードは消していない(`KSPIKE` なしの動作を変えないため)。

## 2. 計画の表になく、自分で決めた点

1. **2a だけのときの、関数の型パラメータの注釈。** `let f[E: EffectRow](...)` は、2a でも注釈として読み、そのカインドに決める。注釈がなければ、いまのとおり推論する。注釈を無視して推論するより安全で、「同名の型クラスがあっても注釈として読む」を宣言の種類によらず同じにできる。出発点では `未知のクラス: EffectRow` で拒否される形なので、既存のプログラムの受理は変わらない。
2. **`F[_]` と注釈の併用**(`[F[_]: EffectRow]`)は型エラーにした(`型パラメータ F に、[_] とカインドの注釈の両方は書けません`)。
3. **制約が 2 語以上**(`[E: EffectRow + Show]`)は、注釈として読まず、いまのとおり制約として扱う。
4. **型クラスのパラメータへの注釈**(`type class C[E: EffectRow]`)は、いまの `クラスパラメータに制約は書けません` のままで拒否する。クラスのパラメータは、いまも書いた形だけで決まる(何もなければ `Type`)。
5. **インスタンスの注釈**は `インスタンスの型パラメータ E にカインドの注釈は書けません(カインドは対象の型から決まります)` で拒否する。
6. **データの行の恒等のエイリアス**は書けない。結果のカインドの注釈は、いまと同じく `: EffectRow` と `: Type` だけで、`: Row` は足していない。`type Id[A: Row] = A` は「本体のカインドが Type ではない」で、`: EffectRow` を付けるとヴァリアント型の要素に書けない。
7. **cram の測り方。** `req.sh p2 runtest 2a` は差分 0 行を 1 秒で返す。`test/dune` が `KSPIKE` を依存に挙げていないので、dune が `KSPIKE` なしの結果を使い回すためである。`test/dune` は編集してよい範囲の外なので、`out-p2/tools/minicram.py`(`.t` のコマンドを 1 つの `sh` で順に走らせ、コマンドごとの出力と終了コードを期待出力と比べる)を書いて代わりに測った。`KSPIKE` なしでは 91 ファイル、4,651 コマンドで違い 0 になり、dune の結果と合う。

## 3. `git diff 064449a --stat`

```
 lib/driver.ml | 26 +++++++++++++++--
 lib/elab.ml   | 91 ++++++++++++++++++++++++++++++++++++++++++++++++++---------
 2 files changed, 102 insertions(+), 15 deletions(-)
```

## 4. `KSPIKE` なしの結果

- `req.sh p2 runtest`: 差分 0 行(20 秒かかっており、実際に走っている)。
- コーパス 1,588 本: 出発点と「違いなし」(0 が 744、1 が 709、2 が 50、3 が 83、4 が 2)。
- bundle 252 本: 出発点と「違いなし」。
- `minicram.py`: 違い 0。

## 5. 変種ごとの結果

### cram(`minicram.py`。dune の runtest ではない。2 節の 7)

| 変種 | 違いの出たファイル | 違いの出たコマンド | 受理→拒否 | 拒否→受理 | 終了コードは同じで表示だけ |
| --- | --- | --- | --- | --- | --- |
| 2a | 16 / 91 | 132 | 70 | 0 | 62 |
| 2b | 45 / 91 | 301 | 152 | 0 | 149 |

2a の 16 ファイルは、kinds.t 68、kind_cycle.t 13、invariants.t 11、visibility.t 11、exhaust_oracle.t 5、row_position.t 4、uninhabited_pattern.t 4、ir_emit.t 3、annot_rows.t 2、constraint_kind.t 2、ctor_field_row.t 2、effect_order.t 2、typecheck_sample.t 2、gen_alias.t 1、gen_labels.t 1、ir_run.t 1 である。
`sample.kel` に由来するのは、typecheck_sample.t、ir_emit.t、ir_run.t の 6 コマンドで、原因は 509 行の `newtype Callback[E]` の 1 か所である。
`invariants.t` の `differ` と `same` の入れ替わりは数えていない。詳細は `cram/2a.json` と `cram/2b.json` にある(コマンド、期待、実際)。

### コーパス(出発点との違い)

| 変種 | 0→1 | 1→0 | 0 のまま出力が変わる | 1 のまま診断だけ変わる | ほか |
| --- | --- | --- | --- | --- | --- |
| 2a | 69 | 0 | 0 | 40 | 0 |
| 2b | 155 | 0 | 0 | 104 | 3→1 が 5 |
| 2a + 機械的な注釈(`probe/corpus-ann2a`) | 10 | 0 | 0 | 27 | 0 |
| 2b + 機械的な注釈(`probe/corpus-ann2b`) | 14 | 0 | 0 | 74 | 0 |

2a の 69 本の内訳は、kinds 44、invariants 13、visibility 4、effect_order 2、uninhabited_pattern 2、annot_rows、constraint_kind、kind_cycle、row_position が各 1 である。
2b の「3→1」の 5 本は、実行時エラーで終わる試験が、型検査で拒否に変わったものである。

### 注釈で受理に戻るか

- **bundle の label、class、tag**(`probe/rev/`): `newtype Tag[E: EffectRow]` と `type Test[E: EffectRow]` を足すと、2a で 6 本とも受理になり、組ごとの出力は同じである(label と tag は `ok`、class は出力なし)。2b では、class の組に `val readTag[E: EffectRow]` も要る(足せば 2 本とも受理)。
- **コーパス(2a)**: `kcount.py` の分類から機械的に注釈を足す台本(`tools/annotate.py`、109 ファイル、167 個のパラメータ)で、69 本のうち 59 本が、出発点と同じ終了コードと出力に戻る。残る 10 本のうち 8 本は、手で注釈を足すと戻る(`probe/hand/`。`Id` を `type Id[A: EffectRow]: EffectRow = A` にする形が 5 本、`type V[E: EffectRow]: EffectRow = E` が 2 本、使わないパラメータの `Ph[E: EffectRow]` が 1 本)。
- **戻らない 2 本**: `kind_cycle/0021-kc21`(型構成子を取る型構成子 `X[Y[X]]`。計画が書けない形に数えたもの)と、`row_position/0019-rowok`(データの行の恒等のエイリアス `type V[R] = #A | Id[R]`。`Id` を外せば書ける)。
- **順序の組**: `invariants` の `aliasid`、`aliascls`、`aliaselem`、`aliasorder` は、注釈を足すと `_a` と `_b` の両方が受理で、出力も同じになる。
- **コーパス(2b)**: 機械的な注釈(250 ファイル、402 個)で 155 本のうち 141 本が戻る。残る 14 本のうち 10 本は 2a と同じ 10 本で、4 本は台本の取りこぼしである(`[F: Fu, A]` を `F[_]: Fu` と書く 1 本、`Heap[E]` の `E` を誤って行にした 1 本、module の中の関数に足し漏れた 2 本)。4 本とも手で直すと受理になる(`probe/hand2b/`)。
- **`sample.kel`**: 2a は `Callback[E: EffectRow]` の 1 か所で、出発点と同じ出力になる。2b は 18 行(19 個のパラメータ)の注釈で、出発点と同じ出力になる(`probe/sample/`、`probe/sample2b/`)。
- **プレリュード**: 2b で、置き換えた 2 か所のほかに直す箇所はない。

### 名指しの組(`pairs.py`)

| 組 | なし | 2a | 2b |
| --- | --- | --- | --- |
| label、class、tag | 分かれる(受理と拒否) | そろう(2 つとも拒否) | そろう(2 つとも拒否) |
| callback | 分かれる | そろう(拒否) | そろう(拒否) |
| wrong_kind、used_kind | 受理 | 拒否 | 拒否 |
| right_kind | 拒否 | 拒否(1 行目の `F[E]`。書けない形) | 拒否 |
| order、rec_base、lamdir、patdir、lamrec、t2、hkg、heap_base、row_base、loclet | 分かれる | 分かれる(変化なし) | order、t2、hkg、heap_base は分かれる。ほかの 6 組は、元の形に行の注釈がないので 2 つとも拒否 |
| c3、c3r、c3row、refarg | そろう | そろう | c3row だけ 2 つとも拒否(注釈がない)。ほかはそろう |
| mixed_row | 受理 | 受理 | 拒否(注釈がない) |

bundle 252 本の 0→1 は、2a で 51 本、2b で 85 本である。1→0 と、0 のまま出力が変わるものはない。

## 6. 見込みと違った点

1. **2a の 0→1 は 69 本で、見込みの 57 前後より多い。** 同じ `kcount.py` をいまのコーパスに掛けると、注釈の要る newtype と型エイリアスを持つのは 109 ファイルで、そのうち出発点で終了コード 0 のものは 67 本である。67 本はすべて拒否に変わった。残る 2 本は `invariants` の `aliastail_a` と `aliastail_b`(`type V[E]: EffectRow = E`)で、`kcount.py` がこの形を行に数えていない。計画の「57」がどの基準で「受理」を数えたかは、確かめられなかった。
2. **`req.sh p2 runtest TOKENS` は、案の効果を測れない**(2 節の 7)。ほかの担当の `runtest KSPIKE` の結果も、同じ理由で差分 0 になっているはずである。
3. **1→0 は 0 本だった。** 2a は、コーパスのどのプログラムも、拒否から受理に変えない。

## 7. 実装できなかった点、怪しい点

- **`test/` の期待出力に対する dune の差分は取れていない。** 代わりの `minicram.py` は、`KSPIKE` なしで違い 0 になることだけで確かめた。dune の cram と細部(出力の正規化)が同じかは、それ以上確かめていない。
- **データの行の恒等のエイリアスが書けない**(2 節の 6)。`: Row` を結果の注釈に足せば書けるが、計画の表にないので足していない。
- **V330 はそのまま残る。** `[R: Row]` のパラメータに、空でないレコードの行(`Rec[{b: Int32}]`)は書けない(`エフェクト行にフィールド b は書けません`)。書けるのは `{}` と行変数だけである。
- **同名の型クラス。** `Row`、`EffectRow`、`Region` という名前の型クラスを宣言すると、2a では `[A: Row]` がカインドの注釈になり、その制約を 1 語で書けない(`probe/misc/clsname.kel`)。指示のとおりの動作である。
- **型クラスのパラメータ**に注釈を書いたときの診断は、制約の文言のままである(2 節の 4)。
- **2a の関数の型パラメータの推論**は残している。`2b` で要らなくなる仕組み(`release_rigids` の既定化、メソッドの既定化、`KVar` と occurs check)は、消さず、行数も数えていない。`elab_con_args` の、引数が多すぎるときの `new_kind_var ()` は 2b でも通る。
- **関数の型パラメータの生成器(計画 6.1 節の 12)、`transform.py`、`@runtest-via-ir`、REPL** は測っていない。
- 境界の確認(`probe/misc/`、20 本): インスタンスの本体で行のパラメータを値の型に使うと拒否(`inst_row_bad`)、行として使うと受理(`inst_row`)、`[h: Region]` の newtype は 2a と 2b で動く(`region`)。

## 置いたもの

- `out-p2/corpus-{none,2a,2b}.json`、`corpus-ann2a-2a.json`、`corpus-ann2b-2b.json`、`cmp-*.txt`
- `out-p2/bundle-{none,2a,2b}.json`、`pairs-{none,2a,2b}.txt`
- `out-p2/cram/{none,2a,2b}.json`
- `out-p2/kcount.json`、`kcount.txt`、`kcount-sample.json`
- `out-p2/tools/minicram.py`、`tools/annotate.py`
- `out-p2/probe/`(`README.md` に内訳)
