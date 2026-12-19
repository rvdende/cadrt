#!/bin/bash
# one.sh CRATE TEST [SECONDS]: runs the tests whose name ends so by themselves, and where one is still running at the end, shows its stack.
cd "$(dirname "$0")/.."; t=bazel-bin/kernel/$1
nice ~/.local/bin/bazel build //kernel/$1:$1_test 2>&1 | grep -A6 "^error" | head -${N:-40}
for id in $(grep "$2\$" $t/$1.tests.test-list | cut -d' ' -f1); do
  for h in $t/$1_test_harness $t/$1_test_io_harness; do
    code=0; timeout ${3:-10} $h $id < /dev/null || code=$?
    [ $code = 52 ] && continue
    if [ $code = 124 ]; then (sleep 2; pkill -INT -f "$h $id\$") & gdb -batch -ex run -ex bt --args $h $id 2>/dev/null < /dev/null | grep '^#' | cut -c1-160 | head -20; fi
    echo "exit $code (50 is passed)"; break
  done
done
