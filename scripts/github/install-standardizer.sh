#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

source "$ROOT/scripts/common/install-standardizer.sh"

DIRECTORY="$RUNNER_TEMP/standardizer/bin"

expected=$(standardizer_target "$RUNNER_OS" "$RUNNER_ARCH")
actual=$(rustc -vV | sed -n 's/^host: //p' | tr -d '\r')

if [ "$actual" != "$expected" ]; then
  printf 'Expected native Rust host %s, got %s.\n' "$expected" "$actual" >&2
  exit 1
fi

standardizer_install_latest "$RUNNER_OS" "$RUNNER_ARCH" "$DIRECTORY"

if [ "$RUNNER_OS" = "Windows" ]; then
  cygpath -w "$DIRECTORY" >> "$GITHUB_PATH"
else
  printf '%s\n' "$DIRECTORY" >> "$GITHUB_PATH"
fi
