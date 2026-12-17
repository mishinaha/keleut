#!/bin/bash
# cram の差(show 版との差)、KIR の比較、レビューの例
cd ~/keleut-runs/261217-plan/wt/diktor
dune build 2>/dev/null || { echo BUILD-FAIL; exit 1; }
dune runtest -j 8 > ../../small-cram.txt 2>&1; diff <(grep -E '^[-+][^-+]' ../../show-cram.txt) <(grep -E '^[-+][^-+]' ../../small-cram.txt) | head -40
mkdir -p ../../bin-small; cp -f _build/install/default/bin/diktor ../../bin-small/; cd ~/keleut-runs/261217-plan; python3 /home/sumito3478/repo/keleut/doc/log/261216-3-spike/measure/cmpkir.py /home/sumito3478/repo/keleut $PWD/bin-show/diktor $PWD/bin-small/diktor $PWD/small-kir.txt; cut -c1-300 small-kir.txt
P=/home/sumito3478/repo/keleut/doc/log/261217-1-review/Keleut-90eac7e-probes/cases; cd $P; for f in box box_guard xy yx full full2 help stop restart std_shadow_original std_shadow_width heap1 heap1a heap2 heapvariant heapvarianta h variant variant_name ghost7 import_ghost7 collision control import_ghost8; do echo "$f: $(timeout 20 ~/keleut-runs/261217-plan/bin-small/diktor --strict-exhaustive $f.kel 2>&1 | tr '\n' '|' | cut -c1-230)"; done; cd ~/keleut-runs/261217-review/wf/empty; for f in *.kel; do echo "$f: $(timeout 20 ~/keleut-runs/261217-plan/bin-small/diktor --strict-exhaustive $f 2>&1 | grep -E '⚠|!' | tr '\n' '|' | cut -c1-200)"; done
