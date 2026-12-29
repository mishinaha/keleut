KIR 1.2 の extern cli だけを使うと、必須機能ビット 1 だけが立つ。

  $ head -1 cli.kirt
  (kir 1 2 2)
  $ keleut kir verify cli.kir && keleut kir verify cli.kirt
  $ keleut kir dis cli.kir | cmp - cli.kirt
  $ keleut kir asm cli.kirt -o asm.kir && cmp asm.kir cli.kir
  $ keleut run cli.kir
  $ keleut run cli.kir -- '雪 💡' --backend jit --help x.kirt
  雪 💡
  [5]
  $ diktor --run-ir cli.kir -- 先頭 ''
  先頭
  [2]

宣言とビットの不一致、古いマイナー版でのビット 1、知らない実装名を拒否する。

  $ cp cli.kir no.kir && printf '\000' | dd of=no.kir bs=1 seek=8 conv=notrunc 2>/dev/null
  $ keleut kir verify no.kir 2>err
  [65]
  $ grep -o 'extern cli と必須機能ビットが一致しません' err
  extern cli と必須機能ビットが一致しません
  $ diktor --run-ir no.kir 2>err
  [65]
  $ grep -o 'extern cli と必須機能ビットが一致しません' err
  extern cli と必須機能ビットが一致しません
  $ sed '1s/1 2 2/1 2 0/' cli.kirt > no.kirt && keleut kir verify no.kirt 2>err
  [65]
  $ grep -o 'extern cli と必須機能ビットが一致しません' err
  extern cli と必須機能ビットが一致しません
  $ sed 's/extern cli/extern prim/g' cli.kirt > extra.kirt && keleut kir verify extra.kirt 2>err
  [65]
  $ grep -o 'extern cli と必須機能ビットが一致しません' err
  extern cli と必須機能ビットが一致しません
  $ sed '1s/1 2 2/1 1 2/' cli.kirt > old.kirt && keleut kir verify old.kirt 2>err
  [65]
  $ grep -o '必須機能ビット 0x00000002 を処理できません' err
  必須機能ビット 0x00000002 を処理できません
  $ sed 's/extern cli "__app_args"/extern cli "__stdin_read_byte"/' cli.kirt > unknown.kirt && keleut kir verify unknown.kirt 2>err
  [65]
  $ grep -o 'extern cli の実装名が不正です' err
  extern cli の実装名が不正です

既存の extern prim に同名の実装を追加していないことも確かめる。

  $ sed '1s/1 2 2/1 1 0/;s/extern cli/extern prim/g' cli.kirt > legacy.kirt
  $ keleut kir asm legacy.kirt -o legacy.kir
  $ keleut run legacy.kir
  実行時エラー: 未実装のプリミティブ: __app_args
  [3]
  $ diktor --run-ir legacy.kir
  実行時エラー: 未実装のプリミティブ: __app_args
  [3]
