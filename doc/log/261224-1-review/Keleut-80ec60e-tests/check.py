"""Keleut 80ec60e の挙動を記録する。Python 3.10 以降。"""
import argparse, collections, itertools, json, os, shutil, subprocess, sys, tempfile
from pathlib import Path

root = Path(__file__).resolve().parent
def executable(name):
    path = shutil.which(name)
    if not path:
        raise SystemExit(f"実行コマンドが見つからない  {name}")
    return str(Path(path).absolute())

def execute(cmd, cwd):
    p = subprocess.run(cmd, cwd=cwd, capture_output=True, timeout=20)
    return dict(exit=p.returncode, stdout=p.stdout.decode(), stderr=p.stderr.decode())

def matrix():
    # p の型、パターン、判別用の名前。b は true に固定し、z はパターンから省く。
    types = [
        ('Void','MkVoid(_)','nominal'),
        ('#V(Never)','#V(_)','variant'),
        ('{v: Never}','{v = _}','record'),
        ('(Never,)','(_,)', 'tuple'),
        ('Never','_', 'bare'),
        ('Void','_', 'wild'),
        ('Box','MkBox(_)', 'occupied'),
        ('Boolean','_', 'boolean')]
    for ty, pat, name in types:
        fields = dict(p='p: '+ty,b='b: Boolean',z='z: Int32')
        for order in itertools.permutations('pbz'):
            typ = '{'+', '.join(fields[k] for k in order)+'}'
            for po in ('pb','bp'):
                pp = dict(p='p = '+pat,b='b = true')
                rec = '{'+', '.join(pp[k] for k in po)+'}'
                for kind in ('handle','match'):
                    src = 'newtype Void = MkVoid(Never)\nnewtype Box = MkBox(Int32)\n'
                    src += 'effect E = { op: ('+typ+') => Unit }\n'
                    if kind=='handle':
                        src += 'let h(): Unit = () handle { case E.op('+rec+') => () }\n'
                    else:
                        src += 'let h(x: '+typ+'): Unit = x match { case '+rec+' => () }\n'
                    yield f'{kind}-{name}-{"".join(order)}-{po}', src

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('--diktor',default=os.getenv('DIKTOR','diktor'))
    parser.add_argument('--keleut',default=os.getenv('KELEUT','keleut'))
    parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--compare',action='store_true',help='当時の結果と比較する')
    args=parser.parse_args()
    d,k=map(executable,(args.diktor,args.keleut))
    out=args.output.resolve()
    out.mkdir(parents=True,exist_ok=True)
    cmds={'dcheck':[d,'--type-check'],'kcheck':[k,'check'],'direct':[d],'ir':[d,'--via-ir'],'interp':[k,'run','--backend','interp'],'stress':[k,'run','--backend','interp','--gc-stress','--no-yield-prune']}
    data={}
    with tempfile.TemporaryDirectory() as tmp:
        work=Path(tmp)/'cases'
        shutil.copytree(root/'cases',work)
        (work/'imports/B/impl.kel').symlink_to('../A/impl.kel')
        for path in sorted(work.rglob('*.kel')):
            f=path.relative_to(work).as_posix()
            if f.startswith('imports/') or f.startswith('classes/left') or f.startswith('classes/right') or f=='prelude/extra.kel':
                continue
            flags=['--prelude','prelude/extra.kel'] if f.startswith('prelude/') else []
            data[f]={n:execute(c+flags+[f],work) for n,c in cmds.items()}
        for a,b in ('AB','BA'):
            flags=['--import-path','imports/'+a,'--import-path','imports/'+b]
            data['imports/'+a+b]={n:execute(c+flags+['imports/search.kel'],work) for n,c in cmds.items()}
        record={}
        for name,src in matrix():
            (work/'m.kel').write_text(src)
            result=[execute(cmds[c]+['m.kel'],work) for c in ('dcheck','kcheck')]
            if result[0]!=result[1]:
                raise RuntimeError((name,result))
            record[name]=result[0]
    for filename,values in [('cases.json',data),('matrix.json',record)]:
        if args.compare:
            prev=json.loads((root/'logs'/filename).read_text())
            changes=[k for k in sorted(set(prev)|set(values)) if prev.get(k)!=values.get(k)]
            if changes:
                print('差分',changes)
                sys.exit(1)
        (out/filename).write_text(json.dumps(values,ensure_ascii=False,indent=2,sort_keys=True)+'\n')
    print('固定例',len(data),'実行回数',len(data)*len(cmds))
    print('生成例',len(record),'型検査回数',2*len(record))
    for prefix in sorted(set('-'.join(x.split('-')[:2]) for x in record)):
        rows=collections.Counter((r['exit'],'⚠' in (r['stdout']+r['stderr'])) for n,r in record.items() if n.startswith(prefix+'-'))
        print(prefix,dict(rows))
if __name__=='__main__':
    main()
