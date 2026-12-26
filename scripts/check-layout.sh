#!/usr/bin/env bash
# Fails when something sits on the wrong side of a boundary. AGENTS.md says why each boundary is there.
set -euo pipefail
cd "$(dirname "$0")/.."

failed=0

# refuse <message> <pattern> <pathspec>...
# Perl, because the git that comes with macOS may lack `git grep -P`, and a search that cannot run must not pass.
refuse() {
  local message=$1 pattern=$2 found
  shift 2
  found=$(git ls-files -coz --exclude-standard --deduplicate -- "$@" |
    PATTERN=$pattern xargs -0 perl -ne 'print "$ARGV:$.:$_" if /$ENV{PATTERN}/; close ARGV if eof')
  if [[ -n $found ]]; then
    printf '%s\n%s\n\n' "$message" "$found" >&2
    failed=1
  fi
}

# People may write about anything in these. A lock file is full of hashes, which can spell any short word. Prompts are Markdown too, and they get no such freedom.
prose=(':!web/pnpm-lock.yaml' ':!docs/' ':(exclude,glob)**/README.md' ':!AGENTS.md' ':!scripts/check-layout.sh')

refuse "Only agents/omp/ may name omp, its flags or its files:" \
  '(?<![A-Za-z])(omp|OMP|Omp)(?![a-z])|(?<=[a-z])Omp(?![a-z])|(?i:oh-my-pi)' \
  . ':!agents/omp/' ':!Cargo.toml' "${prose[@]}"
# The workspace has to say where the recipe is, and nothing more.
refuse "Cargo.toml may name omp only as the path of hopper-recipe:" \
  '(?i)(?<![a-z])omp(?![a-z])(?!/recipe" \}$)|(?i:oh-my-pi)' Cargo.toml

# The lock file has the name of its crate.
refuse "Only agents/claude-code/ may name Claude Code, its flags or its files:" '(?i)(?<![a-z])claude(?![a-z])' \
  . ':!agents/claude-code/' ':!Cargo.toml' ':!Cargo.lock' "${prose[@]}"
refuse "Cargo.toml may name Claude Code only where it says what hopper-second-recipe is:" \
  '^(?!hopper-second-recipe = \{ package = "hopper-claude-code", path = "agents/claude-code/recipe" \}$).*(?i:claude)' \
  Cargo.toml

refuse "Only crates/host/ may name Herdr:" '(?i)herdr' . ':!crates/host/' "${prose[@]}"

refuse "Only crates/store/ may use SQLite:" '(?i)rusqlite|libsqlite' \
  . ':!crates/store/' ':!Cargo.toml' ':!Cargo.lock' "${prose[@]}"

# The rules for code are about other people's code, where a request may well be in flight.
# Comments may say what airport did and why this differs. Names in the code may not come back.
refuse "These are airport's words, not Hopper's (see the glossary in AGENTS.md):" \
  '^(?!\s*(//|#|\*|/\*|--)).*(?i:airport|(?<![a-z])(tower|pilot|flight)s?(?![a-z]))' \
  crates agents web ':!crates/engine/rules/' "${prose[@]}"

# depends <crate> <allowed>: every direct or indirect workspace dependency of a crate, against the allowed list.
depends() {
  local crate=$1 allowed=" $2 " name
  while read -r name; do
    if [[ $allowed != *" $name "* ]]; then
      printf '%s may not depend on %s\n\n' "$crate" "$name" >&2
      failed=1
    fi
  done < <(cargo tree --locked -p "$crate" -e normal --prefix none --format '{p}' --all-features |
    awk '{print $1}' | grep '^hopper-' | sort -u | grep -vx "$crate" || true)
}

depends hopper-domain ""
depends hopper-protocol "hopper-domain"
depends hopper-host "hopper-domain"
depends hopper-store "hopper-domain hopper-protocol"
depends hopper-engine "hopper-domain hopper-protocol"
depends hopper-server "hopper-domain hopper-engine hopper-host hopper-protocol hopper-store"
# The fake engine never ships.
depends hopper "hopper-claude-code hopper-domain hopper-engine hopper-host hopper-protocol hopper-recipe hopper-server \
hopper-store"

extra=$(cargo tree --locked -p hopper-domain -e normal --prefix none | tail -n +2)
if [[ -n $extra ]]; then
  printf 'hopper-domain must build with no dependency at all:\n%s\n\n' "$extra" >&2
  failed=1
fi

if ((failed)); then exit 1; fi
echo "layout: ok"
