import re,subprocess
R='REPO/diktor/test/'
n=0
for f in ['tokens.t','errloc.t','verify_fixes.t']:
    for i,l in enumerate(open(R+f,encoding='utf-8').read().split('\n')):
        if l.startswith('  $ ') and re.search(r'\\x[0-9a-f]{2}',l):
            new=re.sub(r'\\x([0-9a-f]{2})',lambda m:'\\%03o'%int(m.group(1),16),l)
            a=subprocess.run(['bash','-c',l[4:].split(' > ')[0]],capture_output=True).stdout
            b=subprocess.run(['bash','--posix','-c',new[4:].split(' > ')[0]],capture_output=True).stdout
            n+=1
            print(f'{f}:{i+1} same_bytes={a==b}\n{new}')
print(n)
