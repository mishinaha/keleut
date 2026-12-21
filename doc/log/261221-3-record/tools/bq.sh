#!/bin/sh
# ビルドの窓口。q/*.req を 1 つずつ処理する。筆者だけが起動する。
S=$HOME/keleut-runs/261221-spike
cd "$S" || exit 1
while [ ! -e q/STOP ]; do
  r=$(ls -tr q/*.req 2>/dev/null | head -1)
  if [ -z "$r" ]; then sleep 1; continue; fi
  n=$(basename "$r" .req)
  read -r wt act ks < "$r"
  case "$ks" in *[!a-z0-9,]*) ks="";; esac
  if [ -n "$ks" ]; then export KSPIKE="$ks"; else unset KSPIKE; fi
  mv "$r" "q/$n.run"
  out="$S/q/$n.out"
  case "$wt" in *[!a-z0-9]*) echo "bad wt" > "$out"; echo 64 > "q/$n.done"; continue;; esac
  if [ ! -d "$S/wt-$wt" ]; then echo "no such worktree: $wt" > "$out"; echo 64 > "q/$n.done"; continue; fi
  cd "$S/wt-$wt"
  case "$act" in
    build)
      timeout 600 dune build -j 8 > "$out" 2>&1; c=$?
      if [ $c -eq 0 ]; then mkdir -p "$S/bin-$wt"; cp -f _build/install/default/bin/diktor "$S/bin-$wt/diktor.new" && mv -f "$S/bin-$wt/diktor.new" "$S/bin-$wt/diktor"; git rev-parse HEAD > "$S/bin-$wt/rev"; git diff HEAD --stat | tail -1 >> "$S/bin-$wt/rev"; fi ;;
    runtest)
      sed -i 's/^  (env_var DIKTOR_VIA_IR)$/  (env_var DIKTOR_VIA_IR) (env_var KSPIKE)/' test/dune
      timeout 1200 dune runtest --force -j 8 > "$out" 2>&1; c=$?
      git checkout -q test/dune ;;
    viair)
      timeout 1800 dune build @runtest-via-ir --force --cache=disabled -j 8 > "$out" 2>&1; c=$? ;;
    *) echo "bad action: $act" > "$out"; c=64 ;;
  esac
  cd "$S"
  echo "$(date +%H:%M:%S) $n $wt $act -> $c" >> log/bq.log
  echo $c > "q/$n.done"
  rm -f "q/$n.run"
done
