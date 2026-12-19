#!/bin/bash
# prove.sh CRATE [ARGS]: asks the prover what is open in a crate; the answer is in build/logs/prove.log.
cd "$(dirname "$0")/.."; mkdir -p build/logs; c=$1; shift
timeout 590 nice ~/.local/bin/bazel run //kernel/$c:$c.dev "$@" > build/logs/prove.log 2>&1; echo "exit $?"
grep -vc 'repo mapping\|^Loading\|^Analyzing\|^\[' build/logs/prove.log
