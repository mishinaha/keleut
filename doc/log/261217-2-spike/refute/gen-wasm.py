import sys
COND=False
# K 個の Any の値を呼び出しをまたいで生かし、幅 W の組などを作る。N 段
def prog(K,W,N,mode='tup',P=0,keep=True,post=True):
    o=[]
    o.append('newtype B = B(Int32)')
    o.append('let mk(x: Int32): B @ {} = B(x)')
    o.append('let un(b: B): Int32 @ {} = b match { case B(n) => n }')
    if mode=='ctor': o.append('newtype T = K('+', '.join(['B']*W)+')')
    if mode=='args': o.append('let q('+', '.join(f'a{i}: B' for i in range(W))+f'): Int32 @ {{}} = un(a0) + un(a{W-1})')
    if mode=='eff': o.append('effect E = { op: ('+', '.join(['B']*W)+') => Int32 }')
    eff='E' if mode=='eff' else ''
    ps=''.join(f', p{i}: B' for i in range(P))
    nv=K-P
    b=[]
    for i in range(nv): pass
    if nv: b.append('let C('+', '.join(f'v{i}' for i in range(nv))+') = b')
    names=[f'v{i}' for i in range(nv)]+[f'p{i}' for i in range(P)]
    el=[names[i%len(names)] for i in range(W)]
    if mode in('tup','tail'): b.append('let t = ('+', '.join(el)+')')
    if mode=='rec': b.append('let t = {'+', '.join(f'a{i} = {e}' for i,e in enumerate(el))+'}')
    if mode=='ctor': b.append('let t = K('+', '.join(el)+')')
    if mode=='args': b.append('let t0 = q('+', '.join(el)+')')
    if mode=='eff': b.append('let t0 = perform op('+', '.join(el)+')')
    get={'tup':'un(t._0)','rec':'un(t.a0)','args':'t0','eff':'t0','ctor':'(t match { case K(a'+', _'*(W-1)+') => un(a) })'}[mode]
    if not keep and mode in('tup','rec','ctor'): b.append(f'let t1 = {get}'); get='t1'
    if COND: b[-1 if mode in('args','eff') else slice(-2,None)]=(['let t0 = if x < 50 then '+b[-1].split('= ',1)[1]+' else 1'] if mode in('args','eff') else ['let t1 = if x < 50 then { '+b[-2]+'; '+b[-1].split('= ',1)[1]+' } else 1'])[0 if mode in('args','eff') else slice(None)]
    b.append('let r = f(x - 1, b'+''.join(f', {names[(i+1)%len(names)]}' for i in range(P))+')')
    b.append('r + '+get+' + '+' + '.join(f'un({n})' for n in names)+f' - {K}')
    o.append('newtype C = C('+', '.join(['B']*max(nv,1))+')')
    o.append(f'let f(x: Int32, b: C{ps}): Int32 @ {{{eff}}} = if x == 0 then 0 else {{\n  '+'\n  '.join(b)+'\n}')
    call=f'f({N}, C('+', '.join(['B(1)']*max(nv,1))+')'+', B(1)'*P+')'
    if mode=='eff': o.append(f'let g() = {call} handle {{\ncase op('+', '.join(['a']+['_']*(W-1))+') => resume(un(a))\n}\necholn(show(g()))')
    else: o.append(f'echoln(show({call}))')
    return '\n'.join(o)+'\n'
if __name__=='__main__':
    a=dict(x.split('=') for x in sys.argv[1:])
    COND=a.get('cond')=='1'
    print(prog(int(a['K']),int(a['W']),int(a.get('N',1000000)),a.get('m','tup'),int(a.get('P',0)),a.get('keep','0')=='1'),end='')
