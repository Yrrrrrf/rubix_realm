default:
    @just --list

# Run an app by name, or pick interactively with gum/sk/fzf when omitted.
run app="":
    #!/usr/bin/env bash
    set -euo pipefail
    app="{{app}}"
    if [ -z "$app" ]; then
        entries=$(for toml in apps/*/Cargo.toml; do basename "$(dirname "$toml")"; done)

        if command -v gum >/dev/null 2>&1; then
            app=$(printf '%s\n' "$entries" | gum filter \
                --header="Select a GPUI app to run" \
                --placeholder="Search apps..." \
                --indicator="▸" \
                --height=12) || exit 0
        elif command -v sk >/dev/null 2>&1; then
            app=$(printf '%s\n' "$entries" | sk --prompt="app > " --height=40% --reverse) || exit 0
        elif command -v fzf >/dev/null 2>&1; then
            app=$(printf '%s\n' "$entries" | fzf --prompt="app > " --height=40% --reverse) || exit 0
        else
            echo "Select an app:"
            IFS=$'\n' read -r -d '' -a opts <<< "$entries" || true
            select app in "${opts[@]}"; do
                [ -n "${app:-}" ] && break
            done
        fi

        [ -z "${app:-}" ] && exit 0
    fi
    if [ "$app" = image_alchemy ]; then exec cargo run --locked -p "$app"; fi
    exec cargo run --locked -p "gwa-${app}"

fmt:
    cargo fmt --all

check:
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings

test:
    cargo test --workspace --locked

# Optimized desktop binary.
build:
    cargo build --release --workspace --locked

ci: check test

cycle: ci build
