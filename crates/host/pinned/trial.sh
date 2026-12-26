#!/usr/bin/env bash
# TRIAL. Never merges. Runs one group of tests, each part timed, and none hides the next.
set -uo pipefail
failed=0; [[ -n ${RUST_TEST_THREADS:-} ]] || unset RUST_TEST_THREADS
part() {
  local name=$1 start=$SECONDS code=0; shift
  echo "::group::$name"; "$@" || code=$?; echo "::endgroup::"
  echo "TIMED $name exit=$code $((SECONDS - start))s"
  ((code == 0)) || failed=1
}
real() { (cd web && pnpm install --frozen-lockfile && HOPPER_TEST_CORE=$(command -v herdr-core) pnpm check:real); }
service() { HOPPER_REQUIRE_SERVICE=1 cargo test --locked -p hopper --all-features install; }
core() { HOPPER_REQUIRE_CORE=1 HOPPER_REQUIRE_SERVICE=1 cargo test --locked --workspace --all-features --no-fail-fast; }
echo "gui session:"; [[ $(uname) != Darwin ]] || { launchctl managername; launchctl print "gui/$(id -u)" | head -n 3; }
case $1 in
  check) for each in layout fmt lint test web adapter; do part "$each" make "$each"; done ;;
  core) part service service; part core core; part real real ;;
  engines) part engines make engines ;;
esac
ps -axo pid,ppid,etime,command | grep -E 'herdr-core|hopper.*serve' | grep -v grep || echo "TIMED no process left"
[[ $(uname) != Darwin ]] || launchctl list | grep -i hopper || echo "TIMED no service left"
exit $failed
