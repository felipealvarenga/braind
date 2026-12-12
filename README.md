# braind

[![CI](https://github.com/felipealvarenga/braind/actions/workflows/ci.yml/badge.svg)](https://github.com/felipealvarenga/braind/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

One self-hosted Markdown brain for every AI you use.

`braind` is a single Rust binary that turns any folder of Markdown notes (Obsidian, Karpathy-style LLM wiki, plain notes) into a remote **Model Context Protocol (MCP)** server with zero external services:

```text
  Markdown vault (Obsidian / Git / Syncthing / plain .md)
                        │
                     braind  (single Rust binary + bundled SQLite FTS5)
                   ┌────┴───────────────────────────────┐
                   │                                    │
       HTTPS + built-in OAuth 2.1               Bearer token / stdio
    Claude · ChatGPT · Grok (web/mobile)     Claude Code · Codex · OpenCode
```

- **Built-in single-owner OAuth 2.1 + PKCE + Dynamic Client Registration** — connect **Claude**, **ChatGPT**, and **Grok** web/mobile apps directly with zero external auth provider.
- **Static per-client Bearer tokens** — connect remote terminal agents (Claude Code, Codex, OpenCode, scripts) in seconds.
- **Local `stdio` mode** — drop-in local MCP server with the exact same engine.
- **4 focused tools:** `search`, `read`, `capture`, `write`.
- **Zero-ML smart retrieval:** bundled SQLite FTS5 (BM25-weighted, diacritic-insensitive) + `[[wikilink]]` backlink graph + `SCHEMA.md` injected into MCP `instructions` so every client learns your vault structure on connect.
- **Lazy stat-sync:** no flaky OS file watcher threads; external edits (`git`, Syncthing, Obsidian Sync) are picked up automatically in milliseconds.
- **Write safety:** `sha256` optimistic concurrency on overwrites, atomic writes (`temp + fsync + rename`), strict vault path/symlink confinement, built-in secret scanner, no delete tool.

## Install

### Prebuilt binaries (Linux & macOS)

Download the archive for your platform from [GitHub Releases](https://github.com/felipealvarenga/braind/releases), verify `SHA256SUMS.txt`, and place `braind` on your `PATH`:

```bash
tar -xzf braind-v0.1.0-<target>.tar.gz
sudo mv braind-v0.1.0-<target>/braind /usr/local/bin/
```

### Cargo (requires Rust 1.89+)

```bash
cargo install braind
```

Or build from source:

```bash
git clone https://github.com/felipealvarenga/braind.git
cd braind
cargo build --release --locked
```

### Docker

See [`deploy/docker-compose.yml`](deploy/docker-compose.yml):

```bash
docker compose -f deploy/docker-compose.yml run --rm braind init
docker compose -f deploy/docker-compose.yml up -d
```

## Quickstart

### 1. Set your owner passphrase (for OAuth 2.1 app login)

```bash
braind init
```

### 2. Run the HTTP MCP server

```bash
braind serve \
  --vault ~/vault \
  --url https://brain.example.com \
  --bind 127.0.0.1:8080
```

Put HTTPS in front of `127.0.0.1:8080`:

- **Fastest (zero domain setup):** `tailscale funnel 8080` and pass `--url https://<machine>.<tailnet>.ts.net`
- **VPS with Caddy** (see [`deploy/Caddyfile`](deploy/Caddyfile) and [`deploy/braind.service`](deploy/braind.service)):
  ```caddyfile
  brain.example.com {
      reverse_proxy 127.0.0.1:8080
  }
  ```

### 3. Connect clients

**Claude / ChatGPT / Grok web & mobile apps (OAuth 2.1):**
1. Add a Custom MCP Connector pointing to `https://brain.example.com/mcp`.
2. Click Connect. `braind` handles OAuth 2.1 discovery, Dynamic Client Registration, PKCE, and rotating refresh tokens.
3. Approve once with your owner passphrase.
4. *(Recommended)* Restart `braind` with `--disable-dcr` once your apps are paired.

*(If a client UI requires a manual `client_id` instead of DCR, pre-register it with `braind oauth add-client <name> --redirect-uri <url>`.)*

**Remote terminal agents (static Bearer token):**

```bash
braind token create laptop
```

Configure your MCP client with `https://brain.example.com/mcp` and header `Authorization: Bearer brd_...`:

```json
{
  "mcpServers": {
    "brain": {
      "url": "https://brain.example.com/mcp",
      "headers": {
        "Authorization": "Bearer brd_YOUR_TOKEN_HERE"
      }
    }
  }
}
```

**Local `stdio` mode (no HTTP/auth needed):**

```json
{
  "mcpServers": {
    "brain": {
      "command": "braind",
      "args": ["stdio", "--vault", "/path/to/vault"]
    }
  }
}
```

## MCP Tools

| Tool | What it does |
| --- | --- |
| `search` | BM25 full-text search across titles, tags, headings, and bodies + 1-hop `[[wikilink]]` neighbors. Empty query returns `index.md` and recent pages; pass `include_top_content: true` for 1-round-trip recall. |
| `read` | Read by path, slug, or `[[wikilink]]`. Returns Markdown, `sha256`, outbound `[[wikilinks]]`, and backlinks. |
| `capture` | Append-only dated Markdown note under `inbox/agent-captures/` (configurable via `--inbox`) with `source` stamped from auth identity. |
| `write` | Create or atomically update any `.md` page. Overwriting an existing page requires `expected_sha256` from `read`. No delete tool. |

## Vault Conventions

`braind` works with **any** directory of `.md` files (including plain Obsidian vaults). Optional conventions unlock extra ergonomics automatically:

- **Schema instructions:** If `wiki/SCHEMA.md`, `SCHEMA.md`, or `BRAIN.md` exists, `braind` injects it (up to 6 KiB) into MCP `instructions` so every client understands your folder structure, frontmatter, and rules on connect.
- **Overview index:** Calling `search` with an empty query returns `wiki/index.md` or `index.md` (if present) alongside recently modified notes.
- **Curated boost:** Notes under `wiki/` receive a `1.35x` BM25 ranking boost over raw inbox captures.
- **Ignored directories:** `.git`, `.obsidian`, `.brain`, `.memory`, `.braind-tmp`, `node_modules`, and `target` are never indexed or writable.

## Security & Sync

- `braind` keeps sync and LLM curation decoupled from the server. Sync your laptop and server with encrypted Git, Syncthing, or Obsidian Sync; let every agent connect over MCP.
- All tokens, authorization codes, and refresh tokens are opaque 256-bit random values stored SHA-256 hashed in SQLite (`0600` file inside a `0700` state directory, with `PRAGMA secure_delete = ON`). Refresh token replay automatically revokes the client's token family.
- Failed OAuth passphrase lockouts persist across restarts; Dynamic Client Registration is rate-limited, caps unapproved clients without ever evicting approved ones, and can be locked down with `--disable-dcr` after pairing your apps.
- Every `capture` and `write` runs a built-in secret check before touching disk and stages atomic renames in `<vault>/.braind-tmp/` so external sync tools never see partial files.
- See [`SECURITY.md`](SECURITY.md) for the security model and vulnerability reporting instructions.

## CLI Reference

```bash
braind init                                                   # set/rotate owner passphrase
braind serve --vault <dir> --url <https://...> [--disable-dcr] # run HTTP MCP + OAuth 2.1
braind stdio --vault <dir>                                    # run stdio MCP
braind token create <label>                                   # mint a static Bearer token
braind token list                                             # list active/revoked tokens
braind token revoke <label>                                   # revoke tokens by label
braind oauth add-client <name> --redirect-uri <url>           # register manual OAuth client
braind status --vault <dir>                                   # check indexed count and auth state
```

### Environment Variables

| Variable | Flag | Default |
| --- | --- | --- |
| `BRAIND_VAULT` | `--vault` | *(required)* |
| `BRAIND_URL` | `--url` | *(required for `serve`)* |
| `BRAIND_BIND` | `--bind` | `127.0.0.1:8080` |
| `BRAIND_STATE` | `--state` | `$XDG_STATE_HOME/braind` or `~/.local/state/braind` |
| `BRAIND_INBOX` | `--inbox` | `inbox/agent-captures` |
| `BRAIND_DISABLE_DCR` | `--disable-dcr` | `false` |
| `RUST_LOG` | — | `info` |

## Deployment Templates

Ready-to-use examples are in [`deploy/`](deploy/):

- [`deploy/braind.service`](deploy/braind.service) — hardened `systemd` unit
- [`deploy/Caddyfile`](deploy/Caddyfile) — automatic HTTPS reverse proxy
- [`deploy/docker-compose.yml`](deploy/docker-compose.yml) — Docker Compose setup

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md).

## License

[MIT](LICENSE)
