#!/bin/bash
# test.sh TARGET..: runs tests and prints what failed.
cd "$(dirname "$0")/.."; mkdir -p build/logs; log=build/logs/test.log
nice ~/.local/bin/bazel test "$@" > $log 2>&1; code=$?
grep -v 'repo mapping\|^Loading\|^Analyzing\|^\[\|^$\|sandbox\|^INFO\|verbose_fail' $log | cut -c1-260 | head -${N:-70}; echo "exit $code"
exit $code
