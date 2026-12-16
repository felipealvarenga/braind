# braind

[![CI](https://github.com/felipealvarenga/braind/actions/workflows/ci.yml/badge.svg)](https://github.com/felipealvarenga/braind/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/felipealvarenga/braind)](https://github.com/felipealvarenga/braind/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

### Your Obsidian vault, connected to every AI you use.

**Switch AI assistants without switching memories.**  
Ask Claude about your notes from your phone. Save ideas back to Obsidian. Continue in Claude Code, Codex, or OpenCode.

One self-hosted Rust binary. Plain Markdown files on disk. Built-in OAuth 2.1 for web and mobile AI apps. No Obsidian plugin, no vector database, no external auth provider.

> **Try it read-only first:** pass `--read-only` and `braind` exposes only `search` and `read`—your notes stay untouched.  
> **Privacy boundary:** your vault and search index stay on your machine. Notes retrieved by an AI assistant are sent to that assistant's provider.

---

## Try it locally in 60 seconds

No server, no domain, no passphrase required to start.

### 1. Install (Linux & macOS)

```bash
curl -fsSL https://raw.githubusercontent.com/felipealvarenga/braind/main/install.sh | sh
```

*(Downloads the matching release from [GitHub Releases](https://github.com/felipealvarenga/braind/releases) and verifies `SHA256SUMS.txt`. Later, upgrade anytime with `braind update`.)*

### 2. Verify search on your vault (or the included starter vault)

```bash
braind search --vault ~/Obsidian/MyVault "project roadmap"
# Or try the sample vault in this repo:
braind search --vault examples/vault "Atlas launch"
```

### 3. Connect your local coding agent (read-only first)

**Claude Code:**
```bash
claude mcp add brain -- braind stdio --vault "$HOME/Obsidian/MyVault" --read-only
```

**Any MCP client (`stdio` JSON):**
```json
{
  "mcpServers": {
    "brain": {
      "command": "braind",
      "args": ["stdio", "--vault", "/path/to/your/vault", "--read-only"]
    }
  }
}
```

Then ask your assistant: *"What did we decide about the Atlas launch? Cite the notes."*  
Remove `--read-only` when you're ready to let assistants capture and edit notes.

---

## Connect your phone & web AI apps (Claude, ChatGPT, Gemini, Grok)

`braind` includes a built-in single-owner **OAuth 2.1 + PKCE + Dynamic Client Registration** server so web and mobile AI connectors can log in directly using your own passphrase—no Auth0 or Keycloak. Remote web/mobile connectors require a reachable HTTPS URL; pick one of two boring setups:

### Option A: Your own machine + Tailscale Funnel (zero domain setup)

```bash
braind init                                          # set your one-time owner passphrase
tailscale funnel --bg 8080                           # exposes 127.0.0.1:8080 over HTTPS
braind serve \
  --vault ~/Obsidian/MyVault \
  --url https://<machine>.<tailnet>.ts.net
```

### Option B: VPS with Docker Compose + Caddy (automatic HTTPS)

```bash
cd deploy
cp .env.example .env                                 # set DOMAIN and VAULT_PATH
docker compose run --rm braind init                  # set owner passphrase
docker compose up -d                                 # starts braind + Caddy TLS
```

*(For bare-metal systemd + Caddy, see [`deploy/braind.service`](deploy/braind.service) and [`deploy/Caddyfile`](deploy/Caddyfile).)*

### Pair your apps

1. Add a Custom MCP Connector pointing to `https://brain.example.com/mcp`.
2. Click **Connect** → enter your owner passphrase and press Enter to approve.
3. *(Recommended)* Restart with `--disable-dcr` (`BRAIND_DISABLE_DCR=true`) once your apps are paired.
4. For remote CLI agents (Claude Code, Codex, OpenCode), mint a static Bearer token:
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

---

## Your notes and your rules travel together (`SCHEMA.md`)

Drop a `SCHEMA.md` (or `wiki/SCHEMA.md` / `BRAIN.md`) in your vault describing how you organize knowledge:

```markdown
# Vault Rules
- Save quick ideas and meeting captures in inbox/.
- Keep project decisions in Projects/.
- Link people and concepts with [[wikilinks]].
- Never rewrite journal entries.
```

`braind` automatically injects this file (up to 6 KiB) into MCP `instructions` on connect so every assistant learns your conventions immediately. *(Note: `SCHEMA.md` is model guidance, not a permission boundary—use `--read-only` to enforce read-only access server-side.)*

---

## Where your data lives & how sync works

`braind` never hides your notes in a proprietary database or cloud service:

| Path | Flag / Default | Contents |
| --- | --- | --- |
| **Vault folder** | `--vault <dir>` | **Your actual notes** — ordinary `.md` files you open in Obsidian, VS Code, or Git. |
| **State DB** | `--state` (`~/.local/state/braind/braind.db`) | **Auth state** (Argon2id passphrase hash, hashed Bearer/OAuth tokens) + **derived SQLite FTS5/backlink cache** (rebuildable anytime via `braind reindex`, auto-isolated if `--vault` changes). |

`braind` deliberately does not embed a sync engine or hold Git credentials. External edits are picked up automatically on demand (1-second sync TTL):

- **Single always-on machine:** run `braind serve` directly on the machine where you open Obsidian + Tailscale Funnel. Zero sync needed.
- **Laptop + VPS with Syncthing:** sync the vault folder peer-to-peer; add `.braind-tmp/` to `.stignore`.
- **Laptop + VPS with a private GitHub repo (+ optional `git-crypt`):** run a periodic commit/pull/push job; `braind` ignores `.git/` and stages atomic renames in `<vault>/.braind-tmp/` so Git never sees partial writes.

---

## Client compatibility

| Client | Transport | Notes |
| --- | --- | --- |
| Claude Code | `stdio` or HTTP Bearer | Local `stdio` works in 1 command; HTTP Bearer works remotely. |
| Codex / OpenCode | `stdio` or HTTP Bearer | Works locally via `stdio` or remotely with `braind token create`. |
| Grok (web/mobile) | Remote HTTP + OAuth 2.1 | Custom MCP connector (`grok.com/connectors`); DCR or `braind oauth add-client`. |
| Claude (web/mobile) | Remote HTTP + OAuth 2.1 | Custom MCP connector (requires plan with remote MCP connectors). |
| ChatGPT (web/mobile) | Remote HTTP + OAuth 2.1 | Custom MCP connector (requires plan with custom MCP connectors). |
| Gemini (web) | Remote HTTP + OAuth 2.1 | Custom MCP app (`Settings & help` -> `Connected Apps` -> `Custom apps`); uses DCR. |

---

## MCP tools

| Tool | What it does |
| --- | --- |
| `search` | SQLite FTS5 BM25 search across titles, YAML `aliases`, frontmatter & inline `#tags`, headings, and bodies + 1-hop `[[wikilink]]` neighbors, with optional `path_prefix` and `tag` filters. Empty query returns `index.md` + recent notes. |
| `read` | Read by path, slug, YAML alias, or `[[wikilink]]`. Returns Markdown, `sha256`, outbound links, and backlinks. |
| `capture` | Append-only dated note in `inbox/agent-captures/` (`--inbox`) with frontmatter and `source` stamped from auth identity. *(Hidden in `--read-only`.)* |
| `edit` | Exact unique `old_text` → `new_text` surgical patch requiring `expected_sha256` from `read`. *(Hidden in `--read-only`.)* |
| `write` | Create a new `.md` file or atomically replace an existing one (requiring `expected_sha256`). Never deletes files. *(Hidden in `--read-only`.)* |

---

## Technical & reference details

<details>
<summary><strong>Vault conventions & retrieval behavior</strong></summary>

- Works with any flat folder of `.md` files or Obsidian vault.
- **Schema instructions:** `wiki/SCHEMA.md` → `SCHEMA.md` → `BRAIN.md` (first found, up to 6 KiB).
- **Overview index:** `wiki/index.md` → `index.md` returned on empty `search`.
- **Curated boost:** pages under `wiki/` receive a `1.35x` BM25 weight over raw inbox captures.
- **Natural-language queries:** common English stopwords are stripped when keywords are present so multi-word LLM queries match via `AND` before falling back to `OR`.
- **Ignored directories:** `.git`, `.obsidian`, `.brain`, `.memory`, `.braind-tmp`, `node_modules`, and `target` are never indexed or writable.

</details>

<details>
<summary><strong>Security architecture</strong></summary>

- `unsafe_code = "forbid"`, and `unwrap_used`, `expect_used`, and `panic` are denied across the crate.
- Owner passphrase hashed with Argon2id with persistent failed-attempt lockouts; opaque 256-bit tokens/codes stored SHA-256 hashed in SQLite (`0600` file in `0700` dir, `PRAGMA secure_delete = ON`).
- Refresh token rotation includes a 15-second grace window for concurrent client retries and revokes the client's token family on replays after that window.
- Every write checks symlink-free vault confinement, a 1 MiB size cap, `sha256` optimistic concurrency, and a built-in secret scanner before staging an atomic rename in `<vault>/.braind-tmp/`.
- Note: the write mutex is process-local; `sha256` CAS still detects external edits made between `read` and `edit`/`write`.
- See [`SECURITY.md`](SECURITY.md) for threat model and private vulnerability reporting.

</details>

<details>
<summary><strong>CLI commands, environment variables & building from source</strong></summary>

```bash
braind search --vault <dir> [query] [--tag <t>] [--json]              # test retrieval locally
braind stdio --vault <dir> [--read-only]                              # run local stdio MCP
braind init                                                           # set/rotate owner passphrase
braind serve --vault <dir> --url <https://...> [--read-only] [--disable-dcr]
braind token create <label>                                           # mint static Bearer token
braind token list [--all]                                             # list tokens
braind token revoke <label>                                           # revoke static & OAuth tokens by label
braind oauth add-client <name> --redirect-uri <url>                   # register OAuth client manually
braind oauth list                                                     # list OAuth clients
braind oauth revoke <client_id>                                       # revoke & remove OAuth client
braind reindex --vault <dir>                                          # rebuild FTS5/link index cleanly
braind status --vault <dir>                                           # inspect vault, index, and auth state
braind update [--check] [--version <tag>]                             # self-update (SHA-256 verified)
```

| Environment Variable | Flag | Default |
| --- | --- | --- |
| `BRAIND_VAULT` | `--vault` | *(required)* |
| `BRAIND_URL` | `--url` | *(required for `serve`)* |
| `BRAIND_BIND` | `--bind` | `127.0.0.1:8080` |
| `BRAIND_STATE` | `--state` | `$XDG_STATE_HOME/braind` / `~/.local/state/braind` / `%LOCALAPPDATA%\braind` |
| `BRAIND_INBOX` | `--inbox` | `inbox/agent-captures` |
| `BRAIND_READ_ONLY` | `--read-only` | `false` |
| `BRAIND_DISABLE_DCR` | `--disable-dcr` | `false` |
| `RUST_LOG` | — | `info` |

**Build from source** (Rust 1.89+):
```bash
git clone https://github.com/felipealvarenga/braind.git
cd braind
cargo build --release --locked
```

</details>

## Contributing & License

See [`CONTRIBUTING.md`](CONTRIBUTING.md). Licensed under [MIT](LICENSE).
