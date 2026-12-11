#!/bin/sh
# usage: r.sh FILE... ; runs each on diktor, keleut run, s42
DK=REPO/diktor/_build/install/default/bin/diktor
KL=REPO/rustkeleut/target/release/keleut
S42=HOME/keleut-runs/261211-spike/s42/_build/install/default/bin/diktor
for f in "$@"; do
  for who in dk kl s42; do
    case $who in
      dk) timeout 20 $DK "$f" >doc/log/261211-2-spike/recheck/g18a/.tmp.out 2>doc/log/261211-2-spike/recheck/g18a/.tmp.err; rc=$?;;
      kl) timeout 20 $KL run "$f" >doc/log/261211-2-spike/recheck/g18a/.tmp.out 2>doc/log/261211-2-spike/recheck/g18a/.tmp.err; rc=$?;;
      s42) timeout 20 $S42 "$f" >doc/log/261211-2-spike/recheck/g18a/.tmp.out 2>doc/log/261211-2-spike/recheck/g18a/.tmp.err; rc=$?;;
    esac
    printf '%s [%s] rc=%s out=<%s> err=<%s>\n' "$f" "$who" "$rc" "$(head -c 300 doc/log/261211-2-spike/recheck/g18a/.tmp.out | tr '\n' '|')" "$(head -c 260 doc/log/261211-2-spike/recheck/g18a/.tmp.err | tr '\n' '|')"
  done
done
