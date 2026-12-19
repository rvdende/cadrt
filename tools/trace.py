#!/usr/bin/env python3
"""trace.py on|off: prints each piece and region that the engine makes to stderr. Off takes it out again."""
import sys,os
K=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))+'/kernel/engine/src/'
N='numeric::plain'
A=("            same.push(region);\n            if front",'            eprintln!("REGION {} at {} {} {} n {} {} {} -> {} {} pieces {}", i, N(p.x), N(p.y), N(p.z), N(region.surface.normal(q).x), N(region.surface.normal(q).y), N(region.surface.normal(q).z), front, back, loops.iter().flatten().count());\n'.replace('N(',N+'('))
B=("    Arrangement { points: points.all, pieces, faces:",'''    for (i, f) in faces.iter().enumerate() {
        for (what, all) in [("IN", f.0.inner.clone()), ("EDGE", f.0.loops.iter().flatten().map(|r| r.piece).collect::<Vec<usize>>())] {
            for r in all {
                let p = &pieces[r];
                let (a, b) = (p.curve.point(p.range[0]), p.curve.point(p.range[1]));
                eprintln!("PIECE {} {} {} ends {} {} from {} {} {} to {} {} {}", what, i, r, p.ends[0], p.ends[1], N(a.x), N(a.y), N(a.z), N(b.x), N(b.y), N(b.z));
            }
        }
    }
'''.replace('N(',N+'('))
for f,(at,add) in (('ask.rt',A),('arrange.rt',B)):
    s=open(K+f).read().replace(add,'')
    if sys.argv[1]=='on': assert s.count(at)==1; s=s.replace(at,add+at)
    open(K+f,'w').write(s)
