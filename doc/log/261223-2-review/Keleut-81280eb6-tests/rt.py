"""python3 rt.py <rustkeleut/rtcore> <rt.wasm>"""
import ctypes as c, math, os, pathlib, random, struct, subprocess, sys, tempfile
root = pathlib.Path(sys.argv[1]).resolve()
wasm = pathlib.Path(sys.argv[2]).resolve()

def spec(x):
    if not math.isfinite(x): return str(x)
    if abs(x)<1e16 and x.is_integer(): return format(x,'.1f')
    for p in range(1,18):
        s=format(x,f'.{p}g')
        if float(s)==x:
            if 'e' in s:
                a,b=s.split('e')
                return a+'e'+str(int(b))
            return s if '.' in s else s+'.0'
    raise ValueError(x)

def check_floats(lib):
    show=lib.krt_f64_show_bits
    show.argtypes=(c.c_uint64,c.c_void_p)
    show.restype=c.c_size_t
    buf=c.create_string_buffer(32)
    rng=random.Random(1223)
    cases=[rng.getrandbits(64) for _ in range(50000)]+[(e<<52)+delta for e in range(1,2047) for delta in (-1,0,1)]+[0,1,2,2**63,0x7ff0000000000000,0xfff0000000000000,0x7ff8000000000001]
    reference=[]
    for b in cases:
        x=struct.unpack('<d',struct.pack('<Q',b))[0]
        y=show(b,buf)
        got=buf.raw[:y].decode()
        expect=spec(x)
        if got!=expect: raise ValueError((b,expect,got))
        reference.append(f'{b} {expect}\n')
    print('native f64',len(cases),'passed',flush=True)
    subprocess.run(['node',pathlib.Path(__file__).with_name('float.cjs'),wasm],input=''.join(reference).encode(),check=True)

def check_shapes(lib):
    u,p=c.c_uint32,c.c_void_p
    def fn(name,result,*args):
        f=getattr(lib,'krt_'+name)
        f.argtypes=args
        f.restype=result
        return f
    size=fn('shapes_bytes',c.c_size_t,u,u)
    init=fn('shapes_init',p,p,u,u)
    extend=fn('shape_extend',u,p,u,u,c.POINTER(u))
    used=fn('shapes_labels_used',u,p)
    n=6001
    cap=(n+1,n*(n+1)//2)
    space=c.create_string_buffer(size(*cap))
    table=init(space,*cap)
    if not table: raise ValueError('no table')
    sid,pos=0,u()
    for i in range(1,n+1):
        sid=extend(table,sid,(i-1)%8,c.byref(pos))
        if sid>=n+1: raise ValueError(i)
        if i in [1001,2001,6001]:
            print('fields',i,'labels',used(table),'label bytes',4*used(table))
            if used(table)!=i*(i+1)//2: raise ValueError(i)

with tempfile.TemporaryDirectory() as tmp:
    path=pathlib.Path(tmp)/'libtest.so'
    subprocess.run([os.environ.get('CC','cc'),'-std=c99','-O2','-fPIC','-shared',*(root/f for f in ('f64show.c','bytes.c','shape.c')),'-o',path],check=True)
    so=c.CDLL(str(path))
    check_floats(so)
    check_shapes(so)
