#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$root"

for crate in \
    libraries/common \
    libraries/common_graph \
    libraries/filesystem \
    libraries/communication \
    libraries/ollama \
    bezotcorp_project_assembler \
    bezotcorp_project_editorial_ai \
    bezotcorp_workforce \
    bezotcorp_project_studio_core \
    bezotcorp_project_studio_ui
do
    cargo check --locked --all-targets --manifest-path "$crate/Cargo.toml"
    cargo clippy --locked --all-targets --manifest-path "$crate/Cargo.toml" -- -D warnings
done
