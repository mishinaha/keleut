# LangSpec の規則と試験の対応

[言語仕様](../../doc/LangSpec.md)で複数の構文に同じ規則を適用するときは、両方を通る例を用意する。
たとえば、節が一つの `match` で網羅性の規則を直すと、操作節の受理にも影響する。
以下の表を使って、同じ規則を使う構文と、書き換えの前後を比較する試験を選ぶ。

規則の適用先を追加、変更したら、この表と試験も見直す。
表の内容を自動更新する仕組みはない。
ファイル名だけを挙げた試験は [diktor/test/](../../diktor/test/) にある。
表の番号は二つの表を対応させるためのもので、1〜22 は旧版の表と共通である。

## 同じ規則を使う構文

| 番号 | LangSpec | どの位置で、どの規則を使うか | 主な試験 |
| ---: | --- | --- | --- |
| 1 | §11.2 | 関数と無名関数の引数、`{ case … }`、`with`、`let`、`match`、`return` の単一パターンに、値を持たない型と 1 節の網羅性の規則を適用する。複数の引数は個別に調べる | `gen_single.t`、`uninhabited_pattern.t`、`delegation.t` |
| 2 | §13.4、§11.2 | 操作節の全引数を受け取れるかを調べる。必ず一致する節より後の節には到達可能性の検査を適用する | `gen_single.t`、`op_total.t`、`exhaust_oracle.t`、`gen_labels.t` |
| 3 | §3.2 | 型引数の `{}` を、対応するパラメータの `Type`、`EffectRow`、`RecordRow`、`VariantRow` に従って読む | `row_arg.t`、`kinds.t`、`kind_annot.t`、`row_position.t` |
| 4 | §3.3 | エイリアスは展開先で判断する。結果のカインドの省略は `Type` と同じに扱う | `gen_alias.t`、`kind_annot.t`、`never_ops.t` |
| 5 | §5.5、§11.2 | `{ case … }` に `match` の網羅性と、構造的ヴァリアントの行を閉じる規則を適用する | `delegation.t`、`trailing_block.t`、`gen_single.t` |
| 6 | §5.6、§13.3 | 穴と再開しない操作の `perform` に周囲が要求する型を与える。要求がない位置も試す | `delegation.t`、`never_ops.t` |
| 7 | §6.2〜§6.4 | 再帰群内の参照で、完全なシグネチャの有無に従って一般化の時点と行変数の扱いを決める | `rec_groups.t`、`pending_rows.t`、`rec_sig.t`、`rec_tparam_note.t`、`annot_rows.t` |
| 8 | §8 | `t._N` は同じラベル `_item` を N 個除いた後の選択に当たる | `reserved_label.t`、`tuple_index_note.t`、`tuple_index_limit.t` |
| 9 | §11.1、§11.2 | 入れ子のパターンで位置ごとに行を閉じる。省略したフィールドは `_` 相当。`C` と `C()` は全フィールドを省略した形 | `row_close.t`、`ctor_noargs.t` |
| 10 | §11.2 | 値を持たない型を調べるときの、レコードと閉じたヴァリアントの扱い。再帰、開いた行、不透明な型、探索上限も試す | `uninhabited_pattern.t`、`exhaust_oracle.t`、`gen_single.t`、`op_total.t` |
| 11 | §11.2 | 網羅漏れの反例を作るとき、ガードのある節にしか出ないケースは未列挙として扱う。開いた行には検査時点の型を使う | `row_close.t`、`numeric.t`、`delegation.t` |
| 12 | §13.2、§15.2、§16、§17 | 関数定義で行を推論し、型の矢印の省略は純粋と読む。公開シグネチャに直接書く矢印と関数自身には行を要求する。操作自身と外部関数の規則を区別する | `public_rows.t`、`pub_effect_note.t`、`delegation.t`、`annot_rows.t`、`pub.t`、`builtin_rows.t`、`extern_c_blocking.t` |
| 13 | §13.3、§13.4、§15.4 | 同じハンドラの修飾した操作節と修飾しない操作節、import した操作と同じファイルの操作を照合する | `delegation.t`、`import.t`、`gen_import.t` |
| 14 | §4.2、§11.1 | パターンの数値を照合対象の型で検査する。評価しない位置でもリテラルの範囲を検査する | `numeric.t`、`delegation.t` |
| 15 | §5.5、§5.7、§6.5、§13.5、§14.1 | 末尾ブロックと `with` が作る関数に無名関数の規則を適用する。末尾位置、`resume` と `run` の範囲を調べる。短絡演算では式全体の末尾位置を右辺だけが引き継ぐ | `delegation.t`、`trailing_block.t`、`eval.t`、`tail_calls.t`、[depth/basic.t](depth/basic.t) |
| 16 | §5.8、§11.2 | `if` に真偽 2 節の `match` の型、網羅性、末尾位置の規則を適用する | `if.t` |
| 17 | §3.1、§5.7、§7.1、§7.2、§9、§10.1、§11.1、§13.1 | 括弧、レコードの省略記法、`#Pair(a, b)`、`newtype`、`@ Print` の展開形と比べる。`{extends e}` の右辺にもレコードの制約があり、式全体が末尾なら `e` も末尾 | `type_parens.t`、`delegation.t`、`typecheck_m5.t`、`reserved_label.t`、`trailing_comma.t`、`ast.t`、`dup_field.t`、`kinds.t`、`record_extend.t` |
| 18 | §12.2、§4.2、§11.2 | インスタンスのメソッドの本体と、仮引数にシグネチャの型を注釈した関数で、数値の型とパターンの検査を比べる | `delegation.t`、`instance_param_types.t`、`literal_default.t`、`numeric.t` |
| 19 | §6.2、§6.3、§6.6、§12.2、§12.4、§13.1、§13.2、§16 | 名前の参照、再帰群、メソッド、演算子、標準環境の関数、コンストラクタ、分岐、ブロックに、使用時に閉じた行を開く規則を適用する。関数や無名関数の本体、局所名、実引数、再帰群、`match` やハンドラの節で共有する行は、その範囲の最後に閉じる。明記した行、推論中の行、参照時に開いた行を区別する | `annot_rows.t`、`builtin_rows.t`、`classes.t`、`typecheck_m6.t`、`type_details.t`、`ctor_field_row.t`、`expected_rows.t`、`pending_rows.t`、`inference_order.t` |
| 20 | §13.1 | 型パラメータと同名の `EffectRow` エイリアスがモジュールにあるときも、そのパラメータを行の要素に書けない | `visibility.t` の `visrow22`〜`visrow29` |
| 21 | §15.1 | パターンの `M.C` に、式に書くコンストラクタの修飾の規則を適用する | `ctor_qual.t`、`visibility.t`、`import.t` |
| 22 | §13.5、§13.6、§15.5 | 末尾の `resume` で節の情報を捨てた後、継続を置くメモリが不足した場合も、再開前のエラーの規則に従って後始末を行う | [oom_cmd.rs](../crates/keleut-cli/tests/oom_cmd.rs) |
| 23 | §4.4、§16.4 | リテラル、連結、切り出し、バイト配列と標準入力からの変換で、常に正しい UTF-8 の `String` を作る。文字の途中で区切った断片も調べる | `string_bytes.t`、[文字列](../../tests/stdlib/string.kel)、[入力](../../tests/stdlib/io.kel)、[stdlib_cmd.rs](../crates/keleut-cli/tests/stdlib_cmd.rs) |
| 24 | §6.6、§13.7、§16.4、§18.5 | 空配列の要素の多相性、標準入力の `Console`、行の読み取り結果の型 を宣言時に検査する。関数値を通した読み取りと、対話中の失敗の後の読み取り位置も確かめる | `builtin_sig.t`、`stdin.t`、[KIR 1.3](kir-fixtures/1.3/fixtures.t)、[コレクション](../../tests/stdlib/collections.kel) |
| 25 | §6.6、§13.6、§13.7、§15.5、§16.4、§18.1〜§18.4 | プログラム引数、標準エラー、明示的な終了の型と `Console` を宣言時に検査する。ソース、KIR、配布物で引数と出力先を区別し、指定した終了コードと `cancel` 節の抑制を照合する | `builtin_sig.t`、`cli.t`、[引数と出力先](../../tests/stdlib/cli.kel)、[stdlib_cmd.rs](../crates/keleut-cli/tests/stdlib_cmd.rs)、[KIR 1.2](kir-fixtures/1.2/fixtures.t) |
| 26 | §4.2、§6.2、§6.3、§6.6、§12.5、§15.4 | トップレベル、モジュール、import 先、REPL で宣言ごとに数値の型と辞書を決め、パターンが導入する各名前の型を検査する。局所名と捨てる成分も確かめる | `annotation_advice.t`、`type_details.t`、`literal_default.t`、`class_defer.t`、`dictionary_passing.t`、`invariants.t`、`inference_order.t` |
| 27 | §6.2、§6.3、§13.2 | 値、分解パターン、仮引数、再帰群のシグネチャへの注釈を補って再検査する。表示した候補をソースに挿入して確かめる。曖昧な例や矛盾する行に候補を出さない。空の行を要求する位置で名前を渡したときは、関数の行と返り値の型の不一致を区別する | `annotation_advice.t`、`type_details.t`、[check_cmd.rs](../crates/keleut-cli/tests/check_cmd.rs)、[repl_cmd.rs](../crates/keleut-cli/tests/repl_cmd.rs) |
| 28 | §6.2、§11.2、§12.5 | 関数の引数や局所名を介して共有するヴァリアントの行と空の `match` の型を、共有する範囲で決める。部分的に共有するパターン、網羅性の警告と `Eq` の解決も調べる | `inference_order.t`、`empty_match.t`、`gen_single.t` |

- `visibility_alias.t` と `exhaust_visible.t` では、非公開の `newtype` を指す公開名の表示と、構築、パターン、網羅性の反例での可視性を確かめる（§15.1）。
  標準ライブラリの `StringBuilder` についても [stdlib_cmd.rs](../crates/keleut-cli/tests/stdlib_cmd.rs) で確認する。
- [注文番号と請求番号](../../examples/id_report/README.md) と [その試験](../crates/keleut-cli/tests/stdlib_cmd.rs) は、非公開の型構成子に宣言したインスタンスを、別ファイルで公開エイリアスから使う。`invariants.t` ではインスタンスの宣言にエイリアスを書けないことを調べる（§12.2、§18.4）。
- 13、21 の `file_alias.t` は、二つのファイルで宣言した同名の値、型、コンストラクタ、型クラス、メソッド、エフェクトと操作を使い分ける。
  式、パターン、制約、操作節と網羅性の反例で同じ別名を使い、非修飾名の衝突は参照位置で診断する（§10.1、§12.1、§13.3、§13.4、§15.4）。
- 1、2 の `gen_single.t` は 9 か所、8 種の型、4 通りの書き方、型とパターンのラベル順の 4 通りを組み合わせる。
  値を持たない型と、`Option[Never]` のように値を持たない部分を含む型は区別する。
- 9 の `ctor_noargs.t` は `case C` の後に `case C(n)` を書いて到達不能になることも確認する。
- 17 の `record_extend.t` は `ext0` と `z1`〜`z7` で受理と診断を確かめる。
  `ext0pos`、`ext0blk`、`ext0with` で `e` を直接書く形と KIR のテキストを比較する。
- 19 の `type_details.t` では、`rec` のない束縛から外側の同名の関数を呼ぶときの参照先を、局所、モジュール、import で確認する（§15.1）。
  さらに、局所名が共有する行に最初の制約が付いた位置を調べる。
  `pending_rows.t` と `inference_order.t` は、行を共有する位置と空の行を要求する位置の順序も変える。
  `ctor_field_row.t` は、コンストラクタの引数で比べたエフェクト行の向きと、データの行の不一致にエフェクトの補足を付けないことを確認する。
- 22 の `inj_branch` は一つの操作節に末尾と非末尾の再開を置く。
  `exec:resume` の確保を失敗させても、継続の内側、当該ハンドラ、外側の順に `cancel` が 1 回ずつ走ることを同じ期待値 `INJ_CANCELLED` で調べる。
  既定構成では両経路に 9 件ずつある。

## 書き換えで何を比較するか

[transform.py](transform.py) は、同一処理系で変換前後のプログラムを比較する。
実行方法、条件を一つ外して試す `--fault`、既知の差の登録方法は [conformance の手引き](README.md#意味を変えない変換)を参照する。

| 節 | 試験 | 比較の条件 |
| --- | --- | --- |
| §18.1 | `fresh`、`perm`、`pun` | 束縛と使用を一緒に改名する。省略記法を展開してラベルを保ち、名前の衝突や参照先の変化を避ける。元が受理されれば、受理と評価結果を保つ |
| §18.2 | `swap`、`rec` | 受理の可否を比較し、両方とも受理したときは名前ごとの型と評価結果も比べる。隣り合う文では間接参照やインスタンスを含む依存、同名の束縛、初期化の影響を確認する。ブロック末尾、`with` 以降、import は除く。再帰群は完全なシグネチャのない束縛への参照を含める。`inference_order.t`、`rec_groups.t`、`pending_rows.t` で型、辞書、評価結果と診断を個別にも調べる。`gen_reorder.t` と `gen_reorder2.t` ではモジュールや局所名も含めて複数の順列を比べる |
| §18.3 | `label`、`label1` | 異なるラベルだけを型とレコードパターンで並べ替える。全箇所を同時に変える場合と 1 か所ずつ変える場合を試す。式、名前付き引数、同名のラベルどうしの順序は保つ |
| §18.4 | `base`、`alias` | 宣言位置での名前の解決とカインドを保って同じ型に展開する。公開宣言に展開する矢印の `@`、操作の型の先頭の矢印、インスタンスの対象に注意する。比較元にも未使用のエイリアス宣言を足し、宣言自体の拒否を別に検出する |
| §18.5 | `gen_repl.t`、`pending_rows.t`、`type_details.t` | 受理しなかった入力を挟んだときの、後の入力の受理、表示、評価を比べる。失敗した再束縛や局所名の診断用の記録が残らないことも確かめる。これは対話実行を用いる独立の試験である |

§18.1〜§18.4 では、両方のプログラムに同じ引数と標準入力を与える。
プログラムが標準出力と標準エラーに書くバイト列、終了の種類、明示的な終了では終了コードも比較する。
`transform.py` が扱うコーパスでは引数は空で、標準出力と処理系の終了コードを比較する。
[stdlib_cmd.rs](../crates/keleut-cli/tests/stdlib_cmd.rs) では、引数を受け取る例で両方の出力先と明示的な終了コードを比較し、出力先をまとめたときの順序も調べる。
実際の読み取り順と、入力を待つ前の出力は `stdin.t` と `stdlib_cmd.rs` で別に調べる。
型表示や診断、警告の文面の比較は別に行う。
メモリの上限、警告があるときに実行しない設定、値を持たない型の探索上限には、§18 の前書きに例外がある。
§18.5 でも入力の処理に必要なメモリが上限を超えるときは保証が及ばない。

## 規則ごとの試験範囲

「変換」は、左の番号の試験に由来するコーパスから `transform.py` が比較する組を作ることを示す。
ほかの試験名は拡張子 `.t` を省いた。
一つでも該当する例があれば記載している。
プログラムに含まれるすべての位置が実際に変わるとは限らない。
「未」は関係する例を確認できていない箇所、「—」はその判定に関係しないか保証の対象外の箇所である。

| 番号 | 改名 | 型エイリアス | 型のラベル順 | パターンのラベル順 | 文や束縛の順 |
| ---: | --- | --- | --- | --- | --- |
| 1 | 変換 | `gen_single` | `gen_single` | `gen_single` | — |
| 2 | 変換 | `gen_single` | `gen_single`、`gen_labels` | `gen_single`、`gen_labels` | — |
| 3 | 変換 | 変換 | — | — | `kinds` |
| 4 | 変換 | 変換 | 変換 | — | `gen_reorder2` |
| 5 | 変換 | 変換 | 変換 | 変換 | — |
| 6 | 変換 | 変換 | 変換 | — | — |
| 7 | 変換 | 変換 | 変換 | — | `gen_reorder`、`gen_reorder2` |
| 8 | 変換 | 変換 | — | — | — |
| 9 | 変換 | 変換 | `row_close` | `row_close` | — |
| 10 | 1 と同じ | 1 と同じ | `gen_single`、`gen_labels` | `gen_single`、`gen_labels` | — |
| 11 | 変換 | 変換 | `row_close` | `row_close` | `numeric` |
| 12 | 変換 | `annot_rows` | 変換 | — | — |
| 13 | 変換 | 変換 | `delegation` | `delegation` | `import` |
| 14 | 変換 | 変換 | — | 未 | — |
| 15 | 変換 | 変換 | — | `gen_single` | — |
| 16 | 変換 | 変換 | — | — | — |
| 17 | 変換（`pun`） | 変換 | — | 未 | — |
| 18 | 変換 | 変換 | 変換 | 未 | — |
| 19 | 変換 | 変換 | 変換 | — | `annot_rows`、`inference_order`、`pending_rows` |
| 20 | — | 未 | 未 | — | 未 |
| 21 | 変換 | 変換 | — | — | 未 |
| 22 | — | — | — | — | — |
| 23 | — | — | — | — | — |
| 24 | 未 | 未 | — | — | — |
| 25 | `stdlib_cmd.rs` | `stdlib_cmd.rs` | `stdlib_cmd.rs` | `stdlib_cmd.rs` | `stdlib_cmd.rs` |
| 26 | 変換 | 変換 | 変換 | — | `inference_order`、`gen_reorder` |
| 27 | 変換 | 変換 | 未 | — | `annotation_advice` |
| 28 | 変換 | 変換 | 変換 | 未 | `inference_order` |

試験を補う候補は次のとおり。

- 14、17、18 では、数値リテラルを含むレコードパターン、省略記法のパターン、メソッドの仮引数や本体に書くパターンでラベルを並べ替える。
- 20 では `printf` で例を作るのでコーパスに入らない。
  同名という条件を保ったまま、エイリアス、ラベル順、文の順を変える例が要る。
- 21 では `swap` が `ctor_qual` の例に組を作らない。
  修飾名の参照先を保った文の並べ替えを試したい。

例を追加したときは、プログラム全体に掛かる変換と、追加した構文を直接比較する試験を区別する。

- 9 の `ctor_noargs.t` の `one.kel` には `fresh`、`perm`、`base`、`swap` が掛かる。
  `C` と `C()` の一致範囲は、元の試験で固定した到達不能の警告と出力で確かめる。
- 17 の `record_extend.t` の `ext0pos.kel` にも同じ 4 種類が掛かる。
  `{extends e}` の末尾位置については、`record_extend.t` が `e` を直接書いた版の KIR と照合する。
  この例のラベル順を入れ替える組は、既定の変換では生成されない。
