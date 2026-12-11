#!/bin/sh
# usage: r.sh file...  runs diktor, keleut run, s42 on each file one at a time
D=REPO/diktor/_build/install/default/bin/diktor
K=REPO/rustkeleut/target/release/keleut
S=HOME/keleut-runs/261211-spike/s42/_build/install/default/bin/diktor
E=/tmp/claude-1000/s/902971436403/scratchpad/g18b.$$.err
mkdir -p /tmp/claude-1000/s/902971436403/scratchpad
for f in "$@"; do
  o=$(timeout 20 $D "$f" 2>$E); c=$?; e=$(cat $E)
  echo "[$f] diktor($c): out=<$o> err=<$e>"
  o2=$(timeout 20 $K run "$f" 2>$E); c2=$?; e2=$(cat $E)
  if [ "$o" != "$o2" ] || [ $c != $c2 ] || [ "$e" != "$e2" ]; then echo "[$f] keleut($c2): out=<$o2> err=<$e2>"; else echo "[$f] keleut: same"; fi
  o3=$(timeout 20 $S "$f" 2>$E); c3=$?; e3=$(cat $E)
  if [ "$o" != "$o3" ] || [ $c != $c3 ] || [ "$e" != "$e3" ]; then echo "[$f] s42($c3): out=<$o3> err=<$e3>"; else echo "[$f] s42: same"; fi
done
rm -f $E
