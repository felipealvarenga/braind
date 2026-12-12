# Contributing to braind

Thanks for your interest in contributing to `braind`!

## Scope & Design Principles

`braind` intentionally stays small and reliable:

- Single Rust binary, zero external runtime services.
- Keep sync (Git, Syncthing, Obsidian Sync) and LLM curation decoupled from the daemon.
- Preserve strict write safety (path/symlink confinement, `sha256` optimistic concurrency, secret scanning, no delete tool).

For larger changes or new features, please open an issue first to align on scope before investing time in a PR.

## Development Setup

Requirements: Rust `1.89` or newer (matching `rust-version` in `Cargo.toml`).

```bash
# Run unit and HTTP end-to-end tests
cargo test --locked

# Check formatting and strict lints (CI enforces these)
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
```

## Code Standards

`Cargo.toml` enforces strict safety lints across the codebase:

- `unsafe_code = "forbid"`
- `clippy::unwrap_used = "deny"`
- `clippy::expect_used = "deny"`
- `clippy::panic = "deny"`
- `clippy::pedantic = "warn"`

Please add unit or integration tests (`tests/http_e2e.rs`) for behavioral changes, especially around auth, OAuth 2.1, vault path confinement, and secret scanning.

## Submitting Pull Requests

1. Fork the repository and create a branch from `main`.
2. Keep commits focused and descriptive.
3. Ensure `cargo fmt`, `cargo clippy`, and `cargo test` all pass cleanly.
4. Open a pull request describing what changed and why.
