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

# refuse_in_tests <message> <pattern> <pathspec>...
# As refuse, but only in tests: whole files of them, and what is below `#[cfg(test)]` in others. The pattern sees a file at
# once, since a call may go over several lines. Comments are left out.
refuse_in_tests() {
  local message=$1 pattern=$2 found
  shift 2
  found=$(git ls-files -coz --exclude-standard --deduplicate -- "$@" |
    PATTERN=$pattern xargs -0 perl -0777 -ne '
      my $from = $ARGV =~ m{(^|/)(tests|rig|examples)/|tests?(_support)?\.rs$} ? 0
        : /^#\[cfg\(test\)\]\n(?:#.*\n)*mod \w+ \{/m ? $-[0] : length;
      s{^(\s*)//.*}{$1}mg;
      while (/$ENV{PATTERN}/g) {
        my $at = $-[0];
        next if $at < $from;
        my $line = 1 + (substr($_, 0, $at) =~ tr/\n//);
        my ($text) = substr($_, $at) =~ /(.*)/;
        print "$ARGV:$line:$text\n";
      }')
  if [[ -n $found ]]; then
    printf '%s\n%s\n\n' "$message" "$found" >&2
    failed=1
  fi
}

# A test's programs could reach the server, the core and the login service of whoever runs it. Only what is named here may be
# started without the helpers, because it knows nothing of them. The helpers themselves are left out.
rust=(crates/ agents/ ':!crates/host/rig/src/apart.rs' ':!crates/engine/fake/src/terminal.rs')
harmless='"(git|ps|lsof|id|kill|sleep|sh|/bin/sh)"|std::env::current_exe\(|env!\("CARGO(_BIN_EXE_hopper-hold)?"\)'
harmless+='|std::env::var_os\("CARGO"\)|program\(\)\.expect|0,|code,'
persons='launchctl|systemctl|herdr-core'
how="Tests start Hopper, the core and the system's services through Apart, Rig or Home (crates/host/rig/src/apart.rs)"
refuse_in_tests "$how:" "\bCommand::new\((?!\s*($harmless))" "${rust[@]}"
refuse_in_tests "$how, and so nothing is asked of the machine itself:" \
  "\bSystemRunner\b(?<!use crate::run::SystemRunner)(?!\s*\.run\(\s*\"(?!$persons)|\.run\(program|, &shell|, shell|;|\})" \
  "${rust[@]}" ':!crates/host/src/shell.rs' ':!crates/host/tests/record.rs'
refuse_in_tests "$how, and not from a script or by another way:" \
  "(?<!command\()(?<!system\()\"($persons)\"|\"(?=[^\"\n]* )[^\"\n]*\b(launchctl|systemctl|herdr-core (server|run|send|kill|attach))\b|target/(debug|release)[^\"\n]*hopper" \
  "${rust[@]}" ':!crates/host/src/' ':!crates/host/rig/src/keeper.rs'
refuse_in_tests "Only the helpers run Hopper in a terminal (crates/host/rig/src/by_hand.rs):" '\bTerminal::run\(' \
  "${rust[@]}" ':!crates/host/rig/src/by_hand.rs' ':!crates/engine/fake/src/contract.rs'
web=(web/tests ':!web/tests/real/apart.ts' ':!web/tests/browser.sh')
refuse_in_tests "Tests start Hopper, the core and the system's services through Apart (web/tests/real/apart.ts):" \
  '\b(spawn|spawnSync|execFile|execFileSync|execSync|fork)\)?\((?!\s*("(git|ps)"|process\.execPath))|(?<![.\w])exec\(|import (\*|(?!type\b)\w+)[^;]*child_process|require\([^)]*child_process|\b(launchctl|systemctl)\b' \
  "${web[@]}"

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
