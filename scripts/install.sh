#!/bin/sh
# Installs Boathouse, or brings it up to date. `boathouse upgrade` runs this same file.
#
# It downloads the newest release for this machine, checks it, and lets the program in it do the rest.
# BOATHOUSE_RELEASES is another place to download from. The first argument is a version that is not worth installing again.
set -eu

# Everything is in a function, so that a download of this file that is cut short does nothing.
main() {
  releases=${BOATHOUSE_RELEASES:-https://github.com/btimothy-har/boathouse/releases/latest/download}
  known=${1:-}
  for tool in curl tar; do
    command -v "$tool" >/dev/null 2>&1 || fail "$tool is missing: install it first"
  done
  case $(uname -s) in
    Linux) os=linux ;;
    Darwin) os=macos ;;
    *) fail "there is no Boathouse for $(uname -s)" ;;
  esac
  case $(uname -m) in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "there is no Boathouse for $(uname -m)" ;;
  esac
  file=boathouse-$os-$arch.tar.gz
  folder=$(mktemp -d)
  trap 'rm -rf "$folder"' EXIT
  for name in "$file" "$file.sha256"; do
    curl -fsSL "$releases/$name" -o "$folder/$name" || fail "$releases/$name cannot be downloaded"
  done
  cd "$folder"
  if command -v sha256sum >/dev/null 2>&1; then found=$(sha256sum "$file"); else found=$(shasum -a 256 "$file"); fi
  wanted=$(cat "$file.sha256")
  [ "${found%% *}" = "${wanted%% *}" ] || fail "the download is damaged: try again"
  tar -xzf "$file"
  version=$(./boathouse version) || fail "this release does not run on this machine"
  if [ "$version" = "boathouse $known" ]; then
    printf 'Boathouse %s is the newest there is.\n' "$known"
    return
  fi
  ./boathouse install
}

fail() {
  printf 'boathouse: %s\n' "$*" >&2
  exit 1
}

main "$@"
