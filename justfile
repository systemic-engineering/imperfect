# imperfect — success | partial | failure

# Run all tests
test:
    nix develop -c cargo test

# The coverage ledger (docs/coverage.md): every line under src/ executed or
# named by a skip, and the filter's own fixtures
coverage:
    nix build --no-link -L .#checks.$(nix eval --raw --impure --expr builtins.currentSystem).coverage .#checks.$(nix eval --raw --impure --expr builtins.currentSystem).coverage-skips

# Coverage gate: the ledger
pre-push: coverage

# Build workspace
build:
    nix develop -c cargo build

# Clippy lint
lint:
    nix develop -c cargo clippy -- -D warnings

# Format check
fmt-check:
    nix develop -c cargo fmt --check

# Format
fmt:
    nix develop -c cargo fmt

# Full check (what CI and pre-push hook run)
check: test lint pre-push
