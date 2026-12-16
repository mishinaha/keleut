cd ~/keleut-runs/261216-plan/design/exhaust; S=$(mktemp -d); D=$HOME/repo/keleut/diktor/_build/install/default/bin/diktor; ulimit -v 12000000
for s in $1; do
 python3 gen.py gen $s $2 > $S/w.kel; timeout 60 $D --type-check $S/w.kel > $S/w.out
 sed 's/^\(f[0-9]* :\).*/\1 -/' $S/w.out | grep "^f\|^⚠" > $S/a; python3 sim.py old $s $2 > $S/b 2>/dev/null; cmp $S/a $S/b && printf "seed $s old=diktor"
 for m in old key new bad32 badsuf; do python3 sim.py $m $s $2 > $S/m.out 2>$S/e2; tail -1 $S/e2 | cut -c1-200; python3 gen.py plan $s $2 $S/m.out 2>$S/e >/dev/null || { echo FAIL; tail -1 $S/e | cut -c1-200; }; printf " | $m 反例 $(grep -c '誤り.*反例' $S/e) 偽到達不能 $(grep -c 'できるのに' $S/e) 見逃し $(grep -c 見逃した $S/e)"; cp $S/e $S/e.$m; done; echo; done
