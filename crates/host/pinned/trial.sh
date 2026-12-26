#!/usr/bin/env bash
# TRIAL. Never merges. Runs one variant of a check, each part timed.
set -uo pipefail
failed=0
part() {
  local name=$1 start=$SECONDS code=0; shift
  echo "::group::$name"; "$@" || code=$?; echo "::endgroup::"
  echo "TIMED $name exit=$code $((SECONDS - start))s"
  ((code == 0)) || failed=1
}
export HOPPER_REQUIRE_CORE=1 HOPPER_REQUIRE_SERVICE=1
HOPPER_TEST_CORE=$(command -v herdr-core || true); export HOPPER_TEST_CORE
ct=(cargo test --locked --workspace --all-features)
seed() { "${ct[@]}" --no-run && cargo build --locked --workspace --all-features --bin hopper --examples; }
install() { (cd web && pnpm install --frozen-lockfile); }
real() { (cd web && pnpm check:real "$@"); }
# Everything of Rust's, with its slow programs at once. Each line of output keeps the name of its part.
beside() {
  local pids=() bad=0 n
  run() { local n=$1 s=$SECONDS c=0; shift; "${ct[@]}" --no-fail-fast "$@" >"/tmp/beside-$n" 2>&1 || c=$?; echo "TIMED   beside-$n exit=$c $((SECONDS - s))s"; return $c; }
  run binary --test binary & pids+=($!)
  run units --lib --bins & pids+=($!)
  run core --test fake --test real_core & pids+=($!)
  # Every other test program there is, asked of cargo so that a new one is never left out.
  local rest
  rest=()
  while read -r n; do rest+=(--test "$n"); done < <(cargo metadata --no-deps --locked --format-version 1 |
    jq -r '.packages[].targets[]|select(.kind[0]=="test").name' | sort -u | grep -vxE 'binary|fake|real_core')
  run rest "${rest[@]}" & pids+=($!)
  for n in "${pids[@]}"; do wait "$n" || bad=1; done
  grep -hE 'FAILED|panicked|^error' /tmp/beside-* || true
  grep -hE '^test result' /tmp/beside-* | awk '{p+=$4; f+=$6} END {print "TIMED   beside passed=" p " failed=" f}'
  return $bad
}
case $1 in
  seed) part seed seed ;;
  whole) part whole make check ;;
  rust) part lint make layout fmt lint; part test make test ;;
  rustb) part lint make layout fmt lint; part build seed; part test beside ;;
  web) part web make web; part adapter make adapter ;;
  only) part build seed; part test "${ct[@]}" --exclude hopper-store --no-fail-fast; part install install; part real real --project desktop ;;
  beside) part build seed; part test beside ;;
  browser) part install install; part real real --project desktop ;;
  browser3) part install install; part real real --project desktop --workers 3 ;;
  onejob) part build seed; part test beside; part install install; part real real --project desktop --workers 3 ;;
esac
exit $failed
