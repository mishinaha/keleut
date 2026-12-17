import sys
# D 個の辞書(型引数 T_i: Show)と K 個の B を生かし、動的な辞書のメソッド q を own=D, 引数=A 個で呼ぶ
D,K,A,N=map(int,sys.argv[1:5])
T=', '.join(f'T{i}: Show' for i in range(D)); TT=', '.join(f'T{i}' for i in range(D))
print(f'''newtype B = B(Int32)
let un(b: B): Int32 @ {{}} = b match {{ case B(n) => n }}
newtype P[{TT}] = P({', '.join(f'T{i}' for i in range(D))})
type class Q[A] {{ val q[{T}]: (A, P[{TT}]{', B'*A}) => Int32 }}
type instance Q[B] {{ let q[{T}](a, p: P[{TT}]{''.join(f', a{i}' for i in range(A))}) = un(a) }}
type instance Q[Int32] {{ let q[{T}](a, p: P[{TT}]{''.join(f', a{i}' for i in range(A))}) = a }}
newtype C = C({', '.join(['B']*K)})
let f[Z: Q, {T}](x: Int32, b: C, z: Z, p: P[{TT}]): Int32 @ {{}} = if x == 0 then 0 else {{
  let C({', '.join(f'v{i}' for i in range(K))}) = b
  let t0 = if x < 50 then q(z, p{''.join(f', v{i%K}' for i in range(A))}) else 1
  let r = f(x - 1, b, z, p)
  r + t0 + {' + '.join(f'un(v{i})' for i in range(K))} - {K}
}}
echoln(show(f({N}, C({', '.join(['B(1)']*K)}), B(1), P({', '.join(['1']*D)}))))''')
