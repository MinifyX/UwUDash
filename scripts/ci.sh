#!/usr/bin/env bash
# The CI, on this machine: all checks, one after the other.
#
#   scripts/ci.sh          Rust, web app and scripts
#   scripts/ci.sh image    and then the container image, built as the server would get it
#
# The pre-push hook (scripts/install-hooks.sh) runs it without arguments before every push.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
start=$SECONDS

step() { printf '\n\033[1;35m▸ %s\033[0m\n' "$*"; }

# The web app first: build.rs embeds web/dist, and pnpm build never runs next to cargo test.
step "web: install"
(cd web && CI=1 pnpm install --frozen-lockfile --prefer-offline >/dev/null)
step "web: lint"
(cd web && pnpm lint)
step "web: test"
(cd web && pnpm test)
step "web: build"
(cd web && pnpm build >/dev/null)

step "rust: fmt"
cargo fmt --all --check
step "rust: clippy"
cargo clippy --all-targets --locked -- -D warnings
step "rust: test"
cargo test --locked

step "scripts"
for script in scripts/*.sh; do bash -n "$script"; done
if command -v shellcheck >/dev/null; then
  shellcheck --severity=warning scripts/*.sh
else
  echo "shellcheck is not installed, skipped"
fi

if [ "${1:-}" = image ]; then
  step "image"
  docker buildx build --platform linux/amd64 -f docker/Dockerfile -t uwudash:ci --load .
fi

printf '\n\033[1;32m✓ CI passed in %ss\033[0m\n' "$((SECONDS - start))"
