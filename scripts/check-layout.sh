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

# The binary links every engine, and so do a few of its examples and tests.
links_claude_code=(Cargo.lock crates/hopper/Cargo.toml crates/hopper/src/main.rs
  crates/hopper/tests/binary/questions.rs)
links_omp=("${links_claude_code[@]}" crates/hopper/examples)

refuse "Only agents/omp/ may name omp, its flags or its files:" \
  '(?<![A-Za-z])(omp|OMP|Omp)(?![a-z])|(?<=[a-z])Omp(?![a-z])|(?i:oh-my-pi)' \
  . ':!agents/omp/' ':!Cargo.toml' ':!.github/dependabot.yml' "${links_omp[@]/#/:!}" "${prose[@]}"
refuse "Only agents/claude-code/ may name Claude Code, its flags or its files:" '(?i)(?<![a-z])claude(?![a-z])' \
  . ':!agents/claude-code/' ':!Cargo.toml' ':!.github/dependabot.yml' "${links_claude_code[@]/#/:!}" "${prose[@]}"

# What links an engine may say the name of its crate, and nothing more.
refuse "This may name omp only as the crate hopper-omp:" \
  '(?<!hopper[-_])(?<![A-Za-z])(omp|OMP|Omp)(?![a-z])|(?<=[a-z])Omp(?![a-z])|hopper[-_]omp[-\w]|(?i:oh-my-pi)' \
  "${links_omp[@]}"
refuse "This may name Claude Code only as the crate hopper-claude-code:" \
  '(?i)(?<!hopper[-_])(?<![a-z])claude(?![a-z])|hopper[-_]claude(?![-_]code(?![-\w]))' "${links_claude_code[@]}"
# The workspace has to say where a crate is too.
refuse "Cargo.toml may name an engine only in the line that says where its crate is:" \
  '^(?!hopper-(omp|claude-code) = \{ path = "agents/\1/recipe" \}$).*(?i:(?<![a-z])omp(?![a-z])|oh-my-pi|claude)' \
  Cargo.toml
# Dependabot has to be told where each engine's pin is.
refuse ".github/dependabot.yml may name an engine only in the line that says where its pin is:" \
  '^(?! +- /agents/(omp|claude-code)/pinned$).*(?i:(?<![a-z])omp(?![a-z])|oh-my-pi|claude)' .github/dependabot.yml

refuse "Only crates/host/ may name Herdr:" '(?i)herdr' . ':!crates/host/' "${prose[@]}"

refuse "Only crates/store/ may use SQLite:" '(?i)rusqlite|libsqlite' \
  . ':!crates/store/' ':!Cargo.toml' ':!Cargo.lock' "${prose[@]}"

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
# No engine links another.
for engine in hopper-claude-code hopper-omp; do
  depends "$engine" "hopper-domain hopper-engine hopper-host hopper-protocol"
done
# The fake engine never ships.
depends hopper "hopper-claude-code hopper-domain hopper-engine hopper-host hopper-omp hopper-protocol hopper-server \
hopper-store"

extra=$(cargo tree --locked -p hopper-domain -e normal --prefix none | tail -n +2)
if [[ -n $extra ]]; then
  printf 'hopper-domain must build with no dependency at all:\n%s\n\n' "$extra" >&2
  failed=1
fi

if ((failed)); then exit 1; fi
echo "layout: ok"
