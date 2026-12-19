#!/usr/bin/env python3
"""cases.py [PREFIX..]: runs the cases not pending that start so, and holds volume and area against the cases' own numbers."""
import subprocess,json,os,re,sys,tomllib
from concurrent.futures import ThreadPoolExecutor
R=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))+'/'; H=os.environ.get('BENCH',os.path.expanduser('~/work/brep-bench-cadrt')).rstrip('/')+'/'; B=H+'kernels/cadrt/bazel-bin/brep_bench_cadrt'; out=R+'build/cases'; os.makedirs(out,exist_ok=True)
cases=[c for c in re.findall(r'\("([a-z0-9-]+/[a-z0-9-]+)"',open(H+'kernels/cadrt/src/cases.rt').read()) if not sys.argv[1:] or any(c.startswith(p) for p in sys.argv[1:])]
def one(c):
    f=f'{out}/{c.replace("/","_")}.step'
    try: r=subprocess.run([B,c,'/dev/null',f],capture_output=True,text=True,timeout=float(os.environ.get('T','40')))
    except subprocess.TimeoutExpired: return c,'timeout',0
    try: a=json.loads(r.stdout)
    except Exception: return c,f'crash {r.returncode} {r.stderr[-150:]}',0
    if a['status']!='ok': return c,'refused: '+a['reason'],0
    t=tomllib.loads(open(f'{H}cases/{c}.md').read().split('+++')[1]); bad=[]
    for k in ('volume','area'):
        w=t.get(k,{}).get('value') if isinstance(t.get(k),dict) else None
        if w is not None and abs(a[k]-w)>max(float(t.get('tolerance',1e-6))*abs(w),float(t[k].get('tolerance',0) or 0)): bad.append(f'{k} {a[k]:.9g} not {w:.9g}')
        if w is None: bad.append(f'({k} {a[k]:.9g} has no number)')
    return c,' '.join(bad) or 'ok',a['seconds']
ok=0; tot=0
with ThreadPoolExecutor(8) as ex:
    for c,s,t in ex.map(one,cases):
        tot+=t
        if s=='ok': ok+=1
        else: print(f'{c}: {s[:230]}')
        if t>2: print('   slow',c,round(t,1))
print(ok,'of',len(cases),'in %.1f s'%tot)
