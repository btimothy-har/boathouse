#!/usr/bin/env bash
# Installs the newest omp, and the bun that it runs on, for the daily workflow.
set -euo pipefail
npm install --global bun@latest @oh-my-pi/pi-coding-agent@latest
omp --version
