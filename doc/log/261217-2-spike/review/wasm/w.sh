for a in "$@"; do k=${a%%:*}; n=${a##*:}; python3 w.py $k $n > w_$k$n.kel
for c in "$HOME/keleut-runs/261216-plan/bin-v5/keleut check" "$HOME/keleut-runs/261216-plan/bin-v5/diktor --type-check"; do python3 - "$a" "$c w_$k$n.kel" <<'P'
import sys,subprocess,resource,time,os
t=time.time();p=subprocess.run(['timeout','20']+sys.argv[2].split(),capture_output=True,text=True);t=time.time()-t
print(sys.argv[1], 'diktor' if '/diktor' in sys.argv[2] else 'keleut', 'exit',p.returncode, '%.2fs'%t, resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss//1024,'MB', (p.stderr)[:150])
P
done; done
