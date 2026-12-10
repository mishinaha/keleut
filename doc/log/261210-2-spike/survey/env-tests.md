# env-tests: 別の環境で cargo test が黙って通る・落ちる件(レビュー 4.2)の調査

対象はレビュー `doc/log/261210-1-review.md:201-224`。パスは断らない限り `rustkeleut/` からの相対。
cargo は走らせていない。実測と書いたものは、ビルド済みの `target/release/keleut`(`backends: interp jit wasm`、つまり LLVM を含むリリースビルド)を小さな入力に `timeout 20` で走らせた結果である。LLVM を含まないビルドは手元に無いので、そのビルドについての記述はすべて推測である。

## 0. 要約

- (i) の 19 件は特定できた。環境変数が無いと試験全体が `return` する試験はちょうど 19 件で、19 件とも何も出さずに戻る(1.1 節)。
- (ii) の 2 件は推定である。70 ではなく 1 になったのは `repl_cmd.rs:381` の「資源の不足でセッションを_70_で終える」、不足を誘えず正常終了したのは `run_cmd.rs:760` の「構造的な_eq_が移るスレッドを作れなければ_cancel_節が走り_3_になる_interp」とみる。どちらも、上限の固定値が「LLVM を含むビルド」か「デバッグビルド」の占有量に合わせてあり、レビューの `--release --no-default-features` の組み合わせでは境界の反対側に出る(2.2 節)。
- (iii) の 2 件は式から特定できた。約 10.4 GiB は `wasm_cmd.rs:1284` の「return_節の鎖が重なっても既定の限度の内側で_interp_と同じ」(10,691 MiB)、16 GiB 超は `wasm_cmd.rs:1080` の「worker_のスタックは_stack_cap_で切る」(16,448 MiB)である(2.3 節)。
- (iv) は `keleut-front/tests/types.rs:186` の「循環したカインドは処理系の限度で止まる」。直し方は題 kind-occurs の担当で、ここでは扱わない(2.4 節)。
- 推奨: 今回は (a) 黙って戻る 19+α 件を共通の関数に寄せ、捕捉されない経路で理由を 1 行出し、`KELEUT_REQUIRE_ORACLE=1` なら失敗にする、(b) Diktor を KIR の書き手としてしか使っていない 8 件を `keleut emit-kir` に替えて環境変数への依存をなくす、(c) (ii) の 2 件は上限の決め方を直す(1 件は値を下げるだけ、1 件は自己較正かスレッド作成の失敗の注入)、(d) (iii) の 2 件は前提(大きい Worker を作れること)を先に確かめ、満たせなければ理由を出して省く。`#[ignore]` をビルド時の cfg で切り替える案と、独自ハーネスは見送る。

## 1. 現状の仕組み

### 1.1 環境変数が無いと試験全体が早く return する試験(19 件)

19 件とも `let Ok(..) = std::env::var(..) else { return; };` の形で、何も出さない。Cargo の表示は `ok` になる。
「Diktor の使い道」の列は、その試験が Diktor を比較の相手(オラクル)として使うのか、KIR を書かせるだけなのかを示す。後者は keleut-front で代えられる。

| # | ファイル:行 | 試験の名前 | 環境変数 | 出すもの | Diktor の使い道 |
| --- | --- | --- | --- | --- | --- |
| 1 | `crates/keleut-cli/tests/wasm_cmd.rs:326` | 大きなフレームとブロックの多い関数を_interp_と比べる | KELEUT_DIKTOR | なし | KIR を書くだけ(`same_on_both`、`wasm_cmd.rs:294-321`) |
| 2 | `crates/keleut-cli/tests/wasm_cmd.rs:381` | 何度も呼ぶ大きな関数を_interp_と比べる | KELEUT_DIKTOR | なし | 同上 |
| 3 | `crates/keleut-cli/tests/wasm_cmd.rs:449` | g_の節の取り出しと再開を_interp_と比べる | KELEUT_DIKTOR | なし | 同上 |
| 4 | `crates/keleut-cli/tests/wasm_cmd.rs:559` | 多くの型のクロージャを呼ぶ関数の_1_段は_b_wasm_に収まる | KELEUT_DIKTOR | なし | 同上 |
| 5 | `crates/keleut-cli/tests/wasm_cmd.rs:625` | 引数の多い関数を限度の近くまで再帰させる | KELEUT_DIKTOR | なし | 同上 |
| 6 | `crates/keleut-cli/tests/wasm_cmd.rs:711` | シグナルで終わっても一時の場所と_node_を残さない | KELEUT_DIKTOR | なし | KIR を書くだけ(`wasm_cmd.rs:728-733`) |
| 7 | `crates/keleut-cli/tests/wasm_cmd.rs:770` | 無視する扱いで起動されたシグナルでは_interp_と同じく終わらない | KELEUT_DIKTOR | なし | KIR を書くだけ(`wasm_cmd.rs:785-790`) |
| 8 | `crates/keleut-cli/tests/run_cmd.rs:152` | 深い非末尾の再帰は限度の手前まで走り限度で止まる | KELEUT_DIKTOR | なし | `keleut run --frontend diktor` で KIR を書かせるだけ(`run_cmd.rs:164-168`) |
| 9 | `crates/keleut-cli/tests/run_cmd.rs:332` | コーパスの全件を_diktor_と比べる | KELEUT_DIKTOR | なし | オラクル |
| 10 | `crates/keleut-cli/tests/repl_cmd.rs:835` | コーパスを_repl_に読ませて_diktor_と比べる | KELEUT_DIKTOR(`diktor()`、`repl_cmd.rs:811-813`) | なし | オラクル |
| 11 | `crates/keleut-cli/tests/repl_cmd.rs:864` | コーパスを_frontend_rust_で実行して_diktor_と比べる | KELEUT_DIKTOR | なし | オラクル |
| 12 | `crates/keleut-front/tests/emit.rs:91` | コーパスで_diktor_と同じ_kir_を書く | KELEUT_FRONT_DIKTOR(+ KELEUT_FRONT_CORPUS、`emit.rs:94`) | なし | オラクル |
| 13 | `crates/keleut-front/tests/front.rs:149` | diktor_と全件で比べる | KELEUT_FRONT_DIKTOR(+ KELEUT_FRONT_CORPUS、`front.rs:152`) | なし | オラクル |
| 14 | `crates/keleut-front/tests/types.rs:304` | コーパスで_diktor_と同じ | KELEUT_FRONT_DIKTOR(+ KELEUT_FRONT_CORPUS、`types.rs:307`) | なし | オラクル |
| 15 | `crates/keleut-front/tests/types.rs:351` | 単位の鍵が_diktor_と同じ | KELEUT_FRONT_DIKTOR | なし | オラクル |
| 16 | `crates/keleut-lir/tests/corpus.rs:53` | kir_corpus_dir_の_kir_をすべて下ろす | KIR_CORPUS_DIR | なし | 使わない(外部の `.kir` の置き場) |
| 17 | `crates/keleut-lir/tests/corpus.rs:73` | コーパスの全件を_diktor_で書き出して下ろす | KELEUT_DIKTOR | なし | KIR を書くだけ(`corpus.rs:102`)。走れば件数を eprintln する(`corpus.rs:126`) |
| 18 | `crates/keleut-wasm/tests/corpus.rs:46` | コーパスの全件を_diktor_で書き出して翻訳する | KELEUT_DIKTOR | なし | KIR を書くだけ(`corpus.rs:77`)。走れば件数を eprintln する(`corpus.rs:111`) |
| 19 | `crates/kir/tests/roundtrip.rs:24` | corpus_roundtrip | KIR_CORPUS_DIR | なし | 使わない(Diktor が書いた `.kir` と `.kirt` の組の置き場) |

内訳は KELEUT_DIKTOR 13 件、KELEUT_FRONT_DIKTOR 4 件、KIR_CORPUS_DIR 2 件。19 件のどれも `cfg(feature = "llvm")` の下に無いので、`--no-default-features` でも 19 件である。レビューの「19 件」(`doc/log/261210-1-review.md:212`)と一致する。

### 1.2 19 件に数えていない、似た形のもの

| ファイル:行 | 試験 | 条件 | 振る舞い |
| --- | --- | --- | --- |
| `crates/kir/tests/depth.rs:137` | stack_probe | KIR_STACK_PROBE が無い | 黙って return。これは測定用の入口で、オラクルの検査ではない(`depth.rs:130-134` の説明)。数えると 20 件になる |
| `crates/keleut-cli/tests/run_cmd.rs:931` | 下げた_kir_の入れ子の限度は_kel_で_1_kir_で_65_になる | KELEUT_DIKTOR が無い | 試験は走り、`--frontend diktor` の部分だけ黙って省く |
| `crates/keleut-cli/tests/kir_cmd.rs:206` | tables_は_diktor_と一致する | KELEUT_DIKTOR が無い | 試験は走り、`diktor --dump-ir-tables` との比較だけ黙って省く |
| `crates/kir/tests/verify.rs:328`(呼び出しは `verify.rs:376`、`verify.rs:392`) | 変異させた KIR の検証 | KIR_DIKTOR が無い | `diktor_run_ir` が `None` を返し、Diktor が同じ入力を拒むことの確認だけ黙って省く |

### 1.3 Node が無いと return する試験(`wasm_cmd.rs`、23 件すべて)

`have_node()` は `$KELEUT_NODE`(無ければ `node`)に `--version` を渡して成功するかだけを見る(`wasm_cmd.rs:24-35`)。版は見ない。
`wasm_cmd.rs` の `#[test]` は 23 件で、23 件とも `have_node()` を調べる。

- `eprintln!("node がないので飛ばす")` を出して return: 4 件(`wasm_cmd.rs:81-84`、`110-113`、`166-169`、`209-212`)。
- 黙って return: 19 件(`wasm_cmd.rs:329`、`384`、`452`、`562`、`628`、`660`、`682`、`714`、`773`、`910`、`959`(cfg llvm)、`1011`、`1048`、`1081`、`1160`、`1285`、`1300`、`1381`、`1447`)。うち 7 件は 1.1 節の 1〜7 で、先に KELEUT_DIKTOR を見る。

eprintln の 4 件も、標準の試験ハーネスは通った試験の出力を捕捉するので、`-- --nocapture` を付けない限り画面に出ない(libtest の一般的な挙動。この環境では確かめていない)。つまり今の 4 件も事実上は黙っている。

Node が古いとき: `have_node()` は通るので試験は本体に入る。ホストは版が足りなければ `keleut: 内部エラー: Node … 以上が必要です` と書いて 70 で終わる(`host/keleut-host.mjs:369`、`850-853`)。したがって古い Node では Wasm の試験の大半が、終了コード 70 との不一致で落ちる(省かれない。コードからの読みで、実行はしていない)。
Node を起動できないとき: `keleut run --backend wasm` は `node を起動できません` と書いて 70(`crates/keleut-wasm/src/launch.rs:419-432`)。
Worker を作れないとき: ホストは `keleut: 内部エラー: 実行スレッドを作れません(N MiB のスタック): …` と書いて 70(`host/keleut-host.mjs:874-884`)。`keleut run` は 0、3、4、70、74 以外の終了とシグナルを 70 にまとめる(`launch.rs:372-389`)ので、`--backend wasm` から 1 が出ることはない。

ほかの crate の試験は Node を使わない。`crates/keleut-rtcore/tests/wasm_check.mjs` は手で走らせる台本で、cargo の試験からは起動されない(`rtcore/README.md:46`、`crates/keleut-rtcore/tests/libm.rs:1`)。

### 1.4 `ulimit -v` の固定値に頼る試験

cargo の試験(`--no-default-features` で走るもの):

| ファイル:行 | 試験 | 上限(KiB) | 期待 | 境界についての記述 |
| --- | --- | --- | --- | --- |
| `keleut-cli/tests/repl_cmd.rs:381-401` | 資源の不足でセッションを_70_で終える | 524,288 | 70、stdout 空、stderr が `keleut: ` で始まる | 「フロントエンドのスレッドを縮めないので作れない」(`repl_cmd.rs:376-378`)。境界の実測値は書いていない |
| `keleut-cli/tests/run_cmd.rs:742-760` | 構造的な_eq_が移るスレッドを作れなければ_cancel_節が走り_3_になる_interp | 650,000 | 3、`before\ncancel\n`、`実行時エラー: メモリ不足です` | 「リリースビルドでは interp は 725,000 まで 3、750,000 で 0」(`run_cmd.rs:737-740`)。ビルドの種類(LLVM の有無)を書いていない |
| `keleut-cli/tests/run_cmd.rs:853-872` | 仮想メモリの上限の下で型検査の確保が尽きれば限度の行と_1_になる | 524,288 | 1、固定の限度の行 | 記述なし |
| `keleut-cli/tests/run_cmd.rs:669-711` | 仮想メモリの上限の下でも_kir_の入力は実行のスレッドを縮めて走る | 1,000,000 と 1,100,000 | 0 と出力 | 16 万宣言は 930,000 以上で 0、920,000 で 3(`run_cmd.rs:683-686`) |
| `keleut-cli/tests/run_cmd.rs:216-236` | 既定のフロントエンドは_rust_で_diktor_も選べる(の一部、リリースビルドだけ) | 524,288 | 0 と `3\n` | LLVM の有無で通り方が違うと書いてある(`run_cmd.rs:213-215`) |
| `keleut-cli/tests/oom_cmd.rs:713-734` | 深い再帰の後の回収で塊を返し仮想メモリの上限に収まる | llvm 720,000 / なし 500,000(`oom_cmd.rs:721`) | 0 と `17000000\n` | ビルド 4 種の実測の表(`oom_cmd.rs:699-711`)。「マシンとアロケータで変動する」と明記 |
| `keleut-cli/tests/repl_cmd.rs:564-575` | 仮想メモリの上限の下でも実行と下ろしのスレッドを縮めて続ける | 1,000,000 | 0 | 600,000 以上で 0、500,000 で 1(`repl_cmd.rs:561-563`) |
| `keleut-cli/tests/repl_cmd.rs:585-625` | 実行時エラーで止まった入力の値は回収する | 自己較正(二分探索で最小の上限を探し 160 MiB を足す、`repl_cmd.rs:602-614`) | 0 | 固定値に頼らない唯一の例 |
| `keleut-cli/tests/kir_cmd.rs:155-176` | dis_はテキストを流しながら書く | 3,000,000 | 0 | 余裕が大きい |
| `keleut-cli/tests/emit_kir_cmd.rs:198-224` | 深いプログラムのテキストを流しながら書く | 1,500,000 | 0 | 余裕が大きい |
| `keleut-cli/tests/wasm_cmd.rs:680-707` | 仮想メモリの上限の下でも止まったままにならない | 2,097,152 と 8,388,608 | 70、0 か 70 | 8 GiB は環境によるので 70 も許す、と既に緩めてある(`wasm_cmd.rs:687-689`) |

`cfg(feature = "llvm")` の下にあり、レビューの構成では走らないもの: `run_cmd.rs:713-731`(jit-only、1,000,000)、`run_cmd.rs:764-768`(eq-hop の jit 版、650,000)、`jit_cmd.rs:104-`(524,288、`bash` を直接起動、デバッグビルドでは `ignore`)。

`ulimit` を使わないが環境に頼るもの: `wasm_cmd.rs:658-678`「取れないスタックの深さの限度は_70_になる」は `--max-depth 100000000` のスタックをどの環境でも確保できないことを前提にする(メモリの大きいマシンや overcommit の設定によっては確保できるはず、という推測)。

`crates/*/src` の中の単体試験には、環境変数で早く戻るものも `ulimit` を使うものも無い(grep で、試験の外の `KELEUT_*` と kconform の `KCONFORM_*` の読み取りだけが当たる)。`keleut-rt/tests/alloc_wrap.rs`、`kir/tests/depth.rs`、`keleut-lir/tests/deep.rs` にも `ulimit` や GiB 単位のスタックの指定は無い(grep で 0 件。本文は読んでいない)。

cargo の外(kconform が走らせる cram): `conformance/gc/gc.t:36`、`:52`(524,288)、`:115`(1,048,576)、`conformance/oom/shape.t:31`(524,288)。Wasm のペアでは 512 MiB の制限のコマンドを実行しない(`crates/kconform/src/shim.rs:833`)。

### 1.5 注入(`KELEUT_TEST_ALLOC_FAIL`)との対応

注入の場所は 11 種類で、すべて「確保」である(`crates/keleut-rt/src/alloc.rs:137-159`)。スレッドを作れないことを注入する場所は無い。

| `ulimit` の試験 | 同じ経路を注入で確かめる試験 | 対応 |
| --- | --- | --- |
| 型検査の確保が尽きれば限度の行と_1(`run_cmd.rs:853`) | 変換の役割の確保の失敗は_kel_で_1_kir_で_65_になる(`run_cmd.rs:783-830`、`conv:check:hard:0` が同じ固定の行) | あり。`ulimit` の側は「実 OS の失敗でも同じ」を見る役 |
| 深い再帰の後の回収で塊を返し…(`oom_cmd.rs:713`) | なし(失敗させる試験ではなく、使用量が減ることを見る試験) | 注入では代えられない |
| conformance/oom/shape.t(V240) | 形の表を広げられなくても_cancel_節が走る_interp ほか(`oom_cmd.rs:521-543`)、Wasm は `KELEUT_TEST_WASM_MEM_GROW`(`wasm_cmd.rs:1445-`) | あり |
| eq-hop でスレッドを作れない(`run_cmd.rs:742`) | なし | スレッド作成(`crates/keleut-interp/src/interp.rs:407-411`)に注入の入口が無い |
| repl でフロントエンドのスレッドを作れない(`repl_cmd.rs:381`) | なし | 同上(`crates/keleut-front/src/types/check.rs:184-187`) |
| スレッドを縮めて走る(`run_cmd.rs:669`、`repl_cmd.rs:564`、`run_cmd.rs:216`) | なし | 同上 |
| Wasm の Worker を作れない(`wasm_cmd.rs:680` の 2 GiB) | なし | ホストに注入の入口が無い |

### 1.6 `#[ignore]` と cfg で外している試験

- `#[ignore]`: 無条件のものは無い。条件付きが 2 件で、どちらも `jit_cmd.rs`(ファイル全体が `#![cfg(feature = "llvm")]`、`jit_cmd.rs:10`)。`jit_cmd.rs:105-108`「仮想メモリの上限の下で既定と段の設定のどれでも完走する」と `jit_cmd.rs:177-180`「翻訳の途中で実行が終われば翻訳を待たない」が、デバッグビルドでだけ `ignore`(理由の文字列つき)。
- ファイル全体が `cfg(feature = "llvm")`: `keleut-cli/tests/jit_cmd.rs:10`、`keleut-llvm/tests/small_stack.rs:10`、`codegen.rs:4`、`tier_alt.rs:19`。
- 試験ごとの `cfg(feature = "llvm")`: `oom_cmd.rs` の 14 件(`_jit` 版など。`oom_cmd.rs:166`〜`659` の 16 か所のうち補助関数が 2)、`run_cmd.rs:713`、`run_cmd.rs:764`、`wasm_cmd.rs:956`。
- `cfg(target_os = "linux")`: `repl_cmd.rs:564`、`585`(と補助 `544`)、`emit_kir_cmd.rs:155`、`198`。
- 試験の中の実行時の分岐: `run_cmd.rs:216`(`cfg!(debug_assertions)` ならリリース専用の部分を黙って省く)、`run_cmd.rs:662-666`(`EQ_DEPTH` をデバッグで下げる)。

## 2. レビューの 4 群の推定

### 2.1 第一群(シェルの診断の 1 件)

`crates/kconform/tests/selfcheck.rs:137-145` の `command not found` などの Bash の文言とみる。別の題(dash)の担当で、ここでは扱わない。

### 2.2 (ii) 固定の仮想メモリ上限の 2 件(推定)

レビューの構成は `--release --no-default-features` である(`doc/log/261210-1-review.md:207`)。AGENTS.md の必須の検査は `cargo test --no-default-features`(デバッグ)と `cargo test`(LLVM つき)で、「LLVM なしのリリース」は所有者の検査に無い組み合わせである。これが 2 件の共通の原因とみる。

**消去による絞り込み**

- `ulimit` の下で 70 を期待する試験は、`--no-default-features` では `repl_cmd.rs:381` と `wasm_cmd.rs:680` の 2 件だけである(試験の中の `Some(70)` と `&[70]` は `repl_cmd.rs:397`、`run_cmd.rs:395`、`wasm_cmd.rs:672`、`wasm_cmd.rs:690` の 4 か所で、`run_cmd.rs:395` と `wasm_cmd.rs:672` は `ulimit` を使わない)。`keleut run --backend wasm` は 0、3、4、70、74 以外を 70 にまとめる(`launch.rs:372-389`)ので、`wasm_cmd.rs:680` から 1 は出ない。したがって「70 ではなく 1」は `repl_cmd.rs:381` しか残らない。
- `wasm_cmd.rs:680` は「正常終了した件」の候補としても外す。2 GiB では Worker(1,656 MiB)を作れず 70 になる(実測: LLVM つきリリースで `keleut: 内部エラー: 実行スレッドを作れません(1656 MiB のスタック): EAGAIN`、終了コード 70。AGENTS.md の `--backend wasm` の説明にも同じ記録がある)。Node は別のプロセスなので、LLVM の有無で境界は動かない。なお、この実測から、EAGAIN は `new Worker` の同期の例外として届き、`host/keleut-host.mjs:881-883` の文言になることが分かる。

**70 ではなく 1 になった件 → `repl_cmd.rs:381`「資源の不足でセッションを_70_で終える」(確度は高い、ただし推測)**

- `keleut repl` のフロントエンドのスレッドは、8 GiB で作れなければ `stack_for_nest(max_nest)` のサイズで作り直す(`crates/keleut-front/src/types/check.rs:171-180`)。リリースビルドでは 200,000 × 2 KiB + 64 MiB = 465,536 KiB、デバッグビルドでは 200,000 × 32 KiB + 64 MiB = 約 6.17 GiB である(`check.rs:89-93`、`check.rs:101`、`keleut-front/src/parser.rs:394`)。
- したがってデバッグビルドでは 524,288 KiB で必ず作れず 70 になる。リリースビルドでは「462,500 KiB + プロセスのほかの占有」が 524,288 を超えるかどうかで決まる。
- 実測(LLVM つきリリース、`printf '1 + 1\n' | sh -c 'ulimit -v V; exec keleut repl --no-prelude'`): 250,000〜650,000 は 70(`フロントエンドのスレッドを作れません`)、700,000 は 3(`実行時エラー: メモリ不足です`)、750,000 と 800,000 は 1(`処理系の限度: KIR の処理のスレッドを作れません`)、900,000 は 1(`LIR への変換のスレッドを作れません`)、1,000,000〜5,000,000 は 0、9,000,000 は 1(`LIR への変換のスレッドを作れません`)。150,000 は共有ライブラリを読めず 127。
- LLVM つきの境界は 650,000 と 700,000 の間にある。`libLLVM.so.22.1` は 171 MB のファイルで(`ls -lL` の実測)、LLVM なしのビルドはその分だけ占有が小さい。境界が 170 MB ほど下がれば 480,000〜530,000 になり、524,288 はその上か際になる(推測)。境界を越えるとフロントエンドのスレッドは作れ、後の段(KIR の処理か LIR への変換のスレッド)が `処理系の限度` の行で 1 になる。レビューの「期待した段階と別の段階で失敗し、70 ではなく 1」と合う。
- 上の 9,000,000 KiB で 1 になる実測は、この件とは別の気になる点である(e の 6)。

**不足を誘えず正常終了した件 → `run_cmd.rs:760`「…_3_になる_interp」(確度は中、推測)**

- 上限 650,000 KiB に対し、LLVM つきリリースの境界は 725,000(3)と 750,000(0)の間である(`run_cmd.rs:739`。実測でも 650,000 と 725,000 は終了コード 3、stdout `before`、`cancel`、stderr `実行時エラー: メモリ不足です`、750,000 と 820,000 は終了コード 0、stdout `before`、`true`)。余裕は 75〜100 MB しかなく、LLVM なしで占有が約 170 MB 減れば 650,000 でスレッドを作れて 0 になる(推測)。
- もう 1 つの候補「型検査の確保が尽きれば限度の行と_1」(`run_cmd.rs:853`)は、実測(LLVM つきリリース、`func_chain_source(3000)` 相当の入力)で 524,288 と 1,500,000 は終了コード 1 と固定の限度の行、4,000,000 は終了コード 0 と `before`、`3000` だった(700,000 と 900,000 も限度の行だったが、終了コードは取り損ねた)。境界は 1.5 GB より上で余裕が大きいので、こちらが 0 になった可能性は低い。

### 2.3 (iii) Worker の大きいスタックの 2 件(式から特定)

スタックは `(L + R) × B_prog + 32 MiB`、`R = max(1024, L / 64)`、Worker には MiB に切り上げて 64 MiB を足した値を渡す(`host/keleut-host.mjs:866-871`)。試験ごとに計算すると次のとおり。

| 試験(ファイル:行) | L | B_prog | スタック | stackSizeMb |
| --- | --- | --- | --- | --- |
| return_節の鎖が重なっても既定の限度の内側で_interp_と同じ(`wasm_cmd.rs:1284-1296`、r = 6) | 1,048,576 | 10,432 | 10.38 GiB | 10,691 |
| worker_のスタックは_stack_cap_で切る(`wasm_cmd.rs:1080-1129`) | 6,000,000 | 2,896 | 16 GiB(STACK_CAP) | 16,448(`wasm_cmd.rs:1102-1105`) |
| return_節が重なっても既定の限度の内側で_interp_と同じ(`wasm_cmd.rs:1159-1181`、r = 1) | 1,048,576 | 2,752 | 2.76 GiB | 2,891 |
| cancel_節と_n_の節が交互に…(`wasm_cmd.rs:1380-1393`) | 300,000 | 14,160 | 4.05 GiB | 4,211 |
| n_の節の鎖が…(`wasm_cmd.rs:1299-1313`) | 400,000 | 10,432 | 3.98 GiB | 4,138 |
| worker_の経路のスタックは_b_prog_で決まる(`wasm_cmd.rs:1010-1043`) | 600,000 | 2,896 | 1.67 GiB | 1,779(`wasm_cmd.rs:1038`) |

「約 10.4 GiB」は 1 行目、「16 GiB 超」は 2 行目に当たる。4 GiB 台までは通り 10 GiB 台から落ちたことになるので、レビューの環境は 1 回のマッピングに 4〜10 GiB の間の上限があった(物理メモリとスワップの合計がその程度で、overcommit の既定の判定に掛かった、またはコンテナのメモリ制限)と推測する。
`crates/keleut-wasm/src/lib.rs:416` には「1 台のマシンでの実測では 16,448 と 32,000 の Worker を作れ、64,000 は作れなかった」とあり、作れるかどうかがマシンによることは既に記録されている。

### 2.4 (iv) 循環カインドの 1 件

`crates/keleut-front/tests/types.rs:186-194`「循環したカインドは処理系の限度で止まる」。`check(.., true)` を試験のプロセスの中で呼び、8 GiB のスタックを使い切って限度の診断になるのを待つ。使った分だけ実メモリを使う(`check.rs:103-108`)ので、メモリの小さい環境では OOM キラーに殺される(推測)。直し方(occurs check)は題 kind-occurs の担当で、直れば試験の期待は型エラーに変わり、SIGKILL の原因も消える。この題では手を入れない。

## 3. 直し方の案

### 3.1 黙って通る試験を見えるようにする

| 案 | 内容 | 利点 | 欠点 |
| --- | --- | --- | --- |
| A | 共通の関数 `oracle("KELEUT_DIKTOR")` を作り、無ければ理由を 1 行出して `None` を返す。出力は `eprintln!` ではなく `std::io::stderr()` への直接の書き込みにする | 変更が小さい。`--nocapture` なしでも見える(libtest が捕捉するのは print 系のマクロだけ、という一般的な挙動に頼る。実装のときに確かめる) | Cargo の集計(`N passed`)は変わらない。行が試験の進行の行に混ざる |
| B | A に加え、`KELEUT_REQUIRE_ORACLE=1` のときは無ければ `panic!` する | 「全部走ったこと」を終了コードで保証できる。所有者の受け入れの手順と CI に 1 語足すだけ | 変数を増やす。AGENTS.md に書く必要がある |
| C | crate ごとに「外部の検査を N 件省いた」と出すまとめの試験を 1 件足す | 一覧が 1 か所に出る | 試験のバイナリをまたげない。省く試験の一覧を手で二重に持つことになり、ずれる |
| D | `build.rs` でビルド時の環境変数から cfg を作り、`#[cfg_attr(not(has_diktor), ignore = "KELEUT_DIKTOR がない")]` にする | Cargo の集計に `N ignored` と理由が出る。標準の仕組みだけで最も正直 | 5 つの crate に `build.rs`(`keleut-cli` には無い)と `rerun-if-env-changed`、`rustc-check-cfg` が要る。ビルド時と実行時で環境が違うと食い違う。途中だけ省く 3 件(1.2 節)には使えない |
| E | Diktor を KIR の書き手としてしか使わない試験を `keleut emit-kir`(`CARGO_BIN_EXE_keleut`)に替える | 環境変数が要らなくなり、どの環境でも本体が走る。1.1 節の 1〜8 の 8 件が対象で、19 件が 11 件に減る | Diktor が書いた KIR でバックエンドを試す、という元の意図が変わる(KIR はコーパス全件でバイト一致なので実質は同じ)。8 は `--frontend diktor` の経路の唯一の深い再帰の試験かもしれず、替えるなら `--frontend rust` 版を足して Diktor 版は残す方が安全 |
| F | `libtest-mimic` などの独自ハーネスで実行時の skip を出す | 集計に `ignored` が実行時に出る | 依存が増える(版は固定の方針)。全試験ファイルの形が変わる |

変わるファイル(A + B): `crates/keleut-cli/tests/{wasm_cmd,run_cmd,repl_cmd,kir_cmd}.rs`、`crates/keleut-front/tests/{emit,front,types}.rs`、`crates/keleut-lir/tests/corpus.rs`、`crates/keleut-wasm/tests/corpus.rs`、`crates/kir/tests/{roundtrip,verify}.rs`。試験のファイルは crate ごとに別のバイナリなので、共通の関数は各ファイルに数行ずつ写すか、`tests/common/mod.rs` を crate ごとに置く(`kir/tests/common` と `keleut-rtcore/tests/common` は既にある)。

Node についても同じ関数の形にそろえる: `have_node()` を `node_or_skip()` にし、19 件の黙った return と 4 件の eprintln を同じ 1 行にする。`KELEUT_REQUIRE_ORACLE=1`(名前は `KELEUT_REQUIRE_EXTERNAL` の方が合うかもしれない)では Node が無いことも失敗にする。

### 3.2 資源の固定値に頼る試験(試験ごと)

| 試験 | 案 | 変わるファイル |
| --- | --- | --- |
| `repl_cmd.rs:381`(70 を期待) | 案 1: 上限を 300,000 KiB に下げる。リリースの作り直しのサイズ(465,536 KiB)より小さいので、どのビルドでもフロントエンドのスレッドは作れない。LLVM つきリリースの実測で 250,000 と 300,000 は 70。LLVM つきデバッグでプロセスが起動できるかは未確認なので、`cfg!` で値を分けるか実装のときに測る。案 2: スレッド作成の失敗を注入する入口を足す(下の「注入の入口」) | 案 1 は `repl_cmd.rs` だけ |
| `run_cmd.rs:742`(eq-hop、3 を期待。jit 版 `run_cmd.rs:764` も同じ関数) | 案 1: `repl_cmd.rs:602-614` と同じ自己較正にする(同じ入力が 0 で終わる最小の上限を二分探索し、そこから一定量を引いた上限で 3 と `cancel` を確かめる。0 と 3 の間に別の結果の帯があるかは未測定)。案 2: `oom_cmd.rs:721` と同じく `cfg!(feature = "llvm")` で値を分ける(マシンの差は残る)。案 3: スレッド作成の失敗の注入に置き換え、`ulimit` 版は「3 か 0 のどちらかで、70 や 134 にならない」に緩める | `run_cmd.rs`。案 3 は `keleut-rt/src/alloc.rs`、`keleut-interp/src/interp.rs`、`keleut-cli/src/main.rs` も |
| `run_cmd.rs:853`(型検査、1 を期待) | そのまま。境界まで 1 GB 以上の余裕があり、注入版(`run_cmd.rs:783`)と役割が分かれている。コメントに実測の境界を書き足す | `run_cmd.rs`(コメントだけ) |
| `oom_cmd.rs:713`、`run_cmd.rs:669`、`run_cmd.rs:216`、`repl_cmd.rs:564`(0 を期待) | 今回は値を変えない。レビューは試験の名前を挙げていないが、2.2 節の推定では落ちた 2 件に入らない。コメントに「どのビルドで測った値か」をそろえて書く | コメントだけ |
| `wasm_cmd.rs:1284`(10,691 MiB)と `wasm_cmd.rs:1080`(16,448 MiB) | 案 1: 試験の前に、同じ `stackSizeMb` の空の Worker を Node で作れるかを確かめる補助関数を置き、作れなければ理由を出して省く(3.1 の関数と同じ出し方、`KELEUT_REQUIRE_ORACLE=1` なら失敗)。案 2: 実行後に stderr の `実行スレッドを作れません(` を見て省く(本物の退行で同じ文言が出ても省いてしまうので案 1 より弱い)。案 3: `wasm_cmd.rs:1080` は「16,448 と統計に出ること」だけを見る部分と「実際に走ること」を分け、前者は `keleut build` の出力と統計の行だけで確かめる(実行しない。`wasm_cmd.rs:1124-1128` は既にビルドだけで確かめている) | `wasm_cmd.rs` |
| `wasm_cmd.rs:680`(2 GiB で 70) | 今回は変えない(2.2 節の推定では落ちた 2 件に入らない)。8 GiB の側は既に 0 か 70 を許している | なし |

注入の入口(スレッド作成): `KELEUT_TEST_ALLOC_FAIL` の `SITE` に `thread`(または役割ごとに `front_thread`、`eq_thread`)を足し、`std::thread::Builder::spawn_scoped` の直前で「失敗させる」と答えたら `EAGAIN` 相当の `Err` として扱う。対象は `keleut-front/src/types/check.rs:184`、`keleut-front/src/lib.rs:95`、`kir/src/lib.rs:185`、`:239`、`keleut-lir/src/lib.rs:144`、`keleut-interp/src/lib.rs:249`、`keleut-interp/src/interp.rs:407`、`keleut-cli/src/repl_cmd.rs:522-525`。スレッドを作れないときの扱いは `RLIMIT_AS` が有限かどうかで分かれる(`interp.rs:429-436`: 無限なら内部エラー 70、有限ならメモリ不足)ので、注入のときにどちらの枝を通すかを決める必要がある。`kir` と `keleut-front` は `keleut-rt` に依存していない(`keleut-front/Cargo.toml:9-10`)ので、注入の判定をどこに置くかの設計が要る。変更が広いので今回の範囲には入れないことを勧める。

### 3.3 範囲の推奨

今回やる:

1. 3.1 の A + B(理由を出す共通の関数と `KELEUT_REQUIRE_ORACLE`)。1.1 節の 19 件、1.2 節の 3 件(途中だけ省くもの)、1.3 節の Node の 23 件。`stack_probe` は測定用なので、試験の名前か説明でそう分かるようにするだけにする。
2. 3.1 の E を 1.1 節の 1〜7(`wasm_cmd.rs` の 7 件)に適用する。8(`run_cmd.rs:152`)は Rust のフロントエンド版を足し、Diktor 版は残す。17 と 18(コーパスの変換)は Diktor 版のままにする(コーパスには Diktor だけが受け付ける、または既知の差分のある入力が混ざりうるので、置き換えると対象の集合が変わる)。
3. 3.2 の `repl_cmd.rs:381` は案 1(値を下げる)、`run_cmd.rs:742` は案 1(自己較正)。自己較正が安定しなければ案 2(cfg で値を分ける)に落とす。
4. 3.2 の Worker の 2 件は案 1(作れるかを先に確かめて省く)と案 3(統計だけの確認を実行から分ける)。
5. AGENTS.md に、`--release --no-default-features` の組み合わせと `KELEUT_REQUIRE_ORACLE` を書く。

残す: スレッド作成の失敗の注入(3.2 の入口)、D(ビルド時 cfg の `ignore`)、F(独自ハーネス)、conformance の cram の `ulimit` 値(`gc.t`、`oom/shape.t`。kconform の側で、レビューでは落ちていない)、Wasm のスタックの予約に頼る設計そのもの(レビュー 3.3、`doc/log/261210-1-review.md:187`)。

## 4. 直すと変わる診断・期待出力・試験

- 処理系の診断と終了コード: 変わらない(試験と、案によっては試験用の環境変数だけ)。スレッド作成の注入を入れる場合だけ `keleut: テスト: SITE の確保を失敗させました` の系統の行が増える。
- `diktor/test/*.t`: 変わらない。
- `rustkeleut/conformance/`: 変わらない。`known-diffs.toml` に環境変数の名前は出てこない(grep で 0 件)。
- cargo の試験: 3.1 と 3.2 に挙げたファイル。試験の件数は、E で Rust のフロントエンド版を足す分(`run_cmd.rs` に 1 件)と、Worker の統計だけの確認を分ける分だけ増える。
- `doc/LangSpec.md`、`doc/IRSpec.md`、`rustkeleut/doc/lir.md`、`doc/sample.kel`: 環境変数の名前(KELEUT_DIKTOR、KELEUT_FRONT_DIKTOR、KIR_DIKTOR、KIR_CORPUS_DIR、KELEUT_FRONT_CORPUS、KELEUT_NODE)は 1 件も出てこない(grep で 0 件)。処理系の振る舞いを変えないので、IRSpec 1 節の `ulimit` の下の終了コードの記述も変えない。
- `AGENTS.md`: 次の文が対象になる。`Set KELEUT_DIKTOR for …` の 4 か所(37 行目の `cargo test -p keleut-lir`、39 行目の `run_cmd`、40 行目の `keleut-wasm` と `wasm_cmd`、43 行目の `repl_cmd`)、38 行目の `KELEUT_FRONT_DIKTOR`、`cargo test -p kir` の `KIR_CORPUS_DIR` と `KIR_DIKTOR` の文。E を入れると 40 行目の「`wasm_cmd` to compare the large-frame and many-block cases with the interpreter」は環境変数が不要になるので書き直す。`KELEUT_REQUIRE_ORACLE` の説明を「Testing Guidelines」に足す。「the checks every change must pass」の一覧に `--release --no-default-features` を足すかは所有者の判断(e の 2)。
- `rustkeleut/conformance/README.md:103`、`:319`: kconform の `KELEUT_DIKTOR` の説明で、変わらない。
- `rustkeleut/rtcore/README.md`: 変わらない。

## 5. 足すべき試験

1. 共通の関数そのものの試験: 環境変数が無いとき理由の行を出して `None`、`KELEUT_REQUIRE_ORACLE=1` で無いとき失敗、を子プロセスで確かめる(`keleut-cli` の試験 1 件。試験のバイナリ自身を `--exact` で起動し直す形か、関数を純粋な部分と出力に分けて純粋な部分だけ試す形)。
2. `repl_cmd.rs:381` の下げた上限で、stderr が `keleut: フロントエンドのスレッドを作れません` で始まることまで確かめる(今は `keleut: ` だけ。段が違えば落ちるようにする。文言の後ろの OS のエラーは比べない)。
3. eq-hop の自己較正版では、較正で見つけた上限と使った上限を失敗時のメッセージに入れる。
4. Worker の前提の確認の補助関数: 小さい `stackSizeMb`(たとえば 64)では必ず「作れる」と答えること。
5. `run_cmd.rs:152` の Rust のフロントエンド版(深さ 1,048,566 は走り 1,048,577 は限度で 3)。
6. (注入の入口を入れる場合)フロントエンド、KIR、LIR、実行、Eq の各スレッドについて、作れないときの終了コードと行を注入で確かめる試験。

## 6. 判断が分かれる点(所有者に問うこと)

1. 外部の道具が無いときの既定を「理由を出して通す」のままにするか、「失敗にして、省くときに `KELEUT_SKIP_ORACLE=1` を要求する」に逆転させるか。レビューの指摘(ok に見える)に最も強く応えるのは逆転だが、Diktor を用意していない人の `cargo test` が既定で落ちる。
2. `cargo test --release --no-default-features` を必須の検査に足すか。足さないなら、資源の上限の試験は「デバッグと LLVM つき」だけで境界を測ればよいが、今回と同じ報告がまた来る。
3. Diktor を KIR の書き手としてしか使わない試験を keleut-front に替えてよいか(E)。「バックエンドの試験は Diktor の KIR で行う」という方針があるなら、替えずに A + B だけにする。
4. Worker を作れない環境で 2 件を「省く」でよいか、「落ちる」のままにして前提(必要なメモリ)を文書に書くか。省くと、STACK_CAP の経路を実際に走らせる試験がその環境では 1 件も残らない。
5. スレッド作成の失敗の注入を今回入れるか。入れれば eq-hop と repl の 70 を固定値なしで確かめられるが、`kir` と `keleut-front` に試験用の入口が入る。
6. 実測で、`ulimit -v 9000000` の `keleut repl --no-prelude` が `LIR への変換のスレッドを作れません(37550080 バイトのスタック)` で 1 になった(1,000,000〜5,000,000 では 0)。上限を上げると失敗するのは、フロントエンドのスレッドが 8 GiB で作れてしまい残りが足りなくなるためとみる(推測)。仕様どおりか、直すべきかを別件として判断してほしい。レビューの指摘には無い。

## 7. 危険と落とし穴

- `eprintln!` は通った試験では捕捉されて見えない。理由の行を見せるには捕捉されない書き方が要る。逆に、捕捉されない行は `--test-threads` が 2 以上だと進行の行に混ざるので、1 行で完結させ、試験の名前を入れる。
- `KELEUT_REQUIRE_ORACLE=1` を付けると、`KIR_CORPUS_DIR` や `KELEUT_FRONT_DIKTOR` のように別々の変数をすべて設定しないと落ちる。変数は 4 系統(KELEUT_DIKTOR、KELEUT_FRONT_DIKTOR、KIR_DIKTOR、KIR_CORPUS_DIR)あり、同じ Diktor を 3 つの名前で渡すことになる。この機会に `KELEUT_DIKTOR` に寄せる(ほかは別名として残す)かを決めないと、手順が長くなる。
- `run_cmd.rs:178-208` は「Diktor を起動できない環境」を自分で作る試験で、`KELEUT_DIKTOR` を存在しないパスに向ける。共通の関数が「変数がある = 使える」とみなすと、この種の試験と混ざる。関数は変数の有無だけを見て、起動できなければ従来どおり失敗させる。
- 自己較正(二分探索)は `keleut` を 10 回前後起動する。eq-hop は 1 回が重い(深さ 20 万)ので、試験の時間が延びる。探索の刻みを粗く(64 MiB)する。0 と 3 の間に 70 や 1 の帯があると探索が誤るので、実装の前に帯を測る(repl では 70 → 3 → 1 → 0 と 4 つの帯があった)。
- 上限を下げすぎるとプロセスが起動できない(LLVM つきリリースで 150,000 KiB は `libLLVM.so` を読めず 127)。デバッグビルドは実行ファイルが大きい(73 MB)ので、下限はビルドごとに違う。
- Worker を作れるかの確認は、実際に大きいマッピングを予約する。予約だけなら実メモリは使わないが、確認と本番の間に他のプロセスが資源を取れば結果が変わる。確認で作れたのに本番で作れなかったときは、省かずに失敗させる。
- `sh` が dash の環境では `ulimit -v` は使えるが、試験の中の `exec "$0" "$@"` などの書き方は POSIX の範囲に保つ。`jit_cmd.rs:119` だけは `bash` を直接起動している(LLVM つきの試験)。
- 循環カインドの入力は、`--native-stack 16m` を付けずに走らせるとホストが落ちる。この題の作業では走らせない(この調査でも走らせていない)。
- ここに書いた LLVM なしのビルドの境界は、LLVM つきの実測から `libLLVM.so` の大きさを引いた推測である。計画の実施の最初に、`cargo build --release --no-default-features` のバイナリで repl の 70 と eq-hop の境界を測り直すこと。
