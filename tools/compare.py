#!/usr/bin/env python3
"""compare.py BEFORE.json AFTER.json: what two runs of brep-conformance differ in, over the cases that both have."""
import collections,json,sys
def load(f): return {(c['test'],c['id']):c for c in json.load(open(f))['cases']}
a,b=map(load,sys.argv[1:3]); of=lambda c:c['outcome']
print('after ',dict(collections.Counter(map(of,b.values()))),len(b))
both=[k for k in b if k in a]; print('before',dict(collections.Counter(of(a[k]) for k in both)),len(both))
gain=[k for k in both if of(b[k])=='pass'!=of(a[k])]; loss=[k for k in both if of(a[k])=='pass'!=of(b[k])]
print(len(gain),'gained:',dict(collections.Counter(k[0] for k in gain).most_common(20))); print(len(loss),'lost')
for k in loss: print('  ',*k,of(b[k]),[o['error'] for o in b[k].get('ops',[]) if o.get('error')][:1])
turned=collections.Counter((of(a[k]),of(b[k])) for k in both if 'pass' not in (of(a[k]),of(b[k])) and of(a[k])!=of(b[k])); print('otherwise turned',dict(turned))
