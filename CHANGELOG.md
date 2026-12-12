# Changelog

All notable changes to `braind` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-12

### Added
- Single-binary Rust Markdown MCP daemon supporting Streamable HTTP (`serve`) and local `stdio` (`stdio`) transports.
- Built-in single-owner OAuth 2.1 + PKCE + Dynamic Client Registration (DCR) with rotating refresh tokens, token-family replay revocation, Argon2id passphrase hashing, persistent lockout, and `--disable-dcr` lockdown.
- Static per-client Bearer token management (`token create`, `token list`, `token revoke`) and manual OAuth client registration (`oauth add-client`).
- Four focused MCP tools: `search`, `read`, `capture`, and `write`.
- Zero-ML retrieval engine backed by bundled SQLite FTS5 (BM25-weighted, diacritic-insensitive) + 1-hop `[[wikilink]]` backlink graph + dynamic MCP instructions from `SCHEMA.md` / `BRAIN.md`.
- Lazy stat-sync to pick up external vault edits without OS file watcher threads.
- Write safety: `sha256` optimistic concurrency, atomic staging in `<vault>/.braind-tmp/`, strict path/symlink confinement, built-in secret scanner, and no delete tool.
- CI/release workflows, multi-arch Docker image, and `deploy/` templates (`systemd`, Caddy, Docker Compose).
