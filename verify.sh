#!/bin/bash
set -eu
cd "$(dirname "$0")"
cargo test -q
cargo build --release -q
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cp *.zr "$tmp/"
z="$PWD/target/release/zero"
cd "$tmp"
for opt in -O0 -O2; do
  for f in control_test runtime_test suite prop_test ir_test; do
    "$z" "$f.zr" "$opt" --build > log || { cat log; exit 1; }
    "./$f" > actual
    case "$f" in
      control_test) printf 'Under 18\n0\n1\n2\n3\n4\n0\n10\n20\n30\n40\n5050\nAll tests passed\n' ;;
      runtime_test) printf '75\n25\n1250\n2\n';;
      suite) printf '[1, 4, 9, 16]\n3.5\n2 -4 1024\ntrue\n[[19, 22], [43, 50]]\n[0, 3, 6, 9]\n';;
      prop_test) printf '15000\n300\n2073600\n1000\n';;
      ir_test) printf '20500\n100\nSuccess\n0\n1\n2\n3\n4\n5\n6\n7\n8\n9\n';;
    esac > expected
    diff -u expected actual
    echo "PASS $f $opt"
  done
done
"$z" runtime_test.zr -O0 --direct --build > log
./runtime_test > actual
printf '75\n25\n1250\n2\n' | diff - actual
echo "PASS direct ARM64"
if "$z" test.zr >log 2>&1; then exit 1; fi
grep -q 'Errors: 6' log
echo "PASS type errors"
