# braind

One self-hosted Markdown brain for every AI you use.

`braind` is a single Rust binary that turns any folder of Markdown notes (Obsidian, Karpathy-style LLM wiki, plain notes) into a remote **Model Context Protocol (MCP)** server with:

- **Built-in single-owner OAuth 2.1 + PKCE + Dynamic Client Registration** (connect **Grok**, **Claude**, and **ChatGPT** web/mobile apps directly with zero external auth provider)
- **Static per-client Bearer tokens** (connect remote terminal agents like Claude Code, Codex, OpenCode, Grok CLI, and scripts in seconds)
- **Local `stdio` mode** (drop-in local MCP with the exact same engine)
- **4 focused tools:** `search`, `read`, `capture`, `write`
- **Zero-ML smart retrieval:** SQLite FTS5 (BM25-weighted, diacritic-insensitive) + `[[wikilink]]` backlink graph + `SCHEMA.md` injected into MCP `instructions` so every client learns your vault structure on connect
- **Lazy stat-sync:** no flaky OS file watcher threads; external edits (`git`, Syncthing, Obsidian Sync, `brain-sync`) are picked up automatically in milliseconds
- **Write safety:** `sha256` optimistic concurrency on overwrites, atomic writes (`temp + fsync + rename`), strict vault path/symlink confinement, built-in secret scanner, no delete tool

## Quickstart

### 1. Build

```bash
cargo build --release
```

### 2. Set your owner passphrase (for OAuth 2.1 app login)

```bash
braind init
```

### 3. Run the HTTP MCP server

```bash
braind serve \
  --vault ~/vault \
  --url https://brain.example.com \
  --bind 127.0.0.1:8080
```

Put HTTPS in front of `127.0.0.1:8080`:

- **Fastest (zero domain setup):** `tailscale funnel 8080` and pass `--url https://<machine>.<tailnet>.ts.net`
- **VPS with Caddy:**
  ```caddyfile
  brain.example.com {
      reverse_proxy 127.0.0.1:8080
  }
  ```

### 4. Connect clients

**Grok app (`grok.com/connectors`) / Claude / ChatGPT:**
1. Add a Custom MCP Connector pointing to `https://brain.example.com/mcp`.
2. Click Connect. `braind` handles OAuth 2.1 discovery, Dynamic Client Registration, PKCE, and rotating refresh tokens.
3. Approve once with your owner passphrase.

*(If a client UI requires a manual `client_id` instead of DCR, pre-register it with `braind oauth add-client Grok --redirect-uri https://grok.com/connectors-oauth-exchange-code/`.)*

**Remote or local terminal agents (Bearer token):**
```bash
braind token create vps-1
```
Pass `Authorization: Bearer brd_...` to `https://brain.example.com/mcp`.

**Local `stdio` mode (no HTTP/auth needed):**
```bash
braind stdio --vault ~/vault
```

## MCP Tools

| Tool | What it does |
| --- | --- |
| `search` | BM25 full-text search across titles, tags, headings, and bodies + 1-hop `[[wikilink]]` neighbors. Empty query returns `index.md` and recent pages; pass `include_top_content: true` for 1-round-trip recall. |
| `read` | Read by path or slug. Returns Markdown, `sha256`, outbound `[[wikilinks]]`, and backlinks. |
| `capture` | Append-only dated Markdown note under `inbox/agent-captures/` (configurable via `--inbox`) with `source` stamped from auth identity. |
| `write` | Create or atomically update any `.md` page. Overwriting an existing page requires `expected_sha256` from `read`. No delete tool. |

## Security & Sync

- `braind` keeps sync and LLM curation decoupled from the server. Sync your laptop and Brain VPS with Git (`brain-sync`), Syncthing, or Obsidian Sync; let every other agent connect over MCP.
- All tokens, authorization codes, and refresh tokens are opaque 256-bit random values stored SHA-256 hashed in SQLite (`0600` file inside a `0700` state directory, with `PRAGMA secure_delete = ON`). Refresh token replay automatically revokes the client's token family.
- Failed OAuth passphrase lockouts persist across restarts; Dynamic Client Registration is rate-limited, caps unapproved clients without ever evicting approved ones, and can be locked down with `--disable-dcr` after pairing your apps.
- Every `capture` and `write` runs a built-in secret check before touching disk and stages atomic renames in `<vault>/.braind-tmp/` outside `wiki/` and `inbox/` so Git sync jobs never see partial files.

## CLI Reference

```bash
braind init                                         # set/rotate owner passphrase
braind serve --vault <dir> --url <https://...> [--disable-dcr]  # run HTTP MCP + OAuth 2.1
braind stdio --vault <dir>                          # run stdio MCP
braind token create <label>                         # mint a static Bearer token
braind token list                                   # list active/revoked tokens
braind token revoke <label>                         # revoke tokens by label
braind oauth add-client <name> --redirect-uri <url> # register manual OAuth client
braind status --vault <dir>                         # check indexed count and auth state
```

## License

MIT
