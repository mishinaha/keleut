D=~/keleut-runs/261217-plan/bin-v2/diktor; cd $(mktemp -d)
for n in Int32 Int64 Float64 String Boolean Never Unit Option List Ref Array MutableArray Console Print Finally Blocking Heap Eq Show Foo; do
 case $n in Console|Print|Finally|Blocking|Heap) k=': EffectRow = {}';; *) k=' = Int32';; esac; [ $n = Int32 ] && k=' = Int64'
 printf 'pub module M { pub type %s%s }\n' "$n" "$k" > l.kel; printf 'from "./l" import M.%s\necholn("ok")\n' $n > u.kel; printf 'from "./l" import M\nlet f(x: Int32): Int32 = x\necholn("ok")\n' > v.kel
 echo "$n: $($D u.kel 2>&1 | head -1 | cut -c1-60) / $($D v.kel 2>&1 | head -1|cut -c1-60)"
done
