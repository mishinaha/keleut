#!/bin/bash
R=REPO; K=$R/rustkeleut/target/release/keleut; D=$R/diktor/_build/install/default/bin/diktor
w() { printf '%s\n' "$2" > $1; }
q() { echo "--- $*" | sed "s#$R/[a-z/_]*/##"; timeout 20 "$@" 2>&1 | head -c 500; echo "[exit ${PIPESTATUS[0]}]"; }
w pr1.kel 'effect Console = { write: (String) => {} }
effect Print = { print: (Int32) => {} }'
w pr2.kel 'effect Console = { write: (String) => {} }
effect Print = { print: (String) => Int32 }
extern "prim" let __int32_add(x: Int32, y: Int32): Int32'
w pr3.kel 'effect Print = { print: (String) => {} }'
echo "== REPL print: (Int32) => {}"
printf 'perform print(42)\n' > in1; q $K repl --prelude pr1.kel < in1; q $D --repl --prelude pr1.kel < in1
echo "== REPL print: (String) => Int32"
printf '__int32_add(perform print("a"), 1)\n' > in2; q $K repl --prelude pr2.kel < in2; q $D --repl --prelude pr2.kel < in2
echo "== REPL Print without Console"
printf 'perform print("a")\n' > in3; q $K repl --prelude pr3.kel < in3; q $D --repl --prelude pr3.kel < in3
echo "== prelude type error exit codes"
for r in r5 r10 r12; do q $K check --prelude $r.kel s5.kel; q $D --type-check --prelude $r.kel s5.kel; done
w r9.kel 'type class Add[A] { val add: (A) => A }'
q $K check --prelude r9.kel s5.kel; q $D --type-check --prelude r9.kel s5.kel
w r13.kel 'type Unit = Int32
effect Console = { write: (String) => Unit }'
w s13.kel 'let x = perform write("a") + 1'
q $K check --prelude r13.kel s13.kel;  q $K run --backend interp --prelude r13.kel s13.kel; q $D --prelude r13.kel s13.kel
w r14.kel 'newtype List[A] = Nil | Cons(Int32)
newtype Option = Some | None(Int32)
type Unit = Int32'
w s14.kel 'let x = Cons(1)
let y = None(2)
let z = x == x
let u: Unit = 3'
q $K check --prelude r14.kel s14.kel;  q $K run --backend interp --prelude r14.kel s14.kel; q $K run --backend wasm --prelude r14.kel s14.kel; q $D --prelude r14.kel s14.kel
echo "== --no-prelude module extern"
w m1.kel 'module M { pub extern "prim" let __string_length(x: Int32): String
 pub extern "prim" let __string_concat(x: String, y: String): String }
let x = M.__string_concat(M.__string_length(7), "z")'
q $K run --backend interp --no-prelude m1.kel; q $D --no-prelude m1.kel
echo "== extern C known under custom prelude + reserved redeclare"
w r15.kel 'newtype Float64 = F(Int32)
extern "C" let sin(x: Float64): Float64'
w s15.kel 'let x = sin(F(1))'
q $K check --prelude r15.kel s15.kel; q $K run --backend interp --prelude r15.kel s15.kel; q $K run --backend wasm --prelude r15.kel s15.kel; q $D --prelude r15.kel s15.kel
