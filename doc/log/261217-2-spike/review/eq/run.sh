cd ~/keleut-runs/261217-review/wf/eq; B=~/keleut-runs/261216-plan/bin-v5
for f in "$@"; do f=${f%.kel}
 a=$(timeout 20 $B/keleut run --backend interp $f.kel 2>&1; echo "rc=$?"); b=$(timeout 20 $B/diktor $f.kel 2>&1; echo "rc=$?")
 a=$(printf %s "$a" | head -5 | tr '\n' '~'); b=$(printf %s "$b" | head -5| tr '\n' '~')
 [ "${a#keleut: }" = "${b#diktor: }" ] && echo "$f SAME $a" || { echo "$f KEL $a"; echo "$f DIK $b"; }
done
