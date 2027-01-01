# Keleut の開発指針

## 最初に確認すること

- [README](README.md) にビルドと使用例、[開発手順](doc/Development.md) に実装の対応、同期するファイル、試験の選び方、[CLI の手引き](doc/CLI.md) にオプションと終了コードがある。
- **これまでの裁定はすべて暫定である。** 採用済みの案も見送った案も再検討できる。
  現行の挙動を変えるときは、対象の規則、理由、互換性への影響を明らかにし、仕様、実装、試験を揃える。
- [初期開発と引き継ぎ](doc/log/261228-1-early.md) が 2026 年 12 月 28 日までの経緯とレビューをまとめている。
  [引き継ぎから tsvstat の性能改善まで](doc/log/270101-1-tsvstat.md) に、2027 年 1 月 1 日までの実装、配布実験、性能比較と残る課題がある。
  旧記録と試作は Git で調べる。たとえば `git grep -n -w V448 20bb7deb -- 'doc/log/*.md'` で当時の議論を引ける。
  今後の変更理由は関係する文書とコミットに残す。
- 作業前に親とサブモジュールの状態を `git status --short --branch`、`git -C diktor status --short --branch` で確認する。
  作業中の変更を保ち、依頼に関係する差分だけをコミットする。
  Diktor は別リポジトリなので、履歴や差分も `git -C diktor` で調べる。

## 仕様と実装

- [doc/sample.kel](doc/sample.kel) の注釈とプログラムが設計の原典で、未実装の構想も含む。
  [LangSpec](doc/LangSpec.md) が現在の言語を定める。
  食い違いは §1 に従い、原典に沿って仕様と実装を直すか、原典の改訂を明示して解消する。
- [Diktor](diktor/) は OCaml の参照実装で、差分試験の基準と KIR の参照実装を兼ねる。
  実装は `lib/` に置き、`bin/main.ml` は入口に保つ。
- [RustKeleut](rustkeleut/) が主実装である。
  `keleut-front` が KIR を作り、`kir` が検証し、`keleut-lir` がインタプリタ、LLVM JIT、WasmGC 共通の LIR に変換する。
  CLI は `keleut-cli`、差分試験は `kconform` にある。
- 処理系間の契約は [IRSpec](doc/IRSpec.md)、Rust 内部の命令と GC のルートは [LIR の仕様](rustkeleut/doc/lir.md)を参照する。
  KIR の版を扱う変更では IRSpec §14 と固定標本を確認する。

## 編集と同期

- OCaml は 2 空白、値とファイル名は `snake_case`、モジュールとコンストラクタは大文字で始める。
  日本語の解説と行頭の `(* … *)` を保ち、`ocamlformat` と `dune fmt` は実行しない。
  コメントだけの変更は `diktor/` で `python3 tools/litcheck.py` を実行する。
- Rust の rustdoc は日本語で書き、`cargo fmt` を使う。`.kel` は近くの例に合わせる。
- [同期するファイル](doc/Development.md#一緒に更新するファイル)を確認する。
  `diktor/test/sample/sample.kel`、`keleut-front/src/tables.rs`、`rustkeleut/conformance/corpus/` は直接編集しない。
  文法の原本は `diktor/lib/parser.mly`、標準環境の原本は `diktor/lib/prelude.kel` である。
  過去のライタが作った固定標本は再生成しない。
- 仕様の節番号や診断を変えたら `rustkeleut/` で `cargo test --locked -p keleut-front --test secref` を実行する。
  複数の構文に同じ規則を適用する箇所を変えたら [規則と試験の対応](rustkeleut/conformance/langspec.md) も更新する。

## 検証

親リポジトリの直下で、初回だけ `git submodule update --init --recursive` を実行する。
環境を整えた後の最初の確認には次を使う。

```sh
(cd diktor && dune build)
(cd rustkeleut && cargo build --locked --release)
(cd rustkeleut && target/release/kconform --pairs dk,kr-ki --jobs 6 ../diktor/test/readme.t)
```

- 変更した規則の小さな回帰試験を加え、成功時の出力、関連する診断と終了コードを確かめる。
  Cram の `.t` は POSIX `sh` で書く。
- [変更に応じた試験](doc/Development.md#変更に応じた試験)に従って、Diktor の通常と KIR 経由、Rust の既定と LLVM なしのビルド、書式、Clippy、テストを確認する。
  Rust の比較試験では Diktor のパスを指定する。型検査か LangSpec §18 を変えたら `conformance/transform.py` も実行する。
- `dune promote` や `kconform expect --promote` の前に差分を読む。
  Rust に合わせて Diktor の期待値を変えない。避けられない差分は [比較規則](rustkeleut/conformance/README.md#既知の差分) に従い、理由と V 番号を付けて範囲を絞る。

## CI

[ci.yml](.github/workflows/ci.yml) は `ja/ci/**` への push または `gh workflow run ci.yml --ref BRANCH` で起動する。
同じ参照で再度起動すると進行中の実行を取り消す。
重い受け入れ試験には CI を使う。構成と手元での実行条件は [開発手順の CI](doc/Development.md#ci) を参照する。
結果は `gh run list --branch BRANCH`、`gh run view ID`、`gh run view ID --log-failed` で確認する。

## コミットと外部操作

- 作業の区切りごとに、依頼の範囲を小さな論理単位でローカルにコミットする。
  期待値の更新は実装と別のコミットにする。
  Diktor の変更はその中で先にコミットし、親で参照先を更新する。
- 件名は `scope: 要約` とし、`ja/` で始まるブランチでは日本語、それ以外では英語を使う。
  本文の後に実際に使った開発支援ツールとモデルに対応する `Co-Authored-By` を記す。
  セッション識別子を記録しない。フックや署名を回避する `--no-verify` と `--no-gpg-sign` は使わない。
- ユーザーの明示的な指示なしに、push、`git reset --hard`、共有済みの履歴の rebase や amend、ブランチの削除を行わない。
  従来の例外として、CI のために限り親と Diktor の `ja/ci/` で始まるブランチへの push、強制 push、使用後の当該ブランチの削除が認められている。
  CI が Diktor のコミットを取得できることを親の起動前に確認する。
- PR には振る舞いの変化、関係する仕様の節や課題、実行した検査と結果を記す。
