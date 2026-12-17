K=~/keleut-runs/261216-plan/bin-v5/keleut
for a in "$@"; do k=${a%%:*}; n=${a##*:}; f=$k$n.kel; python3 gen.py $k $n > $f
echo "== $a size $(stat -c %s $f)"
for b in interp wasm; do s=$(date +%s.%N); (ulimit -v 40000000; true); timeout 20 $K run --backend $b $f > o.txt 2> e.txt; c=$?; e=$(date +%s.%N); echo "$b exit=$c $(awk "BEGIN{printf \"%.2f\", $e-$s}")s out=$(head -c 80 o.txt) err=$(head -c 300 e.txt|tr '\n' ' ')"; done; done
