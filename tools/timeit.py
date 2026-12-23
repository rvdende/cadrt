#!/usr/bin/env python3
"""timeit.py A B SESSION.jsonl..: the CPU time that two adapters take over the same sessions, each the least of seven, by turns."""
import math,os,sys
def run(x,f):
    pid=os.fork()
    if pid==0:
        os.dup2(os.open(f,os.O_RDONLY),0); n=os.open(os.devnull,os.O_WRONLY); os.dup2(n,1); os.dup2(n,2); os.execv(x,[x])
    _,_,u=os.wait4(pid,0); return u.ru_utime+u.ru_stime
a,b=map(os.path.abspath,sys.argv[1:3]); logs=0; files=sys.argv[3:]
for f in files:
    x=y=9e9
    for _ in range(7): x=min(x,run(a,f)); y=min(y,run(b,f))
    logs+=math.log(y/x); print(f'{os.path.basename(f):28s} {x*1e3:9.2f} ms {y*1e3:9.2f} ms  {y/x:.3f}')
print('geometric mean',round(math.exp(logs/len(files)),3))
