# REPL で値を表示するときの未解決の辞書

2026 年 12 月 28 日、親 `d25135c5`、Diktor `a9da292`。
[レビュー本文](../261228-1-review.md)の補足。

## 1. 再現条件と影響

通常のプレリュードで [thunk.kel](thunk.kel) を 1 行ずつ入力する。
特別なコンパイルオプションも資源の制限も要らない。
最初の 5 行は次のとおり。

```keleut
type class Default[A] { val make: () => A }
type instance Default[Int32] { let make() = 42 }
newtype Lazy[A](() => A @ {})
type instance[A] Show[Lazy[_]] { let show(t) = t match { case Lazy(f) => { f(); "ok" } } }
let x = Lazy(make)
```

5 行目で `x` の型は `[A: Default] Lazy[A]` になる。
型クラスの辞書とは、この `A` に対する `make` の実装を選ぶための値である。
ファイルで続けて `let n: Lazy[Int32] = x` と書くと、この使用箇所で `Default[Int32]` を選べる。
ところが REPL は、まだ `A` が決まっていない時点で `x` を表示しようとする。
表示に使う `Show.show` が `f()` を呼ぶため、その時点で `make` の実装が必要になる。

| 同じ 8 行の扱い | 観測した結果 |
| --- | --- |
| ファイルを実行 | Diktor の直接実行と KIR 経由、RustKeleut のインタプリタ、JIT、WasmGC はどれも `ok` を出力して終了 0 |
| `diktor --repl` | 5 行目で下記の実行時エラー。続く 2 行はそれぞれ `x` と `n` が未束縛。最後の `1` を表示して終了 0 |
| 基準版の `keleut repl` | SIGSEGV でプロセスが終了した。Python の `subprocess` から見た終了状態は `-11` |
| 試作版の `keleut repl` | Diktor と標準出力、標準エラー、終了状態が一致 |

```text
実行時エラー: 型の決まっていない制約の辞書を使いました
```

[LangSpec §6.6、§15.5、§18.5](../../LangSpec.md) は表示の有無や書式に裁量を与えている。
この文言までが仕様の要求というわけではない。
ここでは Diktor の選択に合わせ、表示中の実行時エラーをその入力の失敗として扱う。
対話中の利用者にとって困るのは、それまでに受理された入力も含めてセッションを失うことである。
当面は型が分かる場合に `let x: Lazy[Int32] = Lazy(make)` と書くと、表示時にも辞書を選べる。
この回避策は `x` を単相にするので、後から別の型で使う用途には適さない。

## 2. 原因をたどる

1. Diktor は [driver.ml の force_for_display と show_value](../../../diktor/lib/driver.ml#L1406) で、値を作る段階と、型に対応する `Show` で表示する段階を分けている。
   [value.ml の DPending](../../../diktor/lib/value.ml#L103) を使うと、型が決まらなくても値を組み立てられる。
   [interp.ml の select_method](../../../diktor/lib/interp.ml#L559) は、未解決の辞書からメソッドを選ぶときに実行時エラーを返す。
2. Rust 側も [session.rs](../../../rustkeleut/crates/keleut-front/src/types/session.rs#L452) で表示に使う証拠を作り、[display_evidence](../../../rustkeleut/crates/keleut-front/src/types/session.rs#L649) で未解決部分を辞書引数にする。
   [repl_cmd.rs の display と show_call](../../../rustkeleut/crates/keleut-cli/src/repl_cmd.rs#L996) が、値を作る関数と表示用の `$show` の両方に、辞書の代わりに `Word::UNIT` を渡している。
3. `keleut emit-kir --text thunk.kel` で見ると、`main/x` の辞書引数は 1 個で、`(method "main/Default" make (dparam 0))` が `Lazy` の中に入る。
   ファイルの KIR を `keleut dump lir` で読むと `method_new` の次に `ctor_new` がある。
   値を作る時点では辞書の中身を必要としない。
   ユーザーが書いた `Show` の本体が、あとからこのメソッドを呼べる。
4. [interp.rs の select](../../../rustkeleut/crates/keleut-interp/src/interp.rs#L1032) などが使う [Rt::dict_view](../../../rustkeleut/crates/keleut-rt/src/ctx.rs#L618) は、組み込み辞書と前提のないインスタンス辞書の即値を処理した後、残りをヒープ上の辞書として読む。
   `Unit` は即値なので、この読み出しの前提を満たさない。
   ここがソースから特定した原因である。

[以前の計画 P128](../261017-3-plan.md#L4586) は「構文上の値はメソッドを呼ばない」ことに着目し、[移植時の記録](../261024-3-record.md#L5001) は `DPending` の代用に `Unit` を選んだ。
前提が通用するのは初期化式の評価までである。
表示のための任意の Keleut コードに入ると、そこから値の持つ関数を実行できる。
この二つの段階の区別が、同種の変更をレビューするときの要点になる。

## 3. 試作した変更

[repl.patch](repl.patch) は親リポジトリのルートに対する差分である。
実装には適用していない。
作業用の別のコピーで試した。

- 対話用の未解決の辞書を、他の辞書と区別できる即値 `Word::DICT_PENDING` として持つ。
  `display` と `show_call` の両方で使う。
  KIR の形式や LIR の命令を増やす必要はない。
- `dict_view` はこれを `DictView::Unresolved` として返す。
  他の非ポインタ値も、オブジェクトを読む前に `Other` に分ける。
- メソッドの選択で未解決の辞書を使った時点で、通常の実行時エラーを返す。
  REPL が使うインタプリタのほか、同じ列挙型を照合するネイティブ呼び出し側にも分岐を置いた。
  現状の REPL はインタプリタ専用で、このエラーを JIT で起こす経路は確認していない。
- 初期化式で穴に達したときの `<unevaluated>` と、表示用関数が失敗したときの入力の取り消しは、既存の区別を保つ。
  未解決の辞書があるだけで表示をやめると、辞書を参照しない `Show` の出力まで変えてしまう。

差分には次の三つの CLI 試験を含めた。
いずれも Diktor の出力を先に採り、手で期待する意味と照合した。

| 条件 | 確かめること |
| --- | --- |
| `Lazy(make)` の中の `make` を表示用関数が呼ぶ | `Lazy[Int32]` は表示できる。失敗した `let x` の前にあった `x = 13` は残る |
| `Marker[A]` の値は辞書を使わず、表示用の `Show` 自身に `A: Default` が要る | `$show` 側でも同じエラーを返し、失敗した名前は残らない。続く具体型の表示は成功する |
| `Show` が `Lazy` の中身を使わず `"lazy"` を返す | 一般化したまま正常に表示できる |

別途、失敗する `let x` の前後に同じ入力内で別の束縛を挿入した。
失敗より前に印字した文字列は残り、三つの新しい束縛はどれも取り消された。
仕様の「出力は残す」と「名前は残さない」を別々に確かめられる。

## 4. 再確認

親リポジトリのルートで `git apply --check doc/log/261228-1-review/repl.patch` を実行すれば、適用可能かだけを確認できる。
[verify.py](verify.py) は、通常は `thunk.kel` をファイルとしてだけ実行する。
修正版を別にビルドした場合は `--candidate /path/to/keleut` でそのバイナリの REPL も検査する。
通常、`--gc-stress`、`--no-yield-prune` の 3 設定で Diktor と照合する。

取り込むときには、Diktor 側の `test/repl.t` にもこの挙動を固定し、コーパスを再生成したい。
今後は、受理しない入力の挿入を確かめる試験に「評価済みの値の表示で失敗」を独立した分類として加えることを勧める。
