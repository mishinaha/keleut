R=REPO; K=$R/rustkeleut/target/release/keleut; D=$R/diktor/_build/install/default/bin/diktor
q() { echo "--- $*" | sed "s#$R/[a-z/_]*/##"; timeout 20 "$@" 2>&1 | head -c 400; echo "[exit ${PIPESTATUS[0]}]"; }
printf 'module M {\n  pub newtype Float64 = F(Int32)\n  pub extern "C" let sin(x: Float64): Float64\n}\nlet x = M.sin(M.F(1))\n' > mm.kel
q $K check mm.kel; q $D --type-check mm.kel; q $K check --no-prelude mm.kel; q $K run --backend interp --no-prelude mm.kel; q $D --no-prelude mm.kel
printf 'let x: Int32 = perform write("a")\nlet y = x + 1\n' > u5b.kel
q $K run --backend interp --prelude p5.kel u5b.kel; q $D --prelude p5.kel u5b.kel
for r in r6 r8; do q $K check --prelude $r.kel s5.kel; q $D --type-check --prelude $r.kel s5.kel; done
q $K run --backend interp --prelude r5.kel s5.kel; q $D --prelude r5.kel s5.kel
