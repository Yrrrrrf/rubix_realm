default:
    @just --list

# Run minimal, showcase, rubik, bezier, or canvas.
run app="minimal":
    cargo run --locked -p gwa-{{app}}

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
