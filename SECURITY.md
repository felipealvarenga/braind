# Security Policy

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately through [GitHub Private Vulnerability Reporting](https://github.com/felipealvarenga/braind/security/advisories/new).

Please include:

1. A clear description of the vulnerability and its impact.
2. Steps to reproduce or a minimal proof of concept.
3. The `braind` version and deployment configuration (e.g., reverse proxy, OAuth vs. static Bearer token, `stdio`).

You will receive a response acknowledging your report and a timeline for investigation and disclosure.

## Security Model & Scope

`braind` is designed as a **single-owner** personal Markdown MCP daemon:

- **Transport security:** `braind serve` binds to `127.0.0.1:8080` by default and expects an HTTPS-terminating reverse proxy or tunnel (Caddy, Nginx, Tailscale Funnel, Cloudflare Tunnel) in front of it. Do not expose plaintext HTTP to untrusted networks.
- **Authentication:** OAuth 2.1 + PKCE with an Argon2id owner passphrase (with persistent failed-attempt lockouts), plus optional static Bearer tokens (`brd_...`). All tokens, authorization codes, and refresh tokens are stored SHA-256 hashed in SQLite (`0600` inside a `0700` state directory with `PRAGMA secure_delete = ON`). Refresh token replay revokes the client's token family.
- **Locking down Dynamic Client Registration (DCR):** After pairing your OAuth apps, restart `braind` with `--disable-dcr` (`BRAIND_DISABLE_DCR=true`) to reject new public registrations.
- **Vault confinement & write safety:** All reads and writes are confined to the vault root (symlinks and parent-directory escapes are rejected), overwrites require optimistic concurrency (`expected_sha256`), there is no delete tool, and every write/capture passes through a built-in secret scanner before touching disk.
- **Memory safety:** `unsafe_code = "forbid"`, and `unwrap_used`, `expect_used`, and `panic` are denied across the crate via `Cargo.toml`.
