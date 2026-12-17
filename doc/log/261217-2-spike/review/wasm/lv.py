import sys
n=int(sys.argv[1])
print('let f(x: Int32): Int32 @ {} = x\nlet g() = {\n'+'\n'.join(f'let a{i} = f({i})' for i in range(n))+'\n'+' + '.join(f'a{i}' for i in range(n))+'\n}\necholn(show(g()))')
