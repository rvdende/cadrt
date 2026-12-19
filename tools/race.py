#!/usr/bin/env python3
"""Times cadrt, cadrs and leancad on the same cases, one after another on a quiet machine, and prints how they compare.

  race.py BIN_FOLDER OUT.json [--reps N] [--cores LIST] [--kernels a,b] [CASE...]

Each repeat runs a case by every kernel in turn, so that a change in the machine's load falls on all of them. The time
of a case is the kernel's own ("seconds" in its answer), the least of the repeats: what is added to it is noise.
"""
import argparse,json,math,os,re,statistics as st,subprocess,sys,tempfile
p=argparse.ArgumentParser(); p.add_argument('bins'); p.add_argument('out'); p.add_argument('cases',nargs='*')
p.add_argument('--reps',type=int,default=3); p.add_argument('--cores'); p.add_argument('--kernels',default='cadrt,cadrs,leancad'); p.add_argument('--list')
a=p.parse_args(); ks=a.kernels.split(',')
cases=a.cases or open(a.list).read().split()
pin=['taskset','-c',a.cores] if a.cores else []
res={c:{k:{'status':None,'s':[]} for k in ks} for c in cases}
with tempfile.TemporaryDirectory() as d:
    for rep in range(a.reps):
        for i,c in enumerate(cases):
            for k in ks[(rep+i)%len(ks):]+ks[:(rep+i)%len(ks)]:
                e=res[c][k]
                if e['status'] not in (None,'ok'): continue
                try:
                    r=subprocess.run(pin+[f'{a.bins}/{k}',c,'/dev/null',f'{d}/o.step'],capture_output=True,text=True,timeout=300)
                    j=json.loads(r.stdout); e['status']=j['status']
                    if j['status']=='ok': e['s'].append(j['seconds']); e.update({x:j[x] for x in('volume','area','faces') if x in j})
                except subprocess.TimeoutExpired: e['status']='timeout'
                except ValueError: e['status']=f'crash {r.returncode}'
json.dump(res,open(a.out,'w'),indent=1)
best=lambda c,k:min(res[c][k]['s']) if res[c][k]['s'] else None
for x,y in [(x,y) for i,x in enumerate(ks) for y in ks[i+1:]]:
    q=sorted((best(c,x)/best(c,y),c) for c in cases if best(c,x) and best(c,y))
    if not q: continue
    print(f'{x}/{y}: {len(q)} cases, geometric mean {math.exp(st.fmean(math.log(r) for r,_ in q)):.2f}, median {st.median(r for r,_ in q):.2f}, '
          f'{sum(r<1 for r,_ in q)} faster, {sum(r>2 for r,_ in q)} over 2x; totals {sum(best(c,x) for _,c in q):.2f} s, {sum(best(c,y) for _,c in q):.2f} s')
    for r,c in q[::-1][:25]: print(f'   {r:8.1f}x {best(c,x)*1e3:9.2f} ms {best(c,y)*1e3:9.2f} ms  {c}')
bad={k:[c for c in cases if res[c][k]['status']!='ok'] for k in ks}
print('not ok:',{k:(len(v),v[:5]) for k,v in bad.items()})
