# keleut-front に 4 つの案を本実装するときの規模の見積り

対象は `rustkeleut/crates/keleut-front/src/`(以下、行番号は 2e249e5 のもの)である。
Diktor の側は、各作業ツリーの `git diff 064449a` を読んだ。
コードは変えていない。keleut-front はビルドも実行もしていない。行数は、差分のハンクと Rust の対応箇所を読んで出した見積りである。

## 0. 要約

| 案 | Diktor の試作(足す / 消す) | keleut-front で変える箇所 | 足す | 消す | 同じ直し方ができない箇所 |
| --- | --- | --- | --- | --- | --- |
| 1c(閉じ直しを外す) | 117 / 16(1a、1b、1d、1keep、1s を含む) | 約 17 か所と、`elab_pat` の呼び出し 15 か所 | 約 85 | 約 55 | 2(グローバルの参照、省略できる引数) |
| 修飾 1s(1c に足す分) | 上のうち約 15 | 3 か所 | 約 15 | 0 | なし |
| 2a | 103 / 16 | 約 13 か所 | 約 75 | 約 110(任意の整理を入れると約 150) | なし |
| 2b(2a に足す分) | 2a と同じ差分に含まれる | 追加は 1 か所(埋め込みのプレリュードの写し) | 約 5 | 0(カインド変数を消すなら約 120。案 3b と併せると消せない) | 1(プレリュードの書き換え方) |
| 3a | 184 / 65 のうち約 4 割 | 約 14 か所 | 約 80 | 約 15 | 2(構造の一致、oid を取る順序) |
| 3b(3a に足す分) | 同じく約 6 割 | 約 31 か所と、`eff_elab` の呼び出し 13 か所 | 約 120 | 約 25 | 同上 |
| 4b | 82 / 1 | 3 か所 | 約 100 | 1 | なし(2a を採れば 0 行) |

- 対応する箇所が見つからなかったハンクは、4 つの案を通じて 1 つもない。keleut-front は関数の名前と分岐を Diktor に合わせてあり、ほぼ 1 対 1 で写せる。
- 「足す」「消す」は、KSPIKE の切り替えを書かず、採った変種だけを残す本実装の数である。Rust は同じ処理が OCaml の 1.5〜2 倍の行数になる(`add_local` は 1 行が 5 行)ことを入れてある。
- 試作が扱っていないもので、規模が大きいのは試験と文書である(6 節)。パーサは変えずに済む。KIR は、案 1 だけが `yield` の印を通じて書き出すバイト列を変える。

## 1. 案 1(1c と修飾 1s)

### 1.1 ハンクと対応箇所

| # | Diktor(変更後の elab.ml) | 内容 | keleut-front | 直し方 |
| --- | --- | --- | --- | --- |
| 1 | 134〜150 `spike1*` | 切り替え | なし | 本実装では要らない |
| 2 | 152 `env.noopen`、4816 `initial_env` | 環境に、開かない名前の集合 | `types/mod.rs` 372 `struct Env`、`types/elab_bind.rs` 888 `initial_env` | `noopen: PMap<Rc<str>, ()>` を足す。+3 |
| 3 | 161 `add_local` | 束縛し直した名前の印を外す | `types/elab.rs` 204 `Env::add_local` | +1 |
| 4 | 166 `mark_noopen` | 印を付ける | `types/elab.rs` 211 の近くに新設 | +12 |
| 5 | 170 `ident_noopen` | 最後に調べた名前の参照に印があったか | `Tc` の項目(`types/mod.rs` 362 の近く、初期値 449 の近く) | **構造が違う**(1.2 節) |
| 6 | 175 `spike1_noopen_grefs`、190 `add_top`、6612、6736 | トップレベルの印を前方参照と import に運ぶ表 | `types/elab.rs` 222 `add_top`、`types/decl.rs` 1225・1243・1407、`types/session.rs` 748 | 1a だけが使う(試作の注釈)。1c と 1c+1s では省ける見込み。残すなら +15 |
| 7 | 524 `spike1_close_rows` | 1d 用 | なし | 1c では要らない |
| 8 | 541 `spike1_closed_arrow` | 最も外側が閉じた行の矢印か | `types/elab.rs` 462 の近くに新設(`row_fields` と `repr_is_empty` を使う) | +12 |
| 9 | 544 `reclose_opened_tail` | 1c は閉じ直しを外す | `types/elab.rs` 430〜459、呼び出し `types/elab_bind.rs` 193・207、`opened_rows`(`mod.rs` 362・449、`elab.rs` 416〜419、`decl.rs` 1343・1645、`session.rs` 753) | 関数と記録を消す。−40 |
| 10 | 566 `subsume_closed ?of_exp` | 1c は名前でない式を開かない | `types/elab.rs` 461〜468、呼び出し `elab.rs` 2432、`elab_bind.rs` 130・161・577・590 | 1c では常に元の型を返すので、関数ごと消す。−9、呼び出し 5 か所を 1 行ずつ短くする |
| 11 | 1918 `elab_pat ?annot`、1927 `PVar`、1928 `PAnnot` | パターンの変数に印を付ける | `types/elab.rs` 1593 `elab_pat`、1608 `elab_pat_inner`、1617〜1629 | **省略できる引数がない**(1.2 節)。+10 |
| 12 | 2191 `elab_exp` の `T.Ident` | 印がなければ開く | `types/elab.rs` 1915〜1918 | +2 |
| 13 | 2282、2332、2356 `elab_exp'` の `T.Ident` | 印を読んで `ident_noopen` に書く | `types/elab.rs` 1965 `ExpKind::Ident` の先頭、`use_scheme` を呼ぶ 2 か所(2022 付近、2046 付近) | +8 |
| 14 | 2458 `T.Apply` | 1c は呼び出し先を開かない | `types/elab.rs` 2083 | −1 |
| 15 | 4035〜4117 `elab_binding` | 注釈が閉じた矢印か、別名か、を調べて束縛に印を付ける | `types/elab_bind.rs` 112(準備)、123 の後、147〜160、201〜204 | +20 |
| 16 | 4459〜4471、4717 `elab_rec_bindings` | 完全なシグネチャのない束縛に、群の中で印を付ける。1s は群の終わりにも付ける | `types/elab_bind.rs` 490〜495(`env_rec`)、704 | 1c は +14、1s は +14 |
| 17 | 4656、4669 | `subsume_closed ~of_exp` | `types/elab_bind.rs` 577、590 | 10 に含む |

メソッドの呼び出しで開く `method_use`(`elab.rs` 1936)と演算子は、Diktor の試作と同じく変えない。

### 1.2 同じ直し方ができない箇所

- **`ident_noopen`(グローバルの参照)。** Diktor は「`elab_exp'` が名前の参照を調べた直後に読む」という前提で、グローバルの `ref` を使う。Rust では `Tc` の項目にすれば同じに書けるが、試作の報告(7 節の 4)が挙げた弱さもそのまま写る。本実装では、`elab_exp_inner` が `(Ty, bool)` を返すか、`elab_exp` が先に `env.noopen` を引く形に、両方の実装を直すほうがよい。その場合、Diktor の側も試作の差分より大きくなる(+10 行程度)。
- **`elab_pat ?(annot = false)`。** Rust には省略できる引数がない。`elab_pat` の呼び出しは 15 か所ある。引数を足して全部を直すか、`elab_pat_annot` を足して `PatKind::Annot` の分岐だけがそれを呼ぶ形にする。後者なら +10 行で済む。

### 1.3 規模

- 1c(閉じ直しを外す、6 の表を持たない): 17 か所(加えて `elab_pat` の呼び出し 15 か所を触るか、包む関数を足す)。足す約 85 行、消す約 55 行。
- 1c に閉じ直しを残す(1keep)なら、消す行は約 15 行に減る。
- 1s: 15 と 16 の 3 か所、足す約 15 行。15 の条件は「常に印を付ける」に単純になる。

## 2. 案 2(2a と 2b)

### 2.1 ハンクと対応箇所

| # | Diktor(変更後) | 内容 | keleut-front | 直し方 |
| --- | --- | --- | --- | --- |
| 1 | elab.ml 882〜928 `spike_*`(7 関数) | 綴りをカインドに読む、書いた形のカインド | `types/elab.rs` 3076 `class_names_of` の前に新設 | 切り替えを除いて +45 |
| 2 | 3648 `class_names_of` | 制約の並びから注釈を除く | `types/elab.rs` 3078 | 1 行 |
| 3 | 3657 `make_rigids` | 関数の型パラメータのカインド | `types/elab.rs` 3105〜3115 | 8 行を 1 行に |
| 4 | 5352 `register_class` | メソッドの型パラメータ | `types/decl.rs` 315〜324 | 同上 |
| 5 | 5584 `register_instance` | インスタンスに注釈を書かせない | `types/decl.rs` 484 の先頭 | +8。502〜509 の「新しいカインド変数と照合する」は、対象の引数のカインドをそのまま使う形に縮む |
| 6 | 6015 `check_instance_bodies` | 束縛子に、対象の引数のカインドを渡す | `types/decl.rs` 884 | +14。`make_rigids(Some(&kinds), …)` の入口はすでにある。カインドをむく繰り返しは 44〜60 と 500 付近に同じ形がある |
| 7 | 6337 `no_param_constraints` | 注釈は制約に数えない | `types/decl.rs` 985 | 1 行 |
| 8 | 6368 `al_kinds` | 型エイリアスのパラメータ | `types/decl.rs` 1043〜1053 | 9 行を 1 行に |
| 9 | 6390 `con_kinds` | newtype のパラメータ | `types/decl.rs` 1077〜1083 | 5 行を 1 行に |
| 10 | 6434、6494 | 試しに読まない | `types/decl.rs` 1095〜1112(繰り返し)、1158 | −19 |
| 11 | 6677 `bare_param` | `type Id[A] = A` の特則を使わない | `types/decl.rs` 1382〜1389 | −6 |
| 12 | 6811 extern | 注釈は制約に数えない | `types/decl.rs` 1576 | 1 行 |
| 13 | driver.ml 709〜730、766、810 | 2b: 埋め込みのプレリュードを文字列で置き換える | `types/check.rs` 19 `PRELUDE`(`types/prelude.kel` の写し) | **同じ直し方をしない**(2.2 節) |

本実装で消せるもの(試作は切り替えのために残している):
`speculate_newtype` と `speculate_alias`(`decl.rs` 86〜120、35 行)、`kinds_settled` と `count_known`(1290〜1330、約 40 行)、`speculating` の項目(`mod.rs` 363・450)と、あいまいな `{}` の分岐 2 つ(`elab.rs` 1103〜1108、1310〜1317、約 14 行)。
パス 1b の後の既定化と「行を返す型構成子」の検査(`decl.rs` 1166〜1210、約 40 行)は、カインドが書いた形で決まれば通らなくなるが、消すかどうかは Diktor の本実装に合わせる。

### 2.2 同じ直し方ができない箇所

- **プレリュード。** 試作は、切り替えのあるときだけ埋め込みの文字列を置き換える。本実装では `diktor/lib/prelude.kel` の 2 か所(`with_stdout`、`finally_`)を書き直し、`types/prelude.kel` に写す。`check.rs` 595 の試験が、2 つの写しが同じであることを確かめている。`init/` の凍結した KIR(`lit`、`inst0`、`inst2`)は、AGENTS.md のとおり作り直さない。

### 2.3 規模

- 2a: 13 か所。足す約 75 行、消す約 110 行(任意の整理を入れると約 150 行)。
- 2b: 3 と 4 の条件が外れるだけで、箇所は増えない。プレリュードの写し 2 行。
  計画 3.2 節の「カインドの変数、既定化、無限の検査も消える」を行うなら、`mod.rs` 796〜915(`new_kind_var`、`same_kind` の変数の分岐、`kind_occurs`、`default_kind`)、`unify.rs` 69〜75、`elab.rs` 3135、`decl.rs` 353 で約 120 行が消える。ただし、案 3b は種類の分からない行を制限つきのカインド変数で表すので、3b と併せるとカインド変数は消せない。

## 3. 案 3(3a と 3b)

### 3.1 ハンクと対応箇所

| # | Diktor | 内容 | keleut-front | 変種 |
| --- | --- | --- | --- | --- |
| 1 | syntax.ml 265〜275 `kind`、`kind_ref.k_lim` | `KEffRow`、`KRegion`、制限つきの変数 | `types/mod.rs` 106 `enum KNode`、`KView`、836〜839 `kview` | 3a、3b |
| 2 | syntax.ml 505〜525 `new_kind_var_lim`、`set_klim`、`k_eff_row`、`k_region`、`k_any_row` | 入口 | `types/mod.rs` 317〜318(`k_star`、`k_row` の隣)、455〜456、797 の近く | 3a、3b |
| 3 | syntax.ml 535、539〜558 `kind_occurs`、`same_kind` | 新しい構成子と、制限の照合 | `types/mod.rs` 856〜893 | 3a、3b |
| 4 | syntax.ml 562、570 `default_kind`、`show_kind` | 制限 2 は `Row` に、表示 | `types/mod.rs` 903〜916、929〜941 | 3a、3b |
| 5 | syntax.ml 725 `new_eff_var` | エフェクト行の変数 | `types/mod.rs` 747 の隣 | 3b |
| 6 | unify.ml 98 `drop_arrows` | 適用の結果はリージョンにならない | `types/unify.rs` 64〜82 | 3a |
| 7 | unify.ml 113 `kind_of` | 行の種類を末尾から取る | `types/unify.rs` 94〜98 | 3b |
| 8 | unify.ml 732、750 `rewrite_row` | `Heap` の引数、残りの行変数の種類 | `types/unify.rs` 482〜494 | 3a、3b |
| 9 | decls.ml 1199〜1241 `register_ref_array` | `Ref`、`MutableArray`、`h`、`Array.each` | `types/decls.rs` 920〜1037(`ginfo`、マクロ `ha!` の `star`、968 の `row`) | 3a(`Array.each` は 3b) |
| 10 | decls.ml 1260 `register_pinned` | `pinned` の行変数 | `types/decls.rs` 1040 | 3b |
| 11 | elab.ml 475 `open_closed_arrow` | 開いた行の変数 | `types/elab.rs` 416 | 3b |
| 12 | elab.ml 852〜858 `syn_kind_of`、`is_row_kind`、`kind_error` | 型の式のカインド | `types/elab.rs` 700 `kind_raw_is`、707 `kind_error` の前に新設 | 3b |
| 13 | 877 `check_alias_body_kind` | `Region` と行の種類 | `types/elab.rs` 733〜742 | 3a、3b |
| 14 | 973 型引数のカインドの照合 | `syn_kind_of` | `types/elab.rs` 855〜866 | 3b |
| 15 | 1091 矢印の省略した `@` | `new_eff_var` | `types/elab.rs` 908 | 3b |
| 16 | 1095〜1120 `EBraceRow` | ラベルを含む波括弧を先にエフェクト行として読む。行の種類の診断 | `types/elab.rs` 921〜950 | 3b |
| 17 | 1164 ヴァリアントの末尾 | 行の種類の診断 | `types/elab.rs` 1030〜1046 | 3b |
| 18 | 1303 `elab_con_args` | `is_row_kind` と `~rk` | `types/elab.rs` 1109〜1112 | 3b |
| 19 | 1325〜1336 `arg_kind_ok`、`arg_kind_mismatch` | 2 種類の行 | `types/elab.rs` 1127〜1149 | 3b |
| 20 | 1413 `elab_label_arg` | `Heap` の引数はリージョン | `types/elab.rs` 1368〜1389 `eff_label_arg` | 3a |
| 21 | 1502〜1508 `expand_alias` | あいまいな `{}`、`~rk` | `types/elab.rs` 1309〜1320 | 3b |
| 22 | 1712〜1840 `elab_eff ?rk`、`eff_only`(5 分岐) | 求める行のカインド | `types/elab.rs` 1352 `eff_elab`、1391 `eff_elab_inner`(1400〜1408、1436、1463〜1476)、1525 `eff_default`(1534〜1538) | 3b |
| 23 | 2354 無名関数、2681 `perform`、2805 `run h` | `new_eff_var`、`k_region` | `types/elab.rs` 2070、2243、2304〜2305 | 3b、3b、3a |
| 24 | 4025、4611 束縛の行 | `new_eff_var` | `types/elab_bind.rs` 123、568 | 3b |
| 25 | 6097、6140、6147 インスタンスのメソッドの行 | `new_eff_var` | `types/decl.rs` 808、903、913 | 3b |
| 26 | 6522、6541 「行を返す型構成子」 | `is_row_kind` | `types/decl.rs` 1281〜1290 `codomain_is_row`(1 か所で済む) | 3b |
| 27 | 6672 `bare_param` | `type Reg[h] = h` を拒否 | `types/decl.rs` 1386 | 3a |
| 28 | 6770 extern の省略した `@` | `new_eff_var` | `types/decl.rs` 1521 | 3b |
| 29 | exhaust.ml 1206 | 行の 3 つの形 | `types/exhaust.rs` 861 | 3b |
| 30 | show.ml 214 | 行変数の名前 | `types/show.rs` 124 | 3b |

### 3.2 同じ直し方ができない箇所

- **構造の一致と、制限つきの変数のパターン。** Diktor は `KVar { k_lim = 2; _ }` をパターンに書き、`Unify.kind_of t' = KRow` と構造で比べる。keleut-front のカインドは番号で、中身は `kview` で見る。`KView::Var` に制限を持たせるか、`is_row_kind` のような述語を `Tc` に足して、パターンの箇所(12、13、19、22、26、29、30 の 9 か所)を述語の呼び出しに書き換える。`kind_raw_is`(`elab.rs` 700)は、リンクをたどらない比較を写したもので、ここも直す。
- **oid を取る順序。** `k_any_row ()` は、3b では呼ぶたびに新しいカインド変数を作り、`new_oid` を 1 つ進める。試作は `kind_of`(閉じた行ごと)と `rewrite_row` の条件(行変数を見るたび)でこれを呼ぶ。keleut-front は `new_oid` を Diktor と同じ順に呼ぶように作ってあり(`decls.rs` 973、`units.rs` 340 の注釈)、OCaml の評価順(`a = KRow || same_kind (f ()) KRow` の左右、関数の引数の右から)まで合わせる必要が出る。oid が出力に現れるかは確かめていない。本実装では、種類の分からない行を oid を取らない形(専用の構成子など)で表すように、Diktor の側から決め直すのがよい。
- **`elab_eff ?rk`。** 省略できる引数がないので、`eff_elab`、`eff_elab_inner`、`eff_default` の 3 つに引数を足し、呼び出し 13 か所を直す。公開の `elab_eff`(1585)は既定の種類を渡す包みにできる。
- 取り消しの記録は、同じ直し方より楽である。`kind_trail` は `KNode` を丸ごと記録するので、制限を `KNode::Var` の中に置けば、`set_klim` に専用の記録は要らない。REPL の巻き戻し(`session.rs` 813、820)も変えずに済む。

### 3.3 規模

- 3a: 約 14 か所(表の 1〜4、6、8、9、13、20、23 の `run h`、27)。足す約 80 行、消す約 15 行。
- 3b(3a に足す分): 約 31 か所と、`eff_elab` の呼び出し 13 か所。足す約 120 行、消す約 25 行。

## 4. 案 4(4b)

| # | Diktor(変更後の elab.ml) | 内容 | keleut-front | 直し方 |
| --- | --- | --- | --- | --- |
| 1 | 887〜890 `spike_4b` | 切り替え | なし | 要らない |
| 2 | 896〜931 `spike_bare_index` | 本体を構文で展開して、パラメータそのものになるかを調べる | `types/elab.rs` 507 `lookup_alias_in` の近くに新設。`resolve_con`(`decls.rs` 452)、別名の表、module と unit の切り替え(`elab.rs` 1341〜1342 と同じ書き方) | +60 |
| 3 | 6390〜6403 | パス 1a の後、試しに読む前に `Type` に決める | `types/decl.rs` 1094 と 1095 の間 | +22 |
| 4 | 6688〜6701 | 念のための検査 | `types/decl.rs` 1386〜1389 の `else` | +18 |

3 か所、足す約 100 行、消す 1 行。同じ直し方ができない箇所はない(`Fun.protect` は、失敗しない関数なので、Rust では保存と復元を並べて書けば足りる)。
2a を採ると、4b の 3 か所はどれも要らない(計画 4 節)。

## 5. 重ねるときの注意

- 2a の `spike_kind_of_word` は `Region` を `Type` に、`EffectRow` と `Row` を同じ行に読む。案 3 と重ねるときは、ここを `k_region`、`k_eff_row`、`k_row` に替える(1 関数。p3 の報告 2 節の 1)。
- 1c の `spike1_closed_arrow` と 3b の `new_eff_var` は、`elab_bind.rs` 123 と 568、`elab.rs` 416 の同じ行に当たる。行の単位では衝突するが、内容は独立である。
- 2a と 3b はどちらも `con_args`(`elab.rs` 1103〜1112)と `expand_alias`(1310〜1320)を直す。2a はあいまいな `{}` の分岐を消し、3b はその分岐を書き換えるので、2a を先に入れると 3b の 21 番は要らなくなる。

## 6. 試作が扱っていないが、本実装で要るもの

### 6.1 パーサ

変えずに済む。文法は `typaram: ty_ident hkt_opt cls_opt`、`cls_opt: COLON cls_list`、`cls_list: upper_id | upper_id PLUS cls_list`(`parser.mly` 934〜939)で、`[E: EffectRow]` はいまも構文として通る。型エイリアスの結果のカインド(`kind_annot_opt: COLON upper_id`、941 行)も、綴りを型検査が読む形である。
試作と同じく、制約が 1 語で綴りが `EffectRow`、`Row`、`Region` のときにカインドと読むなら、`parser.mly`、`tables.rs`、`actions.rs`、字句解析は変わらない。`tools/gen_tables.ml` を走らせる必要もない。

ただし、次は決めて実装する必要がある。
- 同じ名前の型クラス(`type class Row[A]` など)を宣言できなくする検査。試作は「同じ名前の型クラスがあっても注釈として読む」だけで、宣言を拒否していない。`claim_type_name` か `register_class`(`decl.rs` 275)に 1 つ、Diktor にも 1 つ。
- `[E: EffectRow + Show]` と `[F[_]: EffectRow]` の扱い。後者は試作が診断を出す。前者は、制約として読んで「未知のクラス」になる。
- 構文木に専用の項目(`TypeParam.kind`)を足す形にするなら、`COLON upper_id` が 2 つの規則で衝突するので、綴りをキーワードにする必要がある。そのときは `parser.mly`、Diktor の字句解析、`syntax.ml`、keleut-front の `token.rs`、`lexer.rs`、`ast.rs` 106、`actions.rs` 1385、`dump.rs` 71、`tables.rs` の生成し直し、`--dump-tokens` と `--dump-ast` の出力(`kf` の組が比べる)に及ぶ。すすめない。

### 6.2 診断の文言

keleut-front は Diktor と同じ文言を出す決まりなので、新しい文言はすべて 2 か所に書く。

| 案 | 新しい文言 | 既存の文言で変わるもの |
| --- | --- | --- |
| 1c | なし | `ラベル … がありません(行は閉じています)` が出る場面が増える。直し方(`@ {}` を注釈する、名前を付ける)を案内する文を足すかは未定。`has_closed_arrow`(`elab.rs` 370)の注記の条件も見直す |
| 2a、2b | `型パラメータ … に、[_] とカインドの注釈の両方は書けません`、`インスタンスの型パラメータ … にカインドの注釈は書けません(…)` | 行として使った位置の「カインドが一致しません」が、注釈を足す案内なしで出る |
| 3a、3b | `行の種類が合いません(エフェクト行とデータの行は別のカインドです): …`、`データの行(レコードとヴァリアント)の位置に、エフェクト行は書けません`、`… :: Region` | `show_kind` に `EffectRow` と `Region` が加わり、`Row` を含む既存の診断が変わる(コーパスで診断だけ変わるのが 3a で 14 本、3b で 50 本) |
| 4b | なし(4 節の 4 番は既存の文言) | 診断の位置が、宣言から使用点に移る |

### 6.3 KIR(`doc/IRSpec.md`)

- 型とカインドは KIR に出ない。`types/emit.rs` はカインドを読まない(`kview`、`k_row` の参照がない)。IRSpec にカインドの記述はない。案 2、案 3、案 4 は、受理されるプログラムについて、書き出す KIR を変えない見込みである。
- **案 1 は、`yield` の印を変える。** IRSpec 5.4 節の付近(324〜327 行)は、`call` の印を「呼び出し先の式の型のエフェクト行が閉じているか」で決める。ライタ(`ir_write.ml` 173 `noyield`、`emit.rs` 742 `noyield`)は、式のノードに記録した型を読む。いまは名前の参照を開いた後の型を記録するので、閉じた行の関数を名前で呼ぶと `yield` になる。1c では、印の付いた名前と名前でない呼び出し先が開かれず、`noyield` になる呼び出しが増える。意味は変わらないが(「この印は最適化にだけ影響する」)、`.kir` のバイト列は変わる。2 つのライタが同じ型を記録していれば、`emit-kir` と `--emit-ir` の一致は保たれる。pass 11(`--no-yield-prune` の対象)の効き方が変わるので、`--extra=--no-yield-prune` を含む受け入れの 3 通りを走らせる。
- 2a の注釈は、制約の並びから除いた後で辞書の並び(IRSpec 635 行)を作るので、辞書は増えない。`class_names_of`(2.1 節の 2)を通さずに `tp.classes` を読む箇所が残ると辞書がずれる。keleut-front で `tp.classes` を読むのは `elab.rs` 3078、`decl.rs` 297・321・985・1576 の 5 か所だけで、`emit.rs` は読まない。
- `conformance/kir-fixtures/1.0/` と `init/` の凍結した KIR は、ソースから作り直さないので影響しない。IRSpec 付録の組み込みの表(1918〜1928 行の `[h, A] …`)は型の表記で、案 3 でも書き方は変わらない。

### 6.4 kconform と conformance の試験

- kconform の本体は型を見ないので、コードの変更は要らない見込みである。
- `conformance/corpus/` は `diktor/test/*.t` から作るので、Diktor の試験を直した後に `kconform extract-corpus` で作り直す。直す本数は各案の報告のとおりである(コーパスで受理から拒否に変わるのは、1c が 47 本、1c+1s が 53 本、2a が 69 本、2b が 155 本、3a が 10 本、3b が 13 本、4b が 6 本)。
- `diktor/test/gen_alias.t` の生成器は、3a、3b、4b、2a のどれでも直す必要がある(`Id` を 2 つのカインドで使う)。`gen_reorder.t` と `conformance/transform.py` は、案 1 か案 3 を採れば、§18.2 の除外を避ける条件を外す。
- `rustkeleut/conformance/` の `.t` は、プログラムをヒアドキュメントで持つ。`.kel` のファイルは 3 本だけで、試作のバイナリで型検査すると、どの変種でも結果は出発点と同じだった。ヒアドキュメントの中のプログラムは測っていない(`effects/`、`depth/`、`gc/` には、行を取る型パラメータを持つ関数があり、2b では注釈が要る見込みである)。`bench/programs/` の 17 本は、p1 と p3 の報告が受理のままと確かめている。2b では測られていない。
- `known-diffs.toml` に、カインドや開く規則を理由にした項目は見当たらない。
- cargo の試験は、`KELEUT_FRONT_DIKTOR` を設定したときにコーパスの全部を Diktor と比べるので、両方を直した後の一致はこれで確かめられる。keleut-front だけの単体の試験に、開く規則やカインドを直接調べるものがあるかは確かめていない。

### 6.5 LangSpec と `doc/sample.kel`

行番号は計画 3 節のものである。

| 案 | LangSpec | sample.kel(`diktor/test/sample/sample.kel` へ同期する) |
| --- | --- | --- |
| 1c | §13.2 の 1459〜1470 行を書き換え、§18.2 の 2332〜2341 行を消す。1s を採るなら「開くのは閉じた行を書いた束縛だけ」と書き直す | 出力は変わらない。§13 の説明の注釈(480〜483、501 行付近)を規則に合わせる |
| 2a | §3.2(153〜175 行)、§3.3(208〜213 行)、§18.4(2414〜2417 行)を書き直し、カインドの注釈の構文を足す | `newtype Callback[E]`(509 行)の 1 か所 |
| 2b | 上に加えて、関数、メソッド、extern の規則 | 18 行、19 個のパラメータ。プレリュード 2 か所 |
| 3a、3b | §14.1 の 1706〜1709 行、§13.1 の 1375 行、§18.2 の除外 | 直す箇所はない |
| 4b | §3.3 の 207〜215 行、§18.4 の 2414 行の後半と 2421 行 | この形はない |

`README.md` の例(`diktor/test/readme.t` と組)、`doc/log/261218-2-statements.md` の条件の一覧、AGENTS.md の型検査の節も、採る案に合わせて直す。

### 6.6 REPL(`types/session.rs`)

- **案 1。** 印は `Env` に入るので、入力をまたいで残る(`session.rs` 155、343〜371 が `Env` を持ち回る)。`:type` の経路(`type_of_expr`、772 行)は `elab_exp` を通るので、同じ規則になる。`ident_noopen` を `Tc` の項目にするなら、`start_input`(743 行)で偽に戻す。`opened_rows.clear()`(753 行)は、閉じ直しを外せば消える。`diktor --repl` と `keleut repl` の型の表示は、名前の参照を開いた型を出すかどうかで変わりうるので、`repl_cmd` の試験(コーパスを 2 つの REPL に流す)で確かめる。
- **案 2、案 4。** 型宣言のグループは入力ごとに `process_decls` を通るので、専用の変更は要らない。試しに読む仕組みを消すと、`speculating` が巻き戻しの対象から外れる。
- **案 3。** カインドの表は `Big.kinds` と `kind_trail` で巻き戻す。制限を `KNode::Var` の中に置けば、変更は要らない(3.2 節)。別の表に置くと、巻き戻しの対象に足す必要がある。
- REPL の試験(`conformance/frontend-depth/repl.t`、`repl_cmd`)に、拒否に変わる入力があるかは測っていない。

## 7. 確かめていないこと

- 行数は読んで出した見積りで、Rust に書いて確かめてはいない。誤差は ±30% とみる。
- 1c と 1c+1s で、トップレベルの印を運ぶ表(1.1 節の 6)が要らないことは、試作の注釈と「完全なシグネチャは `@` を書いたものに限る」(`decl.rs` 635〜644)から読んだだけである。
- oid が出力に現れるかどうか(3.2 節)。
- `rustkeleut/conformance/` のヒアドキュメントの中のプログラムと、2b のときの `bench/programs/`。
