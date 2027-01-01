#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$ROOT"

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

for TOOL in git cargo rustc bash node pnpm; do
  if ! command -v "$TOOL" >/dev/null 2>&1; then
    printf 'Required tool not found: %s\n' "$TOOL" >&2
    exit 1
  fi
done

# shellcheck source-path=SCRIPTDIR
# shellcheck source=install-standardizer.sh
source "$ROOT/scripts/local/install-standardizer.sh"
install_standardizer

if ! rustfmt --version >/dev/null 2>&1; then
  if grep -q 'rustfmt' < <(standardizer tools --help 2>&1); then
    standardizer tools install rustfmt
  elif command -v rustup >/dev/null 2>&1; then
    rustup component add rustfmt
  else
    printf 'Required tool not found: rustfmt\n' >&2
    exit 1
  fi
fi

rustfmt --version >/dev/null

./.githooks/install

printf 'Development environment ready.\n'
