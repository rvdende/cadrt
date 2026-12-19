#!/usr/bin/env python3
"""Runs each case with the Rust build and the Rattle one, and compares the answers and the STEP files."""
import subprocess,json,os,re,sys
from concurrent.futures import ThreadPoolExecutor
R=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))+'/'; H=os.environ.get('BENCH',os.path.expanduser('~/work/brep-bench-cadrt')).rstrip('/')+'/'; RS=R+'build/reference/target/release/brep-bench-cadrt'; RT=H+'kernels/cadrt/bazel-bin/brep_bench_cadrt'
out=R+'build/parity'; os.makedirs(out,exist_ok=True)
cases=re.findall(r'\("([a-z0-9-]+/[a-z0-9-]+)"',open(H+'kernels/cadrt/src/cases.rt').read())
def run(b,c,tag):
    f=f'{out}/{c.replace("/","_")}.{tag}.step'
    if os.path.exists(f): os.remove(f)
    try: r=subprocess.run([b,c,'/dev/null',f],capture_output=True,text=True,timeout=600)
    except subprocess.TimeoutExpired: return {'status':'timeout'},None
    try: a=json.loads(r.stdout)
    except Exception: a={'status':f'crash {r.returncode}','reason':r.stderr[-200:]}
    return a,(open(f).read() if os.path.exists(f) else None)
def one(c): return c,run(RS,c,'rs'),run(RT,c,'rt')
same=near=0; bad=[]; ts=[0,0]
with ThreadPoolExecutor(5) as ex:
    for c,(a,fa),(b,fb) in ex.map(one,cases):
        if a['status']!=b['status'] or a['status']!='ok':
            bad.append((c,a['status'],b['status'],b.get('reason',''),a.get('reason',''))); continue
        ts[0]+=a['seconds']; ts[1]+=b['seconds']
        strip=lambda s:re.sub(r"FILE_NAME\([^;]*;",'',s)
        if strip(fa)==strip(fb) and a['volume']==b['volume']: same+=1
        elif a['faces']==b['faces'] and abs(a['volume']-b['volume'])<=1e-9*abs(a['volume']) and abs(a['area']-b['area'])<=1e-9*a['area']: near+=1
        else: bad.append((c,'differs',a,b))
print(len(cases),'cases;',same,'identical files;',near,'alike to 1e-9;',len(bad),'others; seconds rust %.1f rattle %.1f'%tuple(ts))
for b in bad[:40]: print(*b)
