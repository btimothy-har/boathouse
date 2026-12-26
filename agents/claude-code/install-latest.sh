#!/usr/bin/env bash
# Installs the newest Claude Code, for the daily workflow.
set -euo pipefail
npm install --global @anthropic-ai/claude-code@latest
claude --version
