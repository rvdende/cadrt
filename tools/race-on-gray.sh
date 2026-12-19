#!/bin/bash
# race-on-gray.sh NAME [ARGS of race.py]: puts the built adapter on gray as bin/cadrt, and times it against cadrs there.
set -e; n=$1; shift
scp -q ~/work/brep-bench-cadrt/kernels/cadrt/bazel-bin/brep_bench_cadrt rouan@gray.local:work/cadrt-bench/bin/cadrt.new
scp -q "$(dirname "$0")/race.py" rouan@gray.local:work/cadrt-bench/
ssh -o BatchMode=yes rouan@gray.local "cd ~/work/cadrt-bench; mv -f bin/cadrt.new bin/cadrt; timeout 110 python3 race.py bin $n.json --list passing.txt --cores 2 --kernels cadrt,cadrs --reps 2 $*; uptime"
