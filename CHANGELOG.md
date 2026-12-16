# Changelog

All notable changes to `braind` will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.6] - 2026-12-16

### Fixed
- OAuth 2.1 `/oauth/authorize` now preserves `state` values up to 4096 characters verbatim and rejects longer values with `400 Bad Request` instead of silently truncating at 512 characters (fixes Gemini Web and other OAuth clients with long opaque `state` payloads).
- Added diagnostic warning logs for rejected `/oauth/register` and `/oauth/token` requests (including Axum payload/form parse failures) and `state_len` logging on `/oauth/authorize` without logging secrets, authorization codes, or tokens.

## [0.1.5] - 2026-12-13

### Added
- `--read-only` (`BRAIND_READ_ONLY`) mode for both `serve` and `stdio`: advertises only `search` and `read`, enforces read-only server-side, updates OAuth consent wording, and skips `.braind-tmp/` cleanup so Docker `:ro` vault mounts work cleanly.
- `braind search --vault <dir> [query]` CLI command for instant local verification without configuring an MCP client.
- Crisp startup summary banner on `braind serve` showing indexed note count, access mode, owner login state, OAuth DCR state, and MCP endpoint URL.
- One-line POSIX installer (`install.sh`) with SHA-256 verification and realistic starter vault (`examples/vault/`).
- Turnkey `deploy/docker-compose.yml` + `deploy/.env.example` bundling Caddy for automatic HTTPS.

### Fixed
- Derived index tables (`docs`, `docs_fts`, `links`, `doc_aliases`) now track the canonical vault root in `index_meta` and reset automatically when opening `braind.db` against a different `--vault` directory, preventing cross-vault index collisions while preserving auth tables.

## [0.1.4] - 2026-12-13

### Added
- Built-in `braind update` (and `--check`, `--version <tag>`) self-updater: fetches the matching Linux/macOS release tarball from GitHub Releases, verifies `SHA256SUMS.txt` (fail-closed), extracts in pure Rust, and atomically swaps the executable in place.

## [0.1.3] - 2026-12-13

### Added
- Surgical `edit` MCP tool (`path`, `expected_sha256`, `old_text`, `new_text`) for exact-match partial updates with CAS, secret scanning, and atomic writes.
- Native Obsidian vault fidelity: YAML `aliases` (indexed in FTS5, resolvable via `read`, and included in backlinks), inline `#tags` (outside code fences/backticks/URLs), and an optional `tag` filter on `search`.
- `braind oauth list` and `braind oauth revoke <client_id>` CLI commands for managing OAuth 2.1 clients.
- `braind reindex --vault <dir>` CLI command to rebuild derived FTS5/link tables without touching auth state.

### Changed
- `BrainIndex::sync` now performs vault directory walks and file reads completely outside the SQLite mutex, preventing concurrent search/read stalls on large vaults.
- OAuth 2.1 refresh token rotation now allows a 15-second grace window for concurrent mobile/web retries (returning `invalid_grant` without revoking the newly issued token family), while preserving full family revocation on replays after 15 seconds.
- Release workflow builds `linux/amd64` and `linux/arm64` Docker images natively on dedicated runners instead of QEMU emulation.

## [0.1.1] - 2026-12-12

### Added
- Startup `--url` validation requiring `https://` (or loopback `http://` for local dev) with no query, fragment, or embedded credentials.
- `--all` flag on `braind token list` and richer `braind status` output (`schema`, `index`, `approved_oauth_clients`).
- Windows `%LOCALAPPDATA%\braind` fallback for default state directory.
- Concrete multi-machine sync guide in `README.md` (zero-sync Tailscale Funnel, Syncthing, and private GitHub repo + optional `git-crypt`).

### Fixed
- OAuth 2.1 consent form now puts `Approve` before `Deny` in DOM order (preserving visual layout) so pressing Enter after typing the passphrase approves instead of denying.
- Natural-language LLM search queries now filter common stopwords when meaningful keywords exist, preventing `AND` misses from falling back to noisy `OR` matches.
- `braind token list` and `braind status` now accurately distinguish `active`, `expired`, and `revoked` tokens.
- `Authorization` header scheme parsing (`Bearer` / `Basic`) is now case-insensitive per RFC 9110.
- Enforced 1 MiB read size cap in `Vault::read_markdown`, sanitized CRLF/newlines in `capture` titles and YAML scalars, added clear missing-vault errors, and logged incremental index upsert warnings.
- Switched CI security audit to prebuilt `cargo-audit` under least-privilege permissions and updated GitHub Actions to Node 24 majors with grouped Dependabot updates.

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
