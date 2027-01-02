# kir の試験の fixture

各 `.kir` と `.kirt` の組は、Diktor(サブモジュール `diktor/` の 2f9300a)の `--emit-ir` と `--emit-ir-text` の出力である。
KIR を 1.0 に凍結したときに、見出しの版(バイナリの位置 4〜7、テキストの 1 行目)だけを 1.0 に書き換えた。
版を 1.0 にした Diktor で同じ引数で書き出し直すと、単位の `paths` のファイル名のほかはバイト単位で一致する。
`tests/roundtrip.rs` は、この組で読み書きの往復がバイト単位で一致することを確かめる。
`tests/verify.rs` と `tests/fuzz.rs` は、これらを書き換えた入力を使う。

| 組 | 元 | 書き出した場所と引数 |
| --- | --- | --- |
| `ex_closure`、`ex_dict`、`ex_handle`、`ex_loop` | `doc/ir/examples/*.kel` | `doc/ir/examples/` で `diktor --no-prelude --emit-ir… X.kel` |
| `sample` | `diktor/test/sample/stubs.kel`、`sample.kel` | `diktor/test/` で `diktor --emit-ir… sample/stubs.kel sample/sample.kel` |
| `strings` | `src/strings.kel`(本 crate のために書いたもの) | `src/` で `diktor --emit-ir… strings.kel` |
| `ir_emit_001` など、`<t>_<k>` の名前の組 | `diktor/test/<t>.t` の k 番目の `cat > … <<` のヒアドキュメント(`src/<t>_<k>.kel` に写した) | ヒアドキュメントのファイル名だけを渡す |
| `import_020` | `diktor/test/import.t` の `dia/` のファイル群 | 同じ |

`sample` は Diktor の `2f9300a` にある原典の写しを使った固定標本である。
この版の `Parser.bind` の本体は `???` で、`Callback[E]` には現在必要な `E: EffectRow` の注釈がない。
原典を改訂してもこの標本は更新しない。
現在の `Parser` の動作は [sample_examples.t](../../../../../diktor/test/sample_examples.t) で検査する。

`sample` と `import_020` のほかは、単位の `paths` がファイル名だけになる場所で書き出した。
Diktor の書き手を変えたときは、現在も型検査に通る入力を同じ引数で別の場所に書き出し、固定標本と比較する。
`src/ir_emit_001.kel` は範囲外の数値リテラルを含むので、いまの Diktor は型エラーにする。`ir_emit_001.kir` と `ir_emit_001.kirt` は、範囲外のリテラルを受理していた版の Diktor が書いた KIR であり、書き出し直せない。

`src/ir_emit_009.kel` は、公開する `extern "prim"` のエフェクト行を省けたときの入力である。
現在は [LangSpec §15.2](../../../../../doc/LangSpec.md) により、4 行目の `pub extern` に行が必要である。
[ir_emit.t](../../../../../diktor/test/ir_emit.t) の `ext.kel` では、`__no_such[E: EffectRow](x: Int32): Int32 @ E` と書いて、参照のたびに行を具体化する。
当時のソースと KIR の組はそのまま残す。
