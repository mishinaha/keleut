KIR 1.3 の extern text だけを使うと必須機能ビット 2 だけが立つ。
関数値を通して行を読み、エラーの後も残っている入力を読める。

  $ head -1 line.kirt
  (kir 1 3 4)
  $ keleut kir verify line.kir && keleut kir verify line.kirt
  $ keleut kir dis line.kir | cmp - line.kirt
  $ keleut kir asm line.kirt -o asm.kir && cmp asm.kir line.kir
  $ printf '雪\r\n\360\200a\nlast' | keleut run line.kir
  雪
  invalid
  a
  last
  $ printf 'a\n\355\240z' | diktor --run-ir line.kir
  a
  invalid
  z

1.2 以前のビット 2、1.3 での宣言とビットの不一致、対象外の実装名を拒否する。

  $ cp line.kir old.kir && printf '\002' | dd of=old.kir bs=1 seek=6 conv=notrunc 2>/dev/null
  $ keleut kir verify old.kir 2>err
  [65]
  $ grep -o '必須機能ビット 0x00000004 を処理できません' err
  必須機能ビット 0x00000004 を処理できません
  $ sed '1s/1 3 4/1 2 4/' line.kirt > old.kirt && keleut kir verify old.kirt 2>err
  [65]
  $ grep -o '必須機能ビット 0x00000004 を処理できません' err
  必須機能ビット 0x00000004 を処理できません
  $ cp line.kir no.kir && printf '\000' | dd of=no.kir bs=1 seek=8 conv=notrunc 2>/dev/null
  $ keleut kir verify no.kir 2>err
  [65]
  $ grep -o 'extern text と必須機能ビットが一致しません' err
  extern text と必須機能ビットが一致しません
  $ diktor --run-ir no.kir 2>err
  [65]
  $ grep -o 'extern text と必須機能ビットが一致しません' err
  extern text と必須機能ビットが一致しません
  $ sed 's/extern text/extern prim/' line.kirt > extra.kirt && keleut kir verify extra.kirt 2>err
  [65]
  $ grep -o 'extern text と必須機能ビットが一致しません' err
  extern text と必須機能ビットが一致しません
  $ sed 's/extern text "__stdin_read_line"/extern text "__stdin_read_byte"/' line.kirt > bad.kirt && keleut kir verify bad.kirt 2>err
  [65]
  $ grep -o 'extern text の実装名が不正です' err
  extern text の実装名が不正です

既存の extern prim に同名の宣言があっても新しい命令にはならない。

  $ sed '1s/1 3 4/1 2 0/;s/extern text/extern prim/' line.kirt > legacy.kirt
  $ keleut kir asm legacy.kirt -o legacy.kir
  $ keleut run legacy.kir
  実行時エラー: 未実装のプリミティブ: __stdin_read_line
  [3]
  $ diktor --run-ir legacy.kir
  実行時エラー: 未実装のプリミティブ: __stdin_read_line
  [3]
