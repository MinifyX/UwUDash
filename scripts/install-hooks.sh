#!/usr/bin/env bash
# Runs scripts/ci.sh before every `git push`. `git push --no-verify` skips it once.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
git -C "$root" config core.hooksPath .githooks
echo "pre-push hook active: scripts/ci.sh runs before every push"
