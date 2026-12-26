#!/usr/bin/env bash
# Installs the newest core of Herdr, into ~/.local/bin, for the daily workflow.
set -euo pipefail
curl -fsSL https://releases.herdr.dev/core/install.sh | sh
~/.local/bin/herdr-core --version
