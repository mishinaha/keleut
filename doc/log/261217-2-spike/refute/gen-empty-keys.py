import sys
m,n=sys.argv[1],int(sys.argv[2])
P=[f'A{i}' for i in range(n)]
if m=='perm':
    s=[P[1],P[0]]+P[2:]; c=P[1:]+P[:1]
    print(f"newtype N[{', '.join(P)}] = MkN(N[{', '.join(s)}], N[{', '.join(c)}])")
    a=['Never' if i<n//2 else 'Int32' for i in range(n)]
    print(f"let f(MkN(_, _): N[{', '.join(a)}]): Int32 = 1")
if m=='row':
    # ラベル n 個、各ラベルの有無と重なり
    print(f"newtype N[R] = MkN({', '.join(f'(M[{{a{i}: Int32 extends R}}])' for i in range(n))})")
if m=='eff':
    for i in range(n): print(f"effect E{i} = {{ op{i}: () => Int32 }}")
    print(f"newtype N[E] = MkN({', '.join(f'N[{{E{i} extends E}}]' for i in range(n))}, () => {{}} @ E)")
    print("let f(x: N[{}]): Int32 = { let MkN("+', '.join(['_']*(n+1))+") = x; 1 }")
if m=='chain': # 循環を後ろから 1 段ずつ崩す
    for i in range(n):
        pass
print('echoln("ok")')
