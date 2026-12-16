#!/bin/sh
# gen.py を 1 つの .t に埋め込む。使い方: sh mk_t.sh SEED N > exhaust_oracle.t
cd "$(dirname "$0")" || exit 1
cat <<'EOF'
網羅性検査(LangSpec §11.2)の警告を、検査と独立に計算した答えと突き合わせる。

oracle.py は、数値、文字列、Boolean、タプル、レコード、newtype、構造的ヴァリアントを入れ子にした
型と、その型を照合する match を、決まった乱数の種から作る。
検査の警告を読み、次のことを確かめる。

- 反例として出した値が、どの節にも一致しない。反例の中の _ は、型に合う値に置き換える。
- 網羅漏れの警告がない match では、調べた値のどれにも一致する節がある。
- 到達不能と報告した節に、先に一致する値がない。報告しなかった節には、その節に初めて一致する値がある。

値がどの節に一致するかは、oracle.py が LangSpec §4.2 と §11.1 に従って計算し、
同じ match に最後の節 case _ => -1 を足したプログラムの実行結果とも比べる。
Int32 か Int64 の片方だけで同じ値になる整数の表記の組(Int32 の 0xFFFFFFFF と -1 など)を含む
match だけは、冗長な節を報告しなくてもよいとする。

  $ cat > oracle.py <<'PY'
EOF
sed 's/^/  > /; s/^  > $/  > /' gen.py
cat <<EOF
  > PY
  \$ python3 oracle.py gen $1 $2 > warn.kel
  \$ diktor --type-check warn.kel > warn.out
  \$ python3 oracle.py plan $1 $2 warn.out > run.kel
  \$ diktor run.kel > run.out 2> /dev/null
  \$ python3 oracle.py check $1 $2 warn.out run.out
  警告の誤り 0 件
EOF
