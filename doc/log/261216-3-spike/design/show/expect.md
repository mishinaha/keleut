# 直した後の期待

入力は `t/` にある。
`t/run.sh [NAME...]` が、診断の `<値>` のバイト数、先頭 30 バイト、末尾 40 バイト、標準出力、終了コードを書く。
処理系は環境変数 `D` と `K`、経路は `KINDS`(`D ir interp jit wasm`)、仮想メモリの制限は `U`(KiB)で選ぶ。
下の表は、打ち切りの規則の参照モデル `model.py` が作った。
どの入力も型検査の受理は変わらない。

## 1. `<値>` の表(5 つの経路で同じ)

上限は 32,768 バイト、印 `…(以下省略)` は 17 バイトである。

| 入力 | `<値>` のバイト数 | 判定 | 先頭 | 末尾 |
| --- | --- | --- | --- | --- |
| cyc | 32782 | 打ち切る | `Link(<mutable [Link(<mutable [` | `e [Link(<mutable [Link(…(以下省略)` |
| letpat | 32782 | 打ち切る | `Link(<mutable [Link(<mutable [` | `e [Link(<mutable [Link(…(以下省略)` |
| supp | 32782 | 打ち切る | `Link(<mutable [Link(<mutable [` | `e [Link(<mutable [Link(…(以下省略)` |
| before | 32782 | 打ち切る | `Link(<mutable [Link(<mutable [` | `e [Link(<mutable [Link(…(以下省略)` |
| rec | 32782 | 打ち切る | `Link({next = <mutable [Link({n` | `<mutable [Link({next = …(以下省略)` |
| freeze | 32784 | 打ち切る | `([Link(<mutable [Link(<mutable` | `e [Link(<mutable [Link(…(以下省略)` |
| dll | 32783 | 打ち切る | `Cell({prev = <mutable [Cell({p` | `next = <mutable [Cell({…(以下省略)` |
| ref | 11 | 変わらない | `Link(<ref>)` | `Link(<ref>)` |
| clo | 22 | 変わらない | `Link(<mutable [<fn>]>)` | `Link(<mutable [<fn>]>)` |
| marr | 24 | 変わらない | `(<mutable [1, 1, 1]>, 1)` | `(<mutable [1, 1, 1]>, 1)` |
| dag3 | 43 | 変わらない | `N(N(N(L, L), N(L, L)), N(N(L, ` | `(N(L, L), N(L, L)), N(N(L, L), N(L, L)))` |
| dag16 | 32785 | 打ち切る | `N(N(N(N(N(N(N(N(N(N(N(N(N(N(N(` | `N(N(N(N(L, L), N(L, L))…(以下省略)` |
| dag20 | 32785 | 打ち切る | `N(N(N(N(N(N(N(N(N(N(N(N(N(N(N(` | ` L)))), N(N(N(N(L, L), …(以下省略)` |
| dag30 | 32785 | 打ち切る | `N(N(N(N(N(N(N(N(N(N(N(N(N(N(N(` | `L)), N(N(L, L), N(L, L)…(以下省略)` |
| suppdag | 32785 | 打ち切る | `N(N(N(N(N(N(N(N(N(N(N(N(N(N(N(` | `L)), N(N(L, L), N(L, L)…(以下省略)` |
| lin1000 | 10896 | 変わらない | `Cons(1, Cons(2, Cons(3, Cons(4` | `))))))))))))))))))))))))))))))))))))))))` |
| lin40000 | 32784 | 打ち切る | `Cons(1, Cons(2, Cons(3, Cons(4` | `(3078, Cons(3079, Cons(…(以下省略)` |
| lin1000000 | 32784 | 打ち切る | `Cons(1, Cons(2, Cons(3, Cons(4` | `(3078, Cons(3079, Cons(…(以下省略)` |
| str_fit | 32768 | 変わらない | `"aaaaaaaaaaaaaaaaaaaaaaaaaaaaa` | `aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"` |
| str_over | 32785 | 打ち切る | `"aaaaaaaaaaaaaaaaaaaaaaaaaaaaa` | `aaaaaaaaaaaaaaaaaaaaaaa…(以下省略)` |
| esc2 | 32785 | 打ち切る | `"a\n\n\n\n\n\n\n\n\n\n\n\n\n\n` | `n\n\n\n\n\n\n\n\n\n\n\n…(以下省略)` |
| esc2b | 32784 | 打ち切る | `"\n\n\n\n\n\n\n\n\n\n\n\n\n\n\` | `n\n\n\n\n\n\n\n\n\n\n\n…(以下省略)` |
| esc4 | 32782 | 打ち切る | `"\195\169\195\169\195\169\195\` | `169\195\169\195\169\195…(以下省略)` |
| int_mid | 32784 | 打ち切る | `([12345, 12345, 12345, 12345, ` | `45, 12345, 12345, 12345…(以下省略)` |
| arr1m | 32785 | 打ち切る | `([1, 1, 1, 1, 1, 1, 1, 1, 1, 1` | `, 1, 1, 1, 1, 1, 1, 1, …(以下省略)` |
| bigarr | 32785 | 打ち切る | `([1, 1, 1, 1, 1, 1, 1, 1, 1, 1` | `, 1, 1, 1, 1, 1, 1, 1, …(以下省略)` |
| bigstr | 32785 | 打ち切る | `Cons("aaaaaaaaaaaaaaaaaaaaaaaa` | `aaaaaaaaaaaaaaaaaaaaaaa…(以下省略)` |
| rec_order | 32785 | 打ち切る | `({a = "aaaaaaaaaaaaaaaaaaaaaaa` | `aaaaaaaaaaaaaaaaaaaaaaa…(以下省略)` |
| args9 | 32785 | 打ち切る | `("aaaaaaaaaaaaaaaaaaaaaaaaaaaa` | `aaaaaaaaaaaaaaaaaaaaaaa…(以下省略)` |

- 終了コードはすべて 3、標準出力は `cleanup`(`before` は `before`、`supp` は `cleanup` と `outer`、`suppdag` は `cleanup` と `outer`、`args9` は空)。
- `supp` と `suppdag` の `<値>` は抑制の記録の行にある。最上位の行は `実行時エラー: ゼロ除算です` である。
- `args9.kir`(`args9.kirt` から作った)は付録 B の 9 番で、`keleut run` と `diktor --run-ir` に渡す(`run.sh` は扱わない)。抑制の記録と最上位の 2 行に同じ `<値>` が出る。
- `rec_order` は経路で違ってよい。表は K(正準なレイアウトの順)の期待で、D と ir は `({b = "bbb…` になる。バイト数は偶然に同じである。
- `panic_long` は変わらない(`panic: ` の後ろに 65,536 バイト)。`<値>` でないので打ち切らない。
- `bigarr` は `U=2500000` 以上で走らせる。`U=2000000` では、直す前の測定で表示の前に D も 134 で終わった。
- `bigstr` は `U=2000000` で走らせ、K が 134 でなく 3 になることを見る。

## 2. REPL(`t/repl.sh`、`WHO=D` と `WHO=K` で同じ)

- `_ : T = N(N(N(L, …` は 43 バイトの値のまま。
- `x : T = ` の後ろは表の `dag30` と同じ 32,785 バイト。
- `_ : Int32 = 2`
- `go()` は `実行時エラー: match のどの節にも一致しません: ` の後ろに表の `cyc` と同じ値を書き、セッションは続く。
- `_ : Int32 = 4`
- `s : String = ` の後ろは 32,785 バイト(直す前は 65,538 バイト)。
- `l : List[Int32] = [1, 2, …` は 128,912 バイトの行のまま(`Show.show` の結果は打ち切らない)。
- `_ : Int32 = 6`、終了コード 0。

## 3. 一時ディレクトリ(`t/stale.sh`)

直した後は `new: 残る`、`old: 消えた`、`future: 残る`、`other-old: 残る`、終了コード 0。
直す前は `new`、`old`、`future` がすべて消える【実測】。
