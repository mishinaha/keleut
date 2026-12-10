# sh-portability: レビュー 4.2、4.3 のシェル依存の調査

調査した版は、親 4273385、diktor 2d49d84 である。コードは変更していない。
一時ファイルは `doc/log/261210-2-spike/probe/sh-portability/` に置いた(`sim.py`、`oct.py` と、その出力の `.kel`)。

## 0. 先に読む注意

- この機械の `/bin/sh` は bash である(`ls -l /bin/sh` が `/bin/sh -> bash`)。dash、busybox、ash、ksh、mksh、posh、yash はどれも入っていない(`which` で確認)。したがって **dash の挙動は実測できなかった**。
- 本書で dash の挙動として書くことの根拠は、レビューの記述(doc/log/261210-1-review.md:218、234)と、リポジトリの中の記述(rustkeleut/crates/kconform/src/util.rs:134-135、198-199、rustkeleut/crates/kconform/src/runner.rs:452-453、diktor/test/via_ir_run.py:178-180)だけである。それ以外の dash の挙動(8 進表記が効くこと、`ulimit -v` があること、文言の細部)は推測で、そのつど推測と書く。
- レビューの 30 件は、dash の出力を模したファイル(`\xHH` を文字のまま書いたもの)を diktor と keleut に渡して再現した(2.2 節)。

## 1. (a) 現状の仕組み

### 1.1 sh を起動する箇所の全部

| 箇所 | 起動するもの | 中身 | POSIX 外の依存 |
|---|---|---|---|
| rustkeleut/crates/kconform/src/runner.rs:215 | `Command::new("sh")` に `main.sh` | `.t` の全コマンドを 1 つの sh で実行する(runner.rs:6-8、187-198)。各コマンドは `K.sh` に書いて `.` で読む | `.t` の中身しだい(2 節) |
| rustkeleut/crates/kconform/src/shim.rs:130 | `#!/bin/sh` の shim | `printf '\037'`(8 進)、`[ -L /proc/$$/fd/N ]`(shim.rs:133、139) | `/proc` は Linux 依存。シェルの機能は POSIX の範囲 |
| rustkeleut/crates/kconform/tests/selfcheck.rs:31、256 | `#!/bin/sh` の偽の diktor、keleut | `printf`、`case` だけ | なし |
| rustkeleut/crates/kconform/tests/selfcheck.rs:152 | kconform 経由で sh | シェル自身の診断を期待値にしている(3 節) | **bash の文言と終了コード** |
| rustkeleut/crates/keleut-cli/tests/run_cmd.rs:218、576 | `sh -c` | `ulimit -v N; exec ...` | `ulimit -v` |
| rustkeleut/crates/keleut-cli/tests/kir_cmd.rs:143 | `sh -c` | `ulimit -v N && exec ...` | `ulimit -v` |
| rustkeleut/crates/keleut-cli/tests/oom_cmd.rs:717 | `sh -c` | `ulimit -v "$1"; exec ...` | `ulimit -v` |
| rustkeleut/crates/keleut-cli/tests/repl_cmd.rs:360、383、546 | `sh -c` | `exec ... <&-`、`ulimit -v` | `ulimit -v` |
| rustkeleut/crates/keleut-cli/tests/emit_kir_cmd.rs:167、182、208 | `sh -c` | `>&-`、`ulimit -v` | `ulimit -v` |
| rustkeleut/crates/keleut-cli/tests/wasm_cmd.rs:173、189、691、796 | `sh -c` | `>&-`、`ulimit -v`、`timeout 60`、`trap '' HUP`/`INT`(wasm_cmd.rs:794-798) | `ulimit -v`、外部コマンド `timeout` |
| rustkeleut/crates/keleut-cli/tests/jit_cmd.rs:121 | **`Command::new("bash")`** `-c` | `ulimit -v 524288; exec ...` | ここだけ bash を明示している(不揃い)。feature `llvm` のときだけ(jit_cmd.rs:10) |
| rustkeleut/crates/keleut-wasm/src/launch.rs:91-99 | `keleut build` が書く `DIR/run`(`#!/bin/sh`) | `{ true 3>&1; } 2>/dev/null`、`exec node "$(dirname "$0")/main.mjs"` | POSIX の範囲。AGENTS.md:40 が「bash、`bash --posix`、`zsh --emulate sh` で試し、dash では試していない」と書いている |
| diktor/test/dune:5-9 | dune の cram | PATH の `sh`(下記) | `.t` の中身しだい |
| diktor/test/via_ir_run.py:256 | `subprocess.run(["sh", main])` | dune の cram と同じ形のスクリプト(via_ir_run.py:6-11) | `.t` の中身しだい |

- bench(rustkeleut/bench/run.py:57、146、corpus.py:45、62)は引数の列で直接起動し、シェルを通さない。rustkeleut/host の `.mjs` に `child_process` の使用は無い(grep で 0 件)。
- リポジトリに CI の設定(`.github`)は無い。

### 1.2 dune の cram は何のシェルで走るか

- dune 3.21.1(この機械の版)は、PATH から `sh` を探して起動する。無ければ `CRAM test aborted, "sh" can not be found in PATH` で止まる(~/.opam/5.2.1/.opam-switch/sources/dune.3.21.1/src/dune_rules/cram/cram_exec.ml:440-445、455-462)。
- `cram` スタンザのフィールドは `applies_to`、`alias`、`deps`、`locks`、`package`、`runtest_alias`、`timeout`、`conflict_markers`、`setup_scripts` で、シェルを選ぶフィールドは無い(同 cram_stanza.ml:76-107、`shell` の grep は 0 件)。
- したがって dune 3.21.1 では、`.t` を bash で走らせる設定は書けない。より新しい dune にシェルを選ぶ機能があるかは調べていない(要確認)。
- diktor/dune-project は `(lang dune 3.0)` と `(cram enable)` である。

### 1.3 kconform の後処理

- kconform は dash と bash の両方のスクリプト位置の接頭辞を取り除く(util.rs:129-159。単体テスト util.rs:194-199)。dune の `sanitize` と同じである。
- つまり runner は dash で走ることを想定した作りだが、`.t` と selfcheck の期待値が bash に依存している。

## 2. `.t` の POSIX 外の機能の網羅

対象は diktor/test/*.t の 68 個と rustkeleut/conformance/**/*.t の 27 個、コマンド 3,821 個である。`  $ ` 行と `  > ` の続きの行を、ヒアドキュメントの本体を除いて正規表現で数え、当たった行を目で分類した(台本は scratchpad の scan.py、scan2.py。scan.py の printf の 16 進の数 15 は正規表現が `;` で切れて 1 行落としているので、下の 16 が正しい)。

### 2.1 分類後の表

| 機能 | 実質の件数 | ファイルと行 | 備考 |
|---|---|---|---|
| `printf` の `\xHH` | **16 行、53 箇所** | diktor/test/tokens.t:448、458、463、471、483、487、491、495、499、503、507、511(12 行)、diktor/test/errloc.t:43、56、61(3 行)、diktor/test/verify_fixes.t:343(1 行) | レビュー 4.3 の原因。rustkeleut/conformance には 0 件 |
| `bash -c` と `PIPESTATUS` | 1 行 | diktor/test/verify_fixes.t:683 | bash を明示して呼ぶので sh が dash でも動く。ただし bash が入っている必要がある |
| `ulimit -v` | 4 行 | rustkeleut/conformance/gc/gc.t:36、52、115、rustkeleut/conformance/oom/shape.t:31 | POSIX の `ulimit` は `-f` だけ。dash に `-v` があるというのは推測(レビューは資源上限の試験 2 件が「別の段階で失敗」「不足を誘発できず」と書いており、`ulimit -v` 自体は効いたと読める。doc/log/261210-1-review.md:220) |
| `echo -e`/`-n`、バックスラッシュを含む `echo` の引数 | 0 | | dash の `echo` はバックスラッシュを解釈するが、該当する引数は無い |
| `[[ ]]`、`$'...'`、配列、プロセス置換、`<<<`、`&>`、`\|&`、`local`、`source`、`function`、`${v//}`、`$RANDOM` の類、`[ a == b ]` | 0 | | |
| `{a,b}` のブレース展開 | 0 | | 当たった 2 行(trailing_block.t:190、trailing_comma.t:92)は引用符の中の Keleut のソース |
| `ulimit -s` | 0 | | |
| シェル自身の診断や 126 以上の終了コードを含む期待出力(`Killed`、`Segmentation fault`、`Aborted`、`command not found`、`[127]`、`[134]`、`[137]` など) | 0 | | 期待出力の `No such file or directory` はすべて diktor 自身の文言(例 diktor/test/verify_fixes.t:340) |

誤検出として除いたもの: `printf '...\\u00e9...'` の 3 行(lexerr.t:13、string_bytes.t:23、39。`\\` は POSIX のエスケープ)、`$((o + 4))` の類(ir_run.t:228、294、299、302。POSIX の算術展開)、`$'` の 1 行(ir_emit.t:932。grep のパターンの末尾の `$` と引用符)、`>&-` と `<&-` の 8 行(POSIX)。

`printf` の書式の中のエスケープの内訳は `\n` 804、`\ddd`(8 進)69、`\x` 53、`\\` 8、`\"` 6、`\r` 5 である。`\"` の 6 箇所は二重引用符の中にあり、シェルがバックスラッシュを取り除いてから `printf` に渡す(単一引用符の中の `\"` は grep で 0 件)。POSIX に無いエスケープは `\x` だけである。

8 進表記の先例は既にある: diktor/test/run_exit.t:56、utf8_position.t:7、11、15、22(`\377`)、ir_run.t:228(`patch_kir ... '\146'`)。

外部コマンドの依存(シェルではなく道具の移植性): `grep -boa`、`head -c`、`dd`、`od`、`seq`、`timeout`、`python3`、`cksum`、`awk`、`sed`。本題の範囲外だが、BusyBox や macOS では別の問題になりうる(推測)。

### 2.2 レビューの「30 件」の再現

dash は `\xHH` を文字のまま書く(レビュー 234 行)。その出力を模したファイルを作り、各 `printf` 行の次の `diktor` コマンドを diktor と keleut(`dump tokens`、`check`、`run --backend interp`)で実行して、`.t` の期待出力と比べた(tmp-sh-portability/sim.py)。

- 16 行のうち 15 行で、期待出力と違う結果になった。diktor と keleut の結果は 16 行とも互いに一致した。
- 違わなかった 1 行は tokens.t:471 の `bomcom.kel` である。`\xef\xbb\xbf` がコメントの中にあるので、文字のままでもトークン列が変わらない。
- 15 コマンド × 2 ペア(dk と kr-ki)= 30 で、レビューの数と合う。
- 例: tokens.t:449 は `U+FEFF` の字句エラーを期待するが、`\`、`xef` などのトークン列が出る。errloc.t:44 は 1:20 の型エラーを期待するが、`1:15: 字句エラー: 不正なエスケープです` になる。verify_fixes.t:344 は字句エラーを期待するが、正常終了する。

## 3. レビュー 4.2 の cargo の試験 1 件

- rustkeleut/crates/kconform/tests/selfcheck.rs:152 の `シェルの誤りの位置と色の指定を_dune_と同じに除く` である。
- 期待値 `SHELL_MESSAGES`(selfcheck.rs:134-149)は「dune 3.21.1 の cram が promote した内容」(selfcheck.rs:132)で、sh が bash の機械で作られている。
  - `nosuchcmd_xyz: command not found` と `[127]`(selfcheck.rs:137-138)
  - `/nonexistent/dir/f: No such file or directory` と `[1]`(selfcheck.rs:140-141)
  - `cd: /nonexistent_dir_xyz: No such file or directory` と `[1]`(selfcheck.rs:145-146)
- dash の文言は、リポジトリの記述では `x: not found`(util.rs:198-199)、`cannot create ...`(runner.rs:452-453)である。終了コードも違うとレビューは書いている(doc/log/261210-1-review.md:218)。dash の `cd` の文言と各終了コードの値は実測できていない。
- selfcheck.rs のほかの試験に、シェルの文言や 126 以上の終了コードを期待するものは無い(selfcheck.rs の全体を grep で確認。`CR` の試験 selfcheck.rs:119 は `\r` と `\n` だけ)。
- keleut-cli の試験の `sh -c` は `ulimit -v`、`exec`、`>&-`、`<&-`、`trap ''` だけを使い、シェルの文言を検査しない(1.1 節の表)。

## 4. (5) 行番号を鍵にするものと、行数を変えない書き換え

### 4.1 `.t` の行番号を鍵にするもの

- known-diffs.toml: 照合は `file`(パスの末尾)と `line`(`  $ ` 行の番号)で行う(rustkeleut/crates/kconform/src/known_diffs.rs:45-47、129-141、161-162)。項目は 80 個。verify_fixes.t の項目は 4 個で、`line` は 636、632、339、668(rustkeleut/conformance/known-diffs.toml:262-263、275-276、477-478、484-485)。339 は書き換える 343 行の直前、ほかの 3 個は後ろにある。行数が変わると 3 個がずれる。tokens.t と errloc.t の項目は無い。
- rustkeleut/conformance/corpus/index.tsv: `source` の列が `ファイル名:行番号` である(index.tsv:2-3、corpus.rs:28-30)。該当 3 ファイルの項目は 65 個(tokens.t 22、verify_fixes.t 41、errloc.t 2)。行数が変わると `kconform extract-corpus --check` が落ちる。
- diktor/test/via-ir-exclude.txt: 鍵は `ファイル名:行番号`(via_ir_run.py:26-28)。該当 3 ファイルの項目は無い(grep で 0 件)。
- 文書の引用: diktor/doc/log/260919-3-sync.md:446(`test/tokens.t:447`)、260919-1-plan.md:399、447 などが行番号を引いている。記録なので直す対象ではないが、行数を保てば引用も保たれる。

### 4.2 corpus への影響

- `extract-corpus` が抜き出すのは `cat > NAME.kel <<'EOF'` の形のコマンドだけである(corpus.rs:4、46-52)。`printf` で作るファイルは corpus に入らない。
- したがって `printf` 行を同じ行の中で書き換えても、corpus の `.kel` と index.tsv は 1 バイトも変わらない(行番号が動かないため)。確認は `kconform extract-corpus --check` でできる(計画の中で実行する。本調査では走らせていない)。

### 4.3 同じ行の中で 8 進表記に書き換える

`\xHH` を 3 桁の 8 進 `\ooo` に置き換えるだけで、行数は変わらない。3 桁に固定するので、直後が数字でも読み違えない。16 行すべてについて、bash の `printf` で元の行と書き換えた行(`bash --posix`)の出力が同じバイト列になることを確かめた(tmp-sh-portability/oct.py、16 行とも一致)。dash で 8 進表記が効くことは実測できていない(POSIX の `printf` が定める表記であり、既存の `\377` の行がレビューの差分に入っていないことから、効くと推測する)。

```
tokens.t:448   $ printf '\357\273\277let x = 1\n' > bom.kel
tokens.t:458   $ printf 'let x = 1\n\357\273\277let y = 2\n' > bom2.kel
tokens.t:463   $ printf 'let x = "a\357\273\277b"\n' > bomstr.kel
tokens.t:471   $ printf 'let x = 1 // a\357\273\277b\n' > bomcom.kel
tokens.t:483   $ printf 'let x = 1 \013 2\n' > c0.kel
tokens.t:487   $ printf 'let x = 1 \177 2\n' > del.kel
tokens.t:491   $ printf 'let x = 1 \302\205 2\n' > nel.kel
tokens.t:495   $ printf 'let x = 1 \302\240 2\n' > nbsp.kel
tokens.t:499   $ printf 'let x = 1 \302\255 2\n' > shy.kel
tokens.t:503   $ printf 'let x = 1 \342\200\213 2\n' > zwsp.kel
tokens.t:507   $ printf 'let x = 1 \342\200\256 2\n' > rlo.kel
tokens.t:511   $ printf 'let x = 1 \342\201\240 2\n' > wj.kel
errloc.t:43    $ printf 'let bad = { "\343\201\202\343\201\204\343\201\206"; nosuch }\n' > mb1.kel
errloc.t:56    $ printf 'let bad = { "\343\201\202\343\201\204\343\201\206"; \302\244 }\n' > mb3.kel
errloc.t:61    $ printf 'let bad = { "abc"; \302\244 }\n' > mb4.kel
verify_fixes.t:343   $ printf 'let x = 1\n// \377\376\n' > badutf8.kel
```

## 5. (b) 直し方の案

### 案 A: runner が bash を明示して起動する

- 変わるファイル: rustkeleut/crates/kconform/src/runner.rs:215(`sh` を `bash` に。見つからなければ「bash が必要」と書いて使い方の誤りの終了コードで止まる)、runner.rs:6 の説明、rustkeleut/conformance/README.md、AGENTS.md(kconform の節に bash が要ることを足す)。
- 直るもの: kconform の 30 件と、selfcheck.rs:152(kconform が bash で走るので期待値と合う)。
- 直らないもの: dash の機械での `dune runtest`(1.2 節。dune は PATH の sh を使う)と `runtest-via-ir`(via_ir_run.py:256)。同じ 15 コマンドが落ちるはずである(推測。レビューは dune 側を走らせた結果を書いていない)。
- 変種 A1: `bash --posix` で起動する。sh として起動した bash は POSIX モードになるので、今の機械(sh = bash)の挙動との差を小さくできる。`bash` だけで起動すると POSIX モードでなくなり、dune(sh = bash の POSIX モード)と細部がずれうる(推測。どのコマンドがずれるかは測っていない)。
- 変種 A2: `sh` のまま、起動時に `sh -c "printf '\\x41'"` を 1 回試し、`A` にならなければ明示のエラーにする。`.t` を直さずに偽の差分だけを防ぐ。selfcheck.rs:152 は直らない。

### 案 B: `.t` を POSIX に書き直す

- 変わるファイル: diktor/test/tokens.t(12 行)、errloc.t(3 行)、verify_fixes.t(1 行)。4.3 節の 16 行で、期待出力の行は変えない。diktor の中でコミットし、親で版を進める。
- 直るもの: kconform の 30 件、dash の機械での `dune runtest` と `runtest-via-ir` の該当コマンド(推測)。
- 直らないもの: selfcheck.rs:152。期待値が bash の文言だからである。別に次のどれかが要る。
  - B-s1: 試験の中で sh の種類を調べ(`sh -c 'echo "${BASH_VERSION:+bash}"'`)、bash でなければ dash 用の期待値を使う。dash の期待値は dash のある機械で採る必要がある。
  - B-s2: bash でなければ試験を飛ばす(検査本体へ入らない試験が増える。レビュー 4.2 は早期 return の 19 件も指摘している。doc/log/261210-1-review.md:209)。
  - B-s3: シェルの文言に依存しない入力に替える(例: 存在しないコマンドの代わりに、位置の接頭辞だけを確かめる形)。接頭辞の除去そのものは util.rs:194-206 の単体テストが両形式を見ている。
- verify_fixes.t:683 の `bash -c` は残る(bash が入っている必要は残る)。

### 案 C: 両方

- B の 16 行に加えて、runner を A(または A1)にする。selfcheck.rs:152 は A で直り、dune 側は B で直る。

### 何がどの案で直るか

| | 4.2 selfcheck.rs:152 | 4.3 kconform の 30 件 | dash での dune runtest | dash での runtest-via-ir |
|---|---|---|---|---|
| A / A1 | 直る | 直る | 直らない | 直らない |
| A2 | 直らない | 明示のエラーになる | 直らない | 直らない |
| B | 直らない(B-s1〜s3 が別に要る) | 直る | 直る(推測) | 直る(推測) |
| C | 直る | 直る | 直る(推測) | 直る(推測) |

調査担当の見立て: B は必ず入れる(16 行、行数不変、期待出力不変、dune 側も直る唯一の案)。selfcheck は、kconform の作りが dash の接頭辞を既に扱っている(util.rs:134)ことと合わせるなら B-s1 か B-s3、手間を抑えるなら A1 である。jit_cmd.rs:121 の `bash` は `sh` にそろえられる(`ulimit -v` と `exec` だけなので。dash に `ulimit -v` があるという推測が前提)。

### 規則「RustKeleut のために diktor/test の期待を変えない」との関係

- 規則の文は AGENTS.md の Testing Guidelines の「Never change `diktor/test` expectations for RustKeleut's sake」である。
- 案 B が変えるのは `  $ ` 行だけで、作られるファイルのバイト列は同じ(4.3 節で 16 行とも確認)、期待出力の行は 1 行も変わらない。`dune promote` も要らない。
- 動機も RustKeleut ではなく、Diktor 自身の `dune runtest` が dash の機械で通ることである。
- 以上から規則には触れないと読めるが、「期待」にコマンド行を含めるかは所有者の判断である(6 節)。

## 6. (c) 直すと変わる診断・期待出力・試験・文書

- 診断と期待出力: どの案でも、diktor と keleut の診断、`.t` の期待出力の行、known-diffs.toml、corpus は変わらない。
- diktor/test/*.t: 案 B、C で 16 行のコマンド行が変わる。
- cargo の試験: selfcheck.rs:134-159(B-s1〜s3 のどれか、または A で無変更)。案 A では runner.rs の変更に合わせて、bash が無いときのエラーの試験を 1 個足す余地がある。jit_cmd.rs:121(そろえる場合)。
- rustkeleut/conformance/README.md: runner が使うシェルの記述を足す(今は記述が無い。304 行に ```` ```sh ```` の囲みがあるだけ)。
- AGENTS.md: 40 行の「not with dash」は DIR/run の話で、dash で試せば書き換えられる(この機械では試せない)。kconform の節に、必要なシェルの前提(A なら bash、B なら POSIX の sh)を 1 文足す。
- diktor/test/via_ir_run.py:11 の「1 本の sh として走る」は案 B なら無変更。
- doc/LangSpec.md、doc/IRSpec.md、rustkeleut/doc/lir.md、doc/sample.kel: 該当箇所は無い(`dash`、`bash`、`/bin/sh` の grep で、IRSpec.md:133 の `dirname` の説明だけが当たり、無関係)。
- diktor/test/sample/sample.kel: 変えない。

## 7. (d) 足すべき試験

1. `.t` の `printf` の書式に POSIX 外のエスケープが無いことを確かめる検査。置き場所の候補は kconform の cargo の試験(diktor/test と conformance の `.t` を読み、単一引用符の中の `\x`、`\u`、`\e`、`\c` を拒否する)か、diktor/tools の小さな台本。再発を防ぐのはこれである。
2. 同じ検査で `echo -e`/`-n`、バックスラッシュを含む `echo` の引数、`[[`、`$'` を拒否する(今は 0 件なので、通る状態から始められる)。
3. 案 A の場合: bash が PATH に無いとき kconform が明示のエラーで止まることの試験(selfcheck.rs:44-66 の `kconform()` は PATH を変えていないので、bash の無い PATH を渡す引数を足す必要がある)。
4. dash のある機械での確認(この機械ではできない): `dune runtest`、`kconform --pairs dk,kr-ki --suite all`、`cargo test -p kconform`、DIR/run(AGENTS.md:40)。CI が無いので、手順として記録に書くか、dash を入れた機械で 1 回走らせる。
5. `kconform extract-corpus --check` と `kconform --pairs dk ../diktor/test/*.t` を、16 行の書き換えの後に走らせる(corpus と期待出力が変わらないことの確認)。

## 8. (e) 所有者に問うべきこと

1. dash(POSIX の sh)を支える対象にするか、bash を前提と宣言するか。前者なら B(と selfcheck の手当て)、後者なら A で足りるが、dune 側は dash で落ちたままになる。
2. `  $ ` 行の書き換えは、規則「diktor/test の期待を変えない」に触れないと扱ってよいか(期待出力の行は変えない)。
3. selfcheck.rs:152 の扱い: A1(kconform を bash に固定)、B-s1(dash 用の期待値を持つ。dash の機械で採る必要がある)、B-s2(飛ばす)、B-s3(文言に依存しない入力に替える)のどれか。
4. verify_fixes.t:683 の `bash -c ... PIPESTATUS` を残してよいか(bash が入っていることが前提になる)。POSIX だけにするなら書き換えが要り、行数を保つ工夫も要る。
5. `ulimit -v` を使う conformance の 4 行と cargo の試験を、POSIX 外として扱うか(レビュー 4.2 の第二群、資源上限の試験の役割分けと重なる。別の題の範囲と思われる)。
6. dash での確認をどこで行うか(この機械には dash が無い。入れてよいか)。

## 9. (f) 危険と落とし穴

- 行数を変えると、known-diffs.toml の verify_fixes.t の 3 項目(636、632、668)と index.tsv の 65 項目がずれる。必ず同じ行の中で書き換える。
- 8 進は必ず 3 桁で書く。2 桁にすると、直後の数字を巻き込む(例 `\013 2` は空白があるので安全だが、規則として 3 桁に固定する)。
- 16 進から 8 進への変換は手で書かず、台本で作って、bash で元の行とバイト列を比べる(tmp-sh-portability/oct.py が雛形)。
- `.t` は diktor のサブモジュールの中にある。diktor でコミットしてから親で版を進める。conformance/corpus は生成物なので、手で触らず `extract-corpus --check` で確かめる。
- 案 A で `bash` を素のまま起動すると POSIX モードでなくなる。今の機械の結果(sh = bash の POSIX モード)と変わるコマンドが出るおそれがある(推測)。`bash --posix` にして、`--suite all` の結果が変わらないことを確かめる。
- 案 A だけにすると、kconform は通るのに dune runtest が落ちる機械ができ、二つの走らせ方(runner.rs:3 が「dune の cram に合わせる」と書いている)が食い違う。
- dash の挙動はこの調査で 1 つも実測していない。計画に dash での確認の段を入れないと、「直した」と言える根拠が bash での一致だけになる。
- selfcheck の期待値を dash 用に書くとき、推測で書かない(`cd` の文言と終了コードは未確認)。
- tokens.t:471 のように、dash でも偶然通る行がある。差分が出た行だけを直すと 1 行残る。16 行すべてを直す。
- 重い確認(`--suite all`)は `--jobs 6` で分けて走らせる(AGENTS.md の注意と同じ)。
