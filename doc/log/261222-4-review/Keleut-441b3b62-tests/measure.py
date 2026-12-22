"""Linux 上で個別に実行。RSS はプロセス全体の最大値。shape.c は C 関数だけを測定。"""
from pathlib import Path
import sys, os, tempfile, subprocess as sp, ctypes as c, statistics, time
kr=os.environ.get('KELEUT','keleut')
here=Path(__file__).resolve().parent
def rss(tmp):
    template=(here/'cases/dict.kel').read_text(encoding='utf-8')
    for n in [500000,1000000,2000000]:
        for kind,code in [('fixed',template.replace('List[List[A]]','List[A]')),('nested',template)]:
            f=tmp/'measure.kel'
            f.write_text(code.replace('100000',str(n)),encoding='utf-8')
            readings=[]
            for _ in range(3):
                p=sp.Popen([kr,'run','--backend','interp','--max-depth','20',str(f)],stdout=sp.PIPE)
                _,st,r=os.wait4(p.pid,0)
                p.returncode=os.waitstatus_to_exitcode(st)
                if p.returncode or p.stdout.read()!=b'true\n': raise RuntimeError((kind,n,st))
                readings.append(r.ru_maxrss)
            print(kind,n,'peak RSS KiB',readings,'median MiB',round(statistics.median(readings)/1024,2),flush=True)
def shape(tmp,root):
    so=tmp/'shape.so'
    sp.run(['gcc','-std=c99','-O2','-ffreestanding','-shared','-fPIC',str(root/'rustkeleut/rtcore/shape.c'),'-o',str(so)],check=True)
    core=c.CDLL(str(so))
    u=c.c_uint32
    core.krt_shapes_bytes.restype=c.c_size_t
    core.krt_shapes_init.restype=c.c_void_p
    core.krt_shape_intern.restype=u
    for n in [4000,8000,16000]:
        labels=(u*n)(*range(n))
        pos=(u*n)()
        store=c.create_string_buffer(core.krt_shapes_bytes(10,n))
        ms=[]
        for _ in range(7):
            core.krt_shapes_init(store,10,n)
            start=time.process_time_ns()
            result=core.krt_shape_intern(store,labels,n,pos)
            ms.append(round((time.process_time_ns()-start)/1e6,3))
            if result!=1 or list(labels)!=list(pos): raise RuntimeError(n)
        print('shape',n,'ms',ms,'median',statistics.median(ms),flush=True)
if __name__=='__main__':
    with tempfile.TemporaryDirectory() as d:
        rss(Path(d))
        if len(sys.argv)>1: shape(Path(d),Path(sys.argv[1]).resolve())
