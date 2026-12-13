# braind

[![CI](https://github.com/felipealvarenga/braind/actions/workflows/ci.yml/badge.svg)](https://github.com/felipealvarenga/braind/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/felipealvarenga/braind)](https://github.com/felipealvarenga/braind/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**One self-hosted Markdown brain for every AI you use.**

Every AI app—Claude, ChatGPT, Grok, Claude Code, Codex, OpenCode—traps context in its own silo. `braind` is a single ~4 MB Rust binary that turns any folder of Markdown notes (Obsidian, an LLM wiki, or plain `.md` files) into a **Model Context Protocol (MCP)** server with built-in OAuth 2.1, SQLite FTS5 + `[[wikilink]]` graph search, and zero external services.

```text
  Obsidian / Editor on Laptop
              │
              │  (optional sync: Syncthing, Private GitHub, Obsidian Sync — or run on one machine)
              ▼
    Markdown Vault Folder  (.md files on disk)
              │
           braind          (single Rust binary · bundled SQLite FTS5 · lazy stat-sync)
      ┌───────┴─────────────────────────────────────────┐
      │                                                 │
 HTTPS + Built-in OAuth 2.1 + PKCE              Bearer token / local stdio
 Claude · ChatGPT · Grok (web & mobile)      Claude Code · Codex · OpenCode · scripts
```

## Why braind

- **Connect mobile & web AI apps directly:** Built-in single-owner **OAuth 2.1 + PKCE + Dynamic Client Registration** (plus rotating refresh tokens). No Auth0, no Keycloak, no cloud SaaS.
- **Connect terminal agents in one command:** Static per-client Bearer tokens (`braind token create`) over HTTPS, or drop-in local `stdio` mode with the exact same engine.
- **Smart retrieval without embeddings or vector DBs:** Bundled SQLite FTS5 (BM25-weighted across titles, aliases, tags, headings, bodies; diacritic-insensitive; stopword-aware for natural-language LLM queries) + 1-hop `[[wikilink]]` backlink graph + inline Obsidian `#tags` & YAML `aliases` + dynamic MCP `instructions` loaded from your vault's `SCHEMA.md`.
- **Safe for concurrent AI writes:** `sha256` optimistic concurrency on overwrites and surgical `edit`s, atomic temp-file staging in `.braind-tmp/`, strict vault path/symlink confinement, built-in secret scanner, and no delete tool.
- **Zero daemon fragility:** Lock-free lazy stat-sync checks file metadata on demand—no flaky OS file watcher threads, and external sync tools (`git`, Syncthing, Obsidian Sync) work seamlessly alongside it.

## How It Works Day-to-Day

### Where your data lives

Nothing is locked in a cloud service or proprietary database. Everything lives in two places on disk:

| Location | Flag / Default | What's stored |
| --- | --- | --- |
| **Vault folder** | `--vault <dir>` | **Your actual notes** — ordinary `.md` files you open in Obsidian, VS Code, or Git. `braind` never hides content in a binary blob. |
| **State DB** | `--state` (`~/.local/state/braind/braind.db`) | **Auth state** (Argon2id passphrase hash, hashed Bearer/OAuth tokens) + **derived FTS5 search/backlink cache** (rebuildable anytime via `braind reindex`). |

### What using it looks like

Once connected to your AI apps, you just talk normally:

- **Recall from any AI:** *"Search my brain for our Postgres migration checklist."* → The AI calls `search` + `read`, pulling your exact Markdown notes and 1-hop `[[wikilink]]` neighbors.
- **Capture from anywhere (phone, web, terminal):** *"Save this idea to my brain."* → The AI calls `capture`, writing a dated note under `inbox/agent-captures/YYYY-MM-DD-<title>.md` with YAML frontmatter and `source` stamped automatically (`claude`, `grok`, `laptop`). Nothing is ever overwritten.
- **Update notes safely:** *"Add this decision to my architecture note."* → The AI calls `read` (getting the current `sha256`), then `edit` (exact-match surgical patch) or `write`.
- **Edit by hand anytime:** Open the same vault folder in Obsidian or your editor; `braind` automatically re-indexes external edits on the next query.
- **Optional curation loop (`SCHEMA.md`):** Drop a `SCHEMA.md` file in your vault explaining your folders, tags, and rules (e.g., raw ideas in `inbox/`, durable knowledge in `wiki/`). Every AI receives it automatically on connect via MCP `instructions`.

## Install

**Prebuilt binary (Linux `x86_64`/`arm64`, macOS `arm64`/`x86_64`)** from [GitHub Releases](https://github.com/felipealvarenga/braind/releases):

```bash
tar -xzf braind-v0.1.4-<target>.tar.gz
sudo mv braind-v0.1.4-<target>/braind /usr/local/bin/
```

Once installed, upgrade in place anytime with:

```bash
braind update          # or: sudo braind update
braind update --check  # check without modifying the binary
```

**Docker** (multi-arch `linux/amd64` + `linux/arm64`, see [`deploy/docker-compose.yml`](deploy/docker-compose.yml)):

```bash
docker compose -f deploy/docker-compose.yml run --rm braind init
docker compose -f deploy/docker-compose.yml up -d
```

**From source** (Rust 1.89+):

```bash
git clone https://github.com/felipealvarenga/braind.git
cd braind
cargo build --release --locked
```

## Quickstart (60 seconds)

### 1. Set your owner passphrase

Used once per app when approving OAuth 2.1 logins in the browser:

```bash
braind init
```

### 2. Start the server behind HTTPS

```bash
braind serve \
  --vault ~/vault \
  --url https://brain.example.com \
  --bind 127.0.0.1:8080
```

Expose `127.0.0.1:8080` over HTTPS using either:

- **Zero domain setup (Tailscale Funnel):**
  ```bash
  tailscale funnel 8080
  # Pass --url https://<machine>.<tailnet>.ts.net
  ```
- **VPS with Caddy** (see [`deploy/Caddyfile`](deploy/Caddyfile) and [`deploy/braind.service`](deploy/braind.service)):
  ```caddyfile
  brain.example.com {
      reverse_proxy 127.0.0.1:8080
  }
  ```

### 3. Connect your AI clients

**Claude, ChatGPT, or Grok (web & mobile apps via OAuth 2.1):**
1. Add a Custom MCP Connector pointing to `https://brain.example.com/mcp`.
2. Click Connect — `braind` handles OAuth 2.1 discovery, DCR, PKCE, and rotating refresh tokens.
3. Enter your owner passphrase and press Enter to approve.
4. *(Recommended)* Restart with `--disable-dcr` once your apps are paired.

*(For clients without Dynamic Client Registration, pre-register via `braind oauth add-client <name> --redirect-uri <url>`.)*

**Remote terminal agents (Claude Code, Codex, OpenCode, scripts via Bearer token):**

```bash
braind token create laptop
```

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

**Local `stdio` mode (no HTTP server or auth needed):**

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

## How Sync Works

`braind` deliberately does **not** embed a sync engine or hold your GitHub credentials. It serves whichever Markdown folder you point `--vault` at, and picks up external edits automatically in milliseconds via lazy stat-sync. Pick the setup that matches your workflow:

1. **Single always-on machine (simplest — zero sync):**
   Run `braind serve --vault ~/vault` directly on your Mac/Linux desktop or home server behind `tailscale funnel 8080`. Open `~/vault` in Obsidian locally; your phone and web AI apps read/write the exact same folder over MCP.
2. **Laptop + VPS with Syncthing (easiest 2-machine sync):**
   Sync `~/vault` between your laptop and VPS with Syncthing. Exclude `.braind-tmp/` in `.stignore`. Every capture from your phone appears in Obsidian seconds later.
3. **Laptop + VPS with a Private GitHub repo (versioned + optional `git-crypt`):**
   Keep `~/vault` in a private GitHub repository (optionally encrypted at rest with `git-crypt` and checked with `gitleaks`). Run a 1-minute `systemd`/cron job on the VPS (and Obsidian Git or a timer on your laptop) that commits, pulls (`--rebase` or union merge), and pushes. `braind` ignores `.git/` and stages atomic renames in `<vault>/.braind-tmp/`, so Git never sees half-written files.

## MCP Tools

| Tool | Purpose |
| --- | --- |
| `search` | BM25 full-text search across titles, aliases, tags, headings, and bodies + 1-hop `[[wikilink]]` neighbors, with optional `path_prefix` and `tag` filters. Empty query returns `index.md` + recent pages; set `include_top_content: true` for 1-round-trip recall. |
| `read` | Read a page by path, slug, YAML alias, or `[[wikilink]]`. Returns Markdown, `sha256`, outbound `[[wikilinks]]`, and backlinks. |
| `capture` | Append-only dated note in `inbox/agent-captures/` (configurable via `--inbox`) with YAML frontmatter and `source` stamped from auth identity. |
| `edit` | Surgically replace one exact unique `old_text` snippet with `new_text` (requires `expected_sha256` from `read`). Preferred over `write` for partial updates; blocks secrets. |
| `write` | Create a new `.md` page or atomically replace an entire existing page (requires `expected_sha256` from `read`). Never deletes files. |

## Vault Conventions

`braind` works with **any** flat folder of `.md` files or Obsidian vault. Optional files unlock extra behavior automatically:

- **`SCHEMA.md` / `wiki/SCHEMA.md` / `BRAIN.md`:** Injected (up to 6 KiB) into MCP `instructions` on connect so every AI client learns your folder structure, tag taxonomy, and editing rules automatically.
- **`index.md` / `wiki/index.md`:** Returned as the overview when an agent calls `search` with an empty query.
- **`wiki/` prefix:** Curated pages under `wiki/` receive a `1.35x` BM25 ranking boost over raw inbox captures.
- **Ignored folders:** `.git`, `.obsidian`, `.brain`, `.memory`, `.braind-tmp`, `node_modules`, and `target` are never indexed or writable.

## Security Model

- **Zero `unsafe` Rust:** `unsafe_code = "forbid"`, and `unwrap_used`, `expect_used`, and `panic` are denied at compile time.
- **Hardened auth store:** Argon2id passphrase hashing with persistent failed-attempt lockouts; 256-bit opaque tokens/codes stored SHA-256 hashed in SQLite (`0600` inside `0700` state dir with `PRAGMA secure_delete = ON`); refresh token replay revokes the entire client token family.
- **Fail-closed URLs & writes:** `serve` requires `https://` (loopback `http://` allowed only for local dev); `--disable-dcr` locks down client registration after pairing; every write enforces symlink-free vault confinement, 1 MiB cap, `sha256` CAS, and built-in secret scanning.
- See [`SECURITY.md`](SECURITY.md) for the full threat model and private vulnerability reporting.

## CLI & Environment Reference

```bash
braind init                                                    # set or rotate owner passphrase
braind serve --vault <dir> --url <https://...> [--disable-dcr] # run HTTP MCP + OAuth 2.1
braind stdio --vault <dir>                                     # run local stdio MCP
braind token create <label>                                    # mint a static Bearer token
braind token list [--all]                                      # list tokens (--all includes expired OAuth)
braind token revoke <label>                                    # revoke static & OAuth tokens by label
braind oauth add-client <name> --redirect-uri <url>            # manually register an OAuth client
braind oauth list                                              # list registered OAuth 2.1 clients
braind oauth revoke <client_id>                                # revoke tokens and remove an OAuth client
braind reindex --vault <dir>                                   # rebuild FTS5/link index without touching auth
braind status --vault <dir>                                    # show docs, schema, index, tokens, OAuth clients
braind update [--check] [--version <tag>]                      # self-update from GitHub Releases (SHA-256 verified)
```

| Env Variable | Flag | Default |
| --- | --- | --- |
| `BRAIND_VAULT` | `--vault` | *(required)* |
| `BRAIND_URL` | `--url` | *(required for `serve`)* |
| `BRAIND_BIND` | `--bind` | `127.0.0.1:8080` |
| `BRAIND_STATE` | `--state` | `$XDG_STATE_HOME/braind` / `~/.local/state/braind` / `%LOCALAPPDATA%\braind` |
| `BRAIND_INBOX` | `--inbox` | `inbox/agent-captures` |
| `BRAIND_DISABLE_DCR` | `--disable-dcr` | `false` |
| `RUST_LOG` | — | `info` |

Deployment templates: [`deploy/braind.service`](deploy/braind.service) · [`deploy/Caddyfile`](deploy/Caddyfile) · [`deploy/docker-compose.yml`](deploy/docker-compose.yml)

## Contributing & License

See [`CONTRIBUTING.md`](CONTRIBUTING.md). Licensed under [MIT](LICENSE).
