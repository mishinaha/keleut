import sys
n,m,dup=int(sys.argv[1]),int(sys.argv[2]),sys.argv[3]
lit='('+', '.join(['1']*n)+')' if dup=='tup' else '{'+', '.join(f'a{i} = 1' for i in range(n))+'}'
print(f'let p = {lit}\nlet q = {lit}\nlet go(i: Int32, acc: Int32): Int32 @ {{}} = if i == 0 then acc else go(i - 1, if p == q then acc + 1 else acc)\necholn(show(go({m}, 0)))')
