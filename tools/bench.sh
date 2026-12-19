#!/bin/bash
# bench.sh: the whole of brep-bench with the adapter as it is built.
here=$(cd "$(dirname "$0")/.."; pwd); cd "${BENCH:-$HOME/work/brep-bench-cadrt}"
"$here/build/ocp-venv/bin/python" harness/run.py --kernel cadrt "$@"
