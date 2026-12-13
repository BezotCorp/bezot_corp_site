#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"

cd "$root"

for crate in \
    common \
    filesystem \
    communication \
    bezot_project_assembler \
    bezot_project_editorial_ai \
    bezot_project_studio_core \
    bezot_project_studio_ui
do
    cargo check --locked --all-targets --manifest-path "$crate/Cargo.toml"
    cargo test --locked --manifest-path "$crate/Cargo.toml"
done
