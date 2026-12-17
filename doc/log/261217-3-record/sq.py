import sys
# K 個の Int32 を生かし、再帰の前後で 2 乗の和を求める。M='b' なら B(Int32) に包む
K,N=map(int,sys.argv[1:3]); warm=(sys.argv[3:]+['1'])[0]=='1'
vs=[f'v{i}' for i in range(K)]
print(f'''newtype C = C({', '.join(['Int32']*K)})
let f(x: Int32, b: C): Int32 @ {{}} = if x == 0 then 0 else {{
  let C({', '.join(vs)}) = b
  let s = {' + '.join(f'{v} * {v}' for v in vs)}
  let r = f(x - 1, b)
  let t = {' + '.join(f'{v} * {v}' for v in reversed(vs))}
  let u = {' + '.join(vs)}
  r + s - t + u - {K} + 1
}}
let g(n: Int32): Int32 @ {{}} = f(n, C({', '.join(['1']*K)}))
let w(n: Int32): Int32 @ {{}} = if n == 0 then 0 else {{ let q = g(100); w(n - 1) }}
{'echoln(show(w(20000)))' if warm else ''}
echoln(show(g({N})))''')
