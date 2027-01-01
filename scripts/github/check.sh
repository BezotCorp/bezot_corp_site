#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$root"

"$root/scripts/common/check.sh"
"$root/scripts/common/test.sh"
