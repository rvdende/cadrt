#!/bin/bash
# bench.sh: the whole of brep-bench with the adapter as it is built, and the local board drawn from it. With `--case X`,
# which the harness writes over the results of the rest, those are put back and the board is left alone.
here=$(cd "$(dirname "$0")/.."; pwd); cd "${BENCH:-$HOME/work/brep-bench-cadrt}"
py="$here/build/ocp-venv/bin/python"
if [ $# -gt 0 ]; then
    kept=$(mktemp -p "$here/build"); cp results/cadrt.json "$kept"
    trap 'mv "$kept" results/cadrt.json' EXIT
    "$py" harness/run.py --kernel cadrt "$@"
else
    "$py" harness/run.py --kernel cadrt && "$py" harness/site.py
fi
