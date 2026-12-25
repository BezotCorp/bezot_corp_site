#!/usr/bin/env bash
set -euo pipefail

root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

crates=(
    libraries/common
    libraries/common_graph
    libraries/ollama
    libraries/filesystem
    libraries/communication
    bezotcorp_project_assembler
    bezotcorp_project_editorial_ai
    bezotcorp_workforce
    bezotcorp_project_studio_core
    bezotcorp_project_studio_ui
)

rust_files=()

for crate in "${crates[@]}"; do
    rust_files+=("$crate/Cargo.toml" "$crate/Cargo.lock")
done

node_files=(
    site/package.json
    site/pnpm-lock.yaml
)

rust_changed=false
node_changed=false

if ! git diff --cached --quiet -- "${rust_files[@]}"; then
    rust_changed=true
fi

if ! git diff --cached --quiet -- "${node_files[@]}"; then
    node_changed=true
fi

if "$rust_changed"; then
    if ! git diff --quiet -- "${rust_files[@]}"; then
        printf 'Rust dependency files contain unstaged changes.\n' >&2
        exit 1
    fi
fi

if "$node_changed"; then
    if ! git diff --quiet -- "${node_files[@]}"; then
        printf 'Node dependency files contain unstaged changes.\n' >&2
        exit 1
    fi
fi

lockfiles=()

if "$rust_changed"; then
    for crate in "${crates[@]}"; do
        cargo metadata \
            --format-version 1 \
            --manifest-path "$crate/Cargo.toml" \
            >/dev/null

        lockfiles+=("$crate/Cargo.lock")
    done
fi

if "$node_changed"; then
    (
        cd site
        pnpm install \
            --lockfile-only \
            --ignore-scripts \
            --no-frozen-lockfile
    )

    lockfiles+=(site/pnpm-lock.yaml)
fi

if ((${#lockfiles[@]} > 0)); then
    git add -- "${lockfiles[@]}"
fi
