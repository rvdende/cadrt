#!/bin/bash
# compile.sh [TARGET..]: compiles without proofs, everything if no target is given, and prints each error once.
# With --bench, the bench adapter.
cd "$(dirname "$0")/.."; here=$PWD; mkdir -p build/logs; log=$here/build/logs/compile.log
if [ "$1" = --bench ]; then
  cd "${BENCH:-$HOME/work/brep-bench-cadrt}/kernels/cadrt"; python3 dev.py; set -- //:brep_bench_cadrt
else
  [ $# -gt 0 ] || set -- //kernel/...
  set -- --keep_going --output_groups=code "$@"
fi
nice ~/.local/bin/bazel build "$@" > "$log" 2>&1; code=$?
python3 - "$log" <<'E'
import re,os,sys
seen=dict.fromkeys(m[0] for m in re.finditer(r'(?m)^(?:error|ERROR: [^R]).*(?:\n(?!error|found|ERROR|Use |INFO|$).*)*',open(sys.argv[1]).read()))
for e in list(seen)[:int(os.environ.get('N','40'))]: print('\n'.join(l[:200] for l in e.split('\n')))
print(len(seen),'distinct errors')
E
echo "exit $code"; exit $code
