export KSPIKE_FIX=64; K=~/keleut-runs/261217-plan/bin-v2/keleut; cd ~/keleut-runs/261217-plan/ref/sweep
for k in 70 85 90 95 100 110 130 145 154 158; do for wm in "64 tup" "40 tup" "64 args" "64 eff" "48 ctor"; do set -- $wm
 [ $1 -le $k ] || continue
 python3 ../wasm/gen.py K=$k W=$1 m=$2 cond=1 N=1040000 > s.kel; timeout 60 $K run --backend wasm s.kel > o 2> e; rc=$?
 echo "K=$k W=$1 $2 rc=$rc $(head -c 70 e | tr '\n' ' ')"
done; done
