KIR 1.1 の必須機能ビット 0 は extern std を表す。両方のリーダで実行できる標本を残す。

  $ keleut kir verify std.kir && keleut kir verify std.kirt
  $ keleut kir dis std.kir | cmp - std.kirt
  $ keleut kir asm std.kirt -o asm.kir && cmp asm.kir std.kir
  $ keleut run std.kir
  $ diktor --run-ir std.kir

ビットがなければバイナリでもテキストでも拒否する。余分なビットや未知の命令も拒否する。

  $ cp std.kir no.kir && printf '\000' | dd of=no.kir bs=1 seek=8 conv=notrunc 2>/dev/null
  $ keleut kir verify no.kir 2>err
  [65]
  $ grep -o 'extern std と必須機能ビットが一致しません' err
  extern std と必須機能ビットが一致しません
  $ diktor --run-ir no.kir 2>err
  [65]
  $ grep -o 'extern std と必須機能ビットが一致しません' err
  extern std と必須機能ビットが一致しません
  $ sed '1s/1 1 1/1 1 0/' std.kirt > no.kirt && keleut kir verify no.kirt 2>err
  [65]
  $ grep -o 'extern std と必須機能ビットが一致しません' err
  extern std と必須機能ビットが一致しません
  $ sed 's/extern std/extern prim/g' std.kirt > extra.kirt && keleut kir verify extra.kirt 2>err
  [65]
  $ grep -o 'extern std と必須機能ビットが一致しません' err
  extern std と必須機能ビットが一致しません
  $ sed 's/extern std "__string_sub"/extern std "__unknown"/' std.kirt > unknown.kirt && keleut kir verify unknown.kirt 2>err
  [65]
  $ grep -o 'extern std の実装名が不正です' err
  extern std の実装名が不正です

1.0 では同じ実装名でも extern prim は未知の名前として読める。呼び出すと従来どおり未実装になる。

  $ sed '1s/1 1 1/1 0 0/;s/extern std/extern prim/g' std.kirt > legacy.kirt
  $ keleut kir asm legacy.kirt -o legacy.kir
  $ keleut run legacy.kir
  実行時エラー: 未実装のプリミティブ: __string_from_code_point
  [3]
  $ diktor --run-ir legacy.kir
  実行時エラー: 未実装のプリミティブ: __string_from_code_point
  [3]
