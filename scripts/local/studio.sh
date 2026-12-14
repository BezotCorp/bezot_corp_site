#!/usr/bin/env bash

set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
target="$root/target/studio"

projects=(
    bezotcorp_project_assembler
    bezotcorp_project_studio_core
    bezotcorp_project_editorial_ai
    bezotcorp_project_studio_ui
)

for project in "${projects[@]}"; do
    cargo build \
        --locked \
        --manifest-path "$root/$project/Cargo.toml" \
        --target-dir "$target"
done

cd "$root"

exec "$target/debug/bezotcorp_project_studio_ui" "$@"
