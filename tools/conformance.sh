#!/bin/bash
# conformance.sh NAME [ARGS..]: brep-conformance without NIST's files, by the adapter, which it builds first. The results go to
# build/conformance/NAME.json and .log, and are held against BASE, another NAME. With HOST=user@machine it runs there.
here=$(cd "$(dirname "$0")/.."; pwd); suite=${SUITE:-$HOME/work/brep-conformance}; out=$here/build/conformance; name=$1; shift
(cd "$here" && mkdir -p build/logs && nice ~/.local/bin/bazel build //kernel/cadrt/serve > build/logs/serve.log 2>&1) || { grep -A9 "^error" "$here/build/logs/serve.log"; exit 1; }
mkdir -p "$out"; run="--skip-nist --timeout ${T:-60} --threads ${THREADS:-10}"
if [ -n "$HOST" ]; then
    there=work/cadrt-conformance/$name; ssh "$HOST" "mkdir -p $there"
    rsync -qL "$suite/target/release/brep-conformance" "$here/bazel-bin/kernel/cadrt/serve/serve" "$HOST:$there/"
    ssh "$HOST" "cd $there && nice ./brep-conformance --adapter ./serve $run $* --out out.json > out.log 2>&1"
    rsync -q "$HOST:$there/out.json" "$out/$name.json"; rsync -q "$HOST:$there/out.log" "$out/$name.log"
else
    install -m 755 "$here/bazel-bin/kernel/cadrt/serve/serve" "$out/$name.serve"
    (cd "$suite" && nice target/release/brep-conformance --adapter "$out/$name.serve" $run "$@" --out "$out/$name.json" > "$out/$name.log" 2>&1)
fi
python3 "$here/tools/compare.py" "$out/${BASE:-base}.json" "$out/$name.json"
