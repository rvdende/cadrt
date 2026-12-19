#!/bin/bash
# stack.sh CASE SECONDS..: where the adapter is after so long on a case.
b=${BENCH:-$HOME/work/brep-bench-cadrt}/kernels/cadrt/bazel-bin/brep_bench_cadrt; c=$1; shift
for t in "$@"; do
  (sleep $t; pkill -INT -f "^$(readlink -f $b) $c|^$b $c") &
  gdb -batch -ex run -ex bt --args $b $c /dev/null /dev/null 2>/dev/null < /dev/null | grep '^#' | cut -c1-${W:-170} | grep -v "std::\|ops::\|core::" | head -${N:-22}; echo "-- $t s"; wait
done
