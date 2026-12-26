#!/usr/bin/env bash
# TRIAL. Never merges. Uninstalls while a server starts, and counts how often two servers then run on one folder.
set -uo pipefail
hopper=$PWD/target/debug/hopper; both=0; tries=120; met=0
for ((n = 0; n < tries; n++)); do
  home=$(mktemp -d); mkdir -p "$home/config"; echo '{"port": 0}' >"$home/config/settings.json"
  run() { env HOPPER_HOME="$home" HOME="$home" SHELL=/bin/sh HC_SOCKET="$home/no-core.sock" "$hopper" "$@"; }
  run uninstall >/dev/null 2>&1 & u=$!
  for ((i = 0; i < 2000; i++)); do [[ -e $home/state/server.lock ]] && break; done
  sleep "0.0$((n % 30 / 10))$((n % 10))"
  env HOPPER_HOME="$home" HOME="$home" SHELL=/bin/sh HC_SOCKET="$home/no-core.sock" "$hopper" serve >"$home/a" 2>&1 & a=$!
  wait $u; sleep 0.3
  env HOPPER_HOME="$home" HOME="$home" SHELL=/bin/sh HC_SOCKET="$home/no-core.sock" "$hopper" serve >"$home/b" 2>&1 & b=$!
  sleep 2.6
  grep -q 'listening on' "$home/a" && met=$((met + 1))
  if grep -q 'listening on' "$home/a" && grep -q 'listening on' "$home/b" && kill -0 $a && kill -0 $b; then both=$((both + 1)); fi
  kill $a $b 2>/dev/null; wait $a $b 2>/dev/null; rm -rf "$home"
done
echo "RACE two servers in $both of $tries, the first one ran in $met"
