#!/bin/bash
# bench-on.sh USER@MACHINE NAME [ARGS of the harness]: brep-bench by the adapter as it is built, on another machine that has the
# same Python. The results go to build/bench/NAME.json and .log, and are held against BASE, another NAME.
here=$(cd "$(dirname "$0")/.."; pwd); bench=${BENCH:-$HOME/work/brep-bench-cadrt}; out=$here/build/bench; host=$1; name=$2; shift 2
there=work/cadrt-suites; mkdir -p "$out"; ssh "$host" "mkdir -p $there/bench $there/ocp-venv"
rsync -a --delete "$here/build/ocp-venv/" "$host:$there/ocp-venv/"
rsync -a --delete --exclude '/kernels/*/bazel-*' --exclude '/kernels/cadrt/bin' --exclude /site --exclude /.git "$bench/" "$host:$there/bench/"
ssh "$host" "mkdir -p $there/bench/kernels/cadrt/bazel-bin"
rsync -L "$bench/kernels/cadrt/bazel-bin/brep_bench_cadrt" "$host:$there/bench/kernels/cadrt/bazel-bin/"
ssh "$host" "cd $there/bench && nice ../ocp-venv/bin/python harness/run.py --kernel cadrt $* > run.log 2>&1"
rsync -q "$host:$there/bench/run.log" "$out/$name.log"; rsync -q "$host:$there/bench/results/cadrt.json" "$out/$name.json"
python3 - "$out/${BASE:-base}.json" "$out/$name.json" <<'P'
import collections,json,sys
a,b=({c['case']:c['outcome'] for c in json.load(open(f))['cases']} for f in sys.argv[1:3])
print('before',dict(collections.Counter(a.values()))); print('after ',dict(collections.Counter(b.values())))
for k in sorted(b):
    if a.get(k)!=b[k]: print('  ',k,a.get(k),'->',b[k])
P
