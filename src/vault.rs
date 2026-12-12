use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use jiff::ZonedDateTime;
use rand::Rng;
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::secrets;

/// Maximum single Markdown payload accepted on write or indexing (1 MiB).
pub const MAX_WRITE_BYTES: usize = 1_048_576;

const STAGING_DIR: &str = ".braind-tmp";
const SCHEMA_CANDIDATES: &[&str] = &["wiki/SCHEMA.md", "SCHEMA.md", "BRAIN.md"];
pub const INDEX_CANDIDATES: &[&str] = &["wiki/index.md", "index.md"];

/// Directories ignored during indexing and forbidden for writes.
pub const IGNORED_DIRS: &[&str] = &[
    ".git",
    ".obsidian",
    ".brain",
    ".memory",
    STAGING_DIR,
    "node_modules",
    "target",
];

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("invalid path: {0}")]
    InvalidPath(String),
    #[error("path escapes vault root")]
    PathEscape,
    #[error("only .md files are supported")]
    NotMarkdown,
    #[error("page not found: {0}")]
    NotFound(String),
    #[error(
        "overwriting existing page requires expected_sha256 (current: {actual}); call read first"
    )]
    OverwriteRequiresHash { actual: String },
    #[error("write conflict: expected sha256 {expected}, but current file is {actual}")]
    Conflict { expected: String, actual: String },
    #[error("blocked write: possible secret ({rule}) detected on line {line}")]
    SecretDetected { rule: &'static str, line: usize },
    #[error("content exceeds maximum size of {MAX_WRITE_BYTES} bytes")]
    PayloadTooLarge,
    #[error("vault write lock poisoned")]
    LockPoisoned,
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct Vault {
    root: PathBuf,
    inbox_rel: PathBuf,
    write_lock: Arc<Mutex<()>>,
}

#[derive(Debug, Clone)]
pub struct ReadResult {
    pub path: String,
    pub content: String,
    pub sha256: String,
    pub title: String,
    pub tags: Vec<String>,
    pub outbound_links: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct WriteResult {
    pub path: String,
    pub sha256: String,
    pub created: bool,
    pub bytes: usize,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct ParsedMarkdown {
    pub title: String,
    pub tags: Vec<String>,
    pub headings: Vec<String>,
    pub wikilinks: Vec<String>,
    pub body: String,
}

impl Vault {
    pub fn open(root: &Path, inbox_rel: &Path) -> Result<Self, VaultError> {
        let canonical = fs::canonicalize(root).map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                VaultError::InvalidPath(format!(
                    "vault directory does not exist: {}",
                    root.display()
                ))
            } else {
                VaultError::Io(err)
            }
        })?;
        if !canonical.is_dir() {
            return Err(VaultError::InvalidPath(format!(
                "{} is not a directory",
                root.display()
            )));
        }
        let clean_inbox = normalize_relative_dir(inbox_rel)?;
        // Clean up any leftover crash-time staging files without touching vault folders.
        let staging = canonical.join(STAGING_DIR);
        if staging.is_dir() {
            let _ = fs::remove_dir_all(&staging);
        }
        Ok(Self {
            root: canonical,
            inbox_rel: clean_inbox,
            write_lock: Arc::new(Mutex::new(())),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn inbox_rel(&self) -> &Path {
        &self.inbox_rel
    }

    /// Normalize and confine a vault-relative Markdown path.
    pub fn normalize_md_path(&self, raw: &str) -> Result<PathBuf, VaultError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('\\') {
            return Err(VaultError::InvalidPath(raw.to_string()));
        }
        let path = Path::new(trimmed);
        let mut clean = PathBuf::new();
        for comp in path.components() {
            match comp {
                Component::Normal(part) => {
                    let s = part
                        .to_str()
                        .ok_or_else(|| VaultError::InvalidPath(raw.to_string()))?;
                    if clean.as_os_str().is_empty() && is_ignored_dir(s) {
                        return Err(VaultError::InvalidPath(format!(
                            "access to '{s}' is forbidden"
                        )));
                    }
                    if s.starts_with(".braind-tmp-") {
                        return Err(VaultError::InvalidPath("reserved temp filename".into()));
                    }
                    clean.push(part);
                }
                Component::CurDir => {}
                Component::RootDir | Component::Prefix(_) | Component::ParentDir => {
                    return Err(VaultError::PathEscape);
                }
            }
        }
        if clean.as_os_str().is_empty() {
            return Err(VaultError::InvalidPath(raw.to_string()));
        }
        let is_md = clean
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));
        if !is_md {
            return Err(VaultError::NotMarkdown);
        }
        Ok(clean)
    }

    /// Verify every existing prefix under `self.root` stays inside `self.root` and contains no symlinks.
    fn verify_confined(&self, rel: &Path) -> Result<PathBuf, VaultError> {
        let mut current = self.root.clone();
        for comp in rel.components() {
            let Component::Normal(part) = comp else {
                return Err(VaultError::PathEscape);
            };
            current.push(part);
            match fs::symlink_metadata(&current) {
                Ok(meta) => {
                    if meta.file_type().is_symlink() {
                        return Err(VaultError::PathEscape);
                    }
                    let canonical = fs::canonicalize(&current)?;
                    if !canonical.starts_with(&self.root) {
                        return Err(VaultError::PathEscape);
                    }
                }
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => break,
                Err(err) => return Err(VaultError::Io(err)),
            }
        }
        Ok(self.root.join(rel))
    }

    pub fn read_markdown(&self, raw_rel: &str) -> Result<ReadResult, VaultError> {
        let rel = self.normalize_md_path(raw_rel)?;
        let abs = self.verify_confined(&rel)?;
        let meta = match fs::metadata(&abs) {
            Ok(m) => m,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(VaultError::NotFound(raw_rel.to_string()));
            }
            Err(err) => return Err(VaultError::Io(err)),
        };
        if meta.len() > u64::try_from(MAX_WRITE_BYTES).unwrap_or(u64::MAX) {
            return Err(VaultError::PayloadTooLarge);
        }
        let content = match fs::read_to_string(&abs) {
            Ok(c) => c,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                return Err(VaultError::NotFound(raw_rel.to_string()));
            }
            Err(err) => return Err(VaultError::Io(err)),
        };
        let sha256 = sha256_hex(content.as_bytes());
        let rel_str = path_to_slash(&rel);
        let parsed = parse_markdown(&rel_str, &content);
        Ok(ReadResult {
            path: rel_str,
            content,
            sha256,
            title: parsed.title,
            tags: parsed.tags,
            outbound_links: parsed.wikilinks,
        })
    }

    /// Serialized, CAS-guarded, secret-checked, atomic Markdown write.
    pub fn write_markdown(
        &self,
        raw_rel: &str,
        content: &str,
        expected_sha256: Option<&str>,
    ) -> Result<WriteResult, VaultError> {
        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| VaultError::LockPoisoned)?;
        self.write_markdown_locked(raw_rel, content, expected_sha256)
    }

    fn write_markdown_locked(
        &self,
        raw_rel: &str,
        content: &str,
        expected_sha256: Option<&str>,
    ) -> Result<WriteResult, VaultError> {
        if content.len() > MAX_WRITE_BYTES {
            return Err(VaultError::PayloadTooLarge);
        }
        if let Some(m) = secrets::scan(content) {
            return Err(VaultError::SecretDetected {
                rule: m.rule,
                line: m.line,
            });
        }
        let rel = self.normalize_md_path(raw_rel)?;
        let abs = self.verify_confined(&rel)?;

        let existing_hash = match fs::read(&abs) {
            Ok(bytes) => Some(sha256_hex(&bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(err) => return Err(VaultError::Io(err)),
        };

        let created = match (&existing_hash, expected_sha256) {
            (None, None) => true,
            (None, Some(exp)) => {
                return Err(VaultError::Conflict {
                    expected: exp.to_string(),
                    actual: "(file does not exist)".to_string(),
                });
            }
            (Some(actual), None) => {
                return Err(VaultError::OverwriteRequiresHash {
                    actual: actual.clone(),
                });
            }
            (Some(actual), Some(exp)) => {
                if !actual.eq_ignore_ascii_case(exp.trim()) {
                    return Err(VaultError::Conflict {
                        expected: exp.to_string(),
                        actual: actual.clone(),
                    });
                }
                false
            }
        };

        if let Some(parent) = abs.parent() {
            fs::create_dir_all(parent)?;
        }
        let abs = self.verify_confined(&rel)?;

        self.atomic_write(&abs, content.as_bytes())?;
        let new_hash = sha256_hex(content.as_bytes());
        Ok(WriteResult {
            path: path_to_slash(&rel),
            sha256: new_hash,
            created,
            bytes: content.len(),
            content: content.to_string(),
        })
    }

    /// Stage temp files inside `<vault>/.braind-tmp/` (same filesystem for atomic rename,
    /// outside `wiki/` and `inbox/` so Git sync timers never stage a transient temp file).
    fn atomic_write(&self, dest: &Path, bytes: &[u8]) -> Result<(), VaultError> {
        let staging_dir = self.root.join(STAGING_DIR);
        fs::create_dir_all(&staging_dir)?;

        let mut nonce = [0_u8; 8];
        rand::rng().fill_bytes(&mut nonce);
        let tmp_path = staging_dir.join(format!("tmp-{}", hex::encode(nonce)));

        let write_res = (|| -> Result<(), std::io::Error> {
            let mut file = File::create(&tmp_path)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            Ok(())
        })();

        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp_path);
            return Err(VaultError::Io(err));
        }

        if let Err(err) = fs::rename(&tmp_path, dest) {
            let _ = fs::remove_file(&tmp_path);
            return Err(VaultError::Io(err));
        }
        Ok(())
    }

    /// Append-only capture into `<inbox_rel>/YYYY-MM-DD-<slug>.md` with frontmatter.
    pub fn capture(
        &self,
        title: &str,
        content: &str,
        tags: &[String],
        source: &str,
    ) -> Result<WriteResult, VaultError> {
        let clean_title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if clean_title.is_empty() {
            return Err(VaultError::InvalidPath("title cannot be empty".into()));
        }
        let today = ZonedDateTime::now().date().to_string();
        let slug = slugify(&clean_title);

        let mut merged_tags = Vec::with_capacity(tags.len() + 1);
        for t in tags {
            let trimmed = t.trim();
            if !trimmed.is_empty() && !merged_tags.iter().any(|x| x == trimmed) {
                merged_tags.push(trimmed.to_string());
            }
        }
        if !merged_tags.iter().any(|t| t == "agent-capture") {
            merged_tags.push("agent-capture".to_string());
        }

        let formatted_tags = merged_tags
            .iter()
            .map(|t| yaml_scalar(t))
            .collect::<Vec<_>>()
            .join(", ");

        let doc = format!(
            "---\ntitle: {}\ncreated: {today}\nsource: {}\ntags: [{formatted_tags}]\n---\n\n# {clean_title}\n\n{}\n",
            yaml_scalar(&clean_title),
            yaml_scalar(source),
            content.trim_end(),
        );

        let _guard = self
            .write_lock
            .lock()
            .map_err(|_| VaultError::LockPoisoned)?;
        for attempt in 1_u32..=999 {
            let filename = if attempt == 1 {
                format!("{today}-{slug}.md")
            } else {
                format!("{today}-{slug}-{attempt}.md")
            };
            let rel = self.inbox_rel.join(filename);
            let rel_str = path_to_slash(&rel);
            match self.write_markdown_locked(&rel_str, &doc, None) {
                Ok(res) => return Ok(res),
                Err(VaultError::OverwriteRequiresHash { .. }) => {}
                Err(err) => return Err(err),
            }
        }
        Err(VaultError::InvalidPath(
            "too many captures with identical title today".into(),
        ))
    }

    /// Return the first existing schema file path, if any.
    pub fn detected_schema_path(&self) -> Option<&'static str> {
        SCHEMA_CANDIDATES
            .iter()
            .copied()
            .find(|rel| self.read_markdown(rel).is_ok())
    }

    /// Return the first existing overview index file path, if any.
    pub fn detected_index_path(&self) -> Option<&'static str> {
        INDEX_CANDIDATES
            .iter()
            .copied()
            .find(|rel| self.read_markdown(rel).is_ok())
    }

    /// Build MCP server instructions dynamically from `wiki/SCHEMA.md`, `SCHEMA.md`, or `BRAIN.md`.
    pub fn load_instructions(&self) -> String {
        const MAX_SCHEMA_BYTES: usize = 6_000;
        let schema_excerpt = SCHEMA_CANDIDATES.iter().copied().find_map(|rel| {
            let read = self.read_markdown(rel).ok()?;
            Some((rel, truncate_utf8(&read.content, MAX_SCHEMA_BYTES)))
        });

        let base = "\
You are connected to the owner's personal Markdown brain via braind.
Workflow:
1. Call `search` first (pass an empty query to view index.md and recent files, or pass keywords for BM25 + wikilink graph results; set `include_top_content: true` when you want the top hit's full page in one round trip).
2. Call `read` with a path or slug to get full Markdown, backlinks, and the current `sha256` hash.
3. For new notes, ideas, or raw captures, call `capture` (creates a dated file in the inbox safely without overwriting anything).
4. To create or update a specific Markdown page, call `write` (updating an existing page requires `expected_sha256` from `read`). Never write secrets, tokens, or credentials.";

        match schema_excerpt {
            Some((path, schema)) => format!("{base}\n\n## Vault Schema ({path})\n\n{schema}"),
            None => base.to_string(),
        }
    }
}

pub fn is_ignored_dir(name: &str) -> bool {
    IGNORED_DIRS.contains(&name)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn path_to_slash(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(p) => p.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

pub fn slug_from_path(rel_path: &str) -> String {
    let file_stem = Path::new(rel_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(rel_path);
    slugify(file_stem)
}

pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len().min(80));
    let mut last_dash = true;
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if ch.is_alphanumeric() {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 80 {
            break;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        "note".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn parse_markdown(rel_path: &str, content: &str) -> ParsedMarkdown {
    let (fm_title, tags, body_slice) = split_frontmatter(content);

    let mut headings = Vec::new();
    let mut h1_title: Option<String> = None;
    let mut links = BTreeSet::new();
    let mut in_fence = false;

    for line in body_slice.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('#') {
            let hashes = 1 + rest.bytes().take_while(|&b| b == b'#').count();
            let after = &trimmed[hashes..];
            if after.starts_with(' ') {
                let heading = after.trim().to_string();
                if !heading.is_empty() {
                    if hashes == 1 && h1_title.is_none() {
                        h1_title = Some(heading.clone());
                    }
                    headings.push(heading);
                }
            }
        }
        extract_wikilinks(line, &mut links);
    }

    let fallback_title = Path::new(rel_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(rel_path)
        .to_string();

    let title = fm_title.or(h1_title).unwrap_or(fallback_title);

    ParsedMarkdown {
        title,
        tags,
        headings,
        wikilinks: links.into_iter().collect(),
        body: body_slice.to_string(),
    }
}

fn split_frontmatter(content: &str) -> (Option<String>, Vec<String>, &str) {
    let Some(rest) = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
    else {
        return (None, Vec::new(), content);
    };

    let mut fm_end = None;
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed == "---" {
            fm_end = Some((offset, offset + line.len()));
            break;
        }
        offset += line.len();
    }

    let Some((yaml_end, body_start)) = fm_end else {
        return (None, Vec::new(), content);
    };
    let yaml = &rest[..yaml_end];
    let body = &rest[body_start..];

    let mut title = None;
    let mut tags = Vec::new();
    let mut in_tags_list = false;

    for line in yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if in_tags_list {
            if let Some(item) = trimmed.strip_prefix("- ") {
                let tag = unquote_yaml(item.trim());
                if !tag.is_empty() {
                    tags.push(tag);
                }
                continue;
            }
            if !line.starts_with(' ') && !line.starts_with('\t') {
                in_tags_list = false;
            }
        }
        let Some((key, raw_val)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let val = raw_val.trim();
        match key {
            "title" => {
                let t = unquote_yaml(val);
                if !t.is_empty() {
                    title = Some(t);
                }
            }
            "tags" => {
                if val.is_empty() {
                    in_tags_list = true;
                } else if let Some(inner) = val.strip_prefix('[').and_then(|v| v.strip_suffix(']'))
                {
                    for part in inner.split(',') {
                        let tag = unquote_yaml(part.trim());
                        if !tag.is_empty() {
                            tags.push(tag);
                        }
                    }
                } else {
                    let tag = unquote_yaml(val);
                    if !tag.is_empty() {
                        tags.push(tag);
                    }
                }
            }
            _ => {}
        }
    }

    (title, tags, body)
}

fn unquote_yaml(val: &str) -> String {
    let trimmed = val.trim();
    if trimmed.len() >= 2
        && ((trimmed.starts_with('"') && trimmed.ends_with('"'))
            || (trimmed.starts_with('\'') && trimmed.ends_with('\'')))
    {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn yaml_scalar(val: &str) -> String {
    let escaped = val
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ");
    format!("\"{escaped}\"")
}

fn extract_wikilinks(line: &str, out: &mut BTreeSet<String>) {
    let mut rest = line;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            break;
        };
        let inner = &after[..end];
        rest = &after[end + 2..];
        let target = inner
            .split('|')
            .next()
            .unwrap_or("")
            .split('#')
            .next()
            .unwrap_or("")
            .trim();
        if !target.is_empty() && !target.contains('\n') {
            let slug = slug_from_path(target);
            if !slug.is_empty() {
                out.insert(slug);
            }
        }
    }
}

fn normalize_relative_dir(path: &Path) -> Result<PathBuf, VaultError> {
    let mut clean = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(p) => {
                let s = p
                    .to_str()
                    .ok_or_else(|| VaultError::InvalidPath(path.display().to_string()))?;
                if clean.as_os_str().is_empty() && is_ignored_dir(s) {
                    return Err(VaultError::InvalidPath(format!(
                        "inbox cannot be inside '{s}'"
                    )));
                }
                clean.push(p);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(VaultError::PathEscape);
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(VaultError::InvalidPath("inbox path cannot be empty".into()));
    }
    Ok(clean)
}

pub fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n\n[truncated]", &s[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;
    use std::thread;
    use tempfile::TempDir;

    #[test]
    fn parses_frontmatter_headings_and_wikilinks() {
        let md = "\
---
title: Brain Sync
tags: [architecture, security]
---

# Ignored H1 because frontmatter wins

## How it works
Links to [[shared-agent-memory]] and [[concepts/karpathy-llm-wiki|Wiki]] and [[foo#sec]].
```
[[not-a-link-inside-code]]
```
";
        let parsed = parse_markdown("wiki/concepts/brain-sync.md", md);
        assert_eq!(parsed.title, "Brain Sync");
        assert_eq!(parsed.tags, vec!["architecture", "security"]);
        assert_eq!(
            parsed.wikilinks,
            vec!["foo", "karpathy-llm-wiki", "shared-agent-memory"]
        );
    }

    #[test]
    fn cas_overwrite_and_conflict_work() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let vault = Vault::open(tmp.path(), Path::new("inbox/agent-captures"))?;

        let created = vault.write_markdown("notes/test.md", "# Hello\n", None)?;
        assert!(created.created);

        assert!(matches!(
            vault.write_markdown("notes/test.md", "# Updated\n", None),
            Err(VaultError::OverwriteRequiresHash { .. })
        ));
        assert!(matches!(
            vault.write_markdown("notes/test.md", "# Updated\n", Some("deadbeef")),
            Err(VaultError::Conflict { .. })
        ));

        let updated =
            vault.write_markdown("notes/test.md", "# Updated\n", Some(&created.sha256))?;
        assert!(!updated.created);
        assert_ne!(updated.sha256, created.sha256);
        Ok(())
    }

    #[test]
    fn concurrent_cas_writes_allow_exactly_one_winner() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let vault = Vault::open(tmp.path(), Path::new("inbox/agent-captures"))?;
        let initial = vault.write_markdown("notes/race.md", "# V0\n", None)?;

        let barrier = Arc::new(Barrier::new(8));
        let mut handles = Vec::new();
        for i in 0..8 {
            let v = vault.clone();
            let b = Arc::clone(&barrier);
            let h = initial.sha256.clone();
            handles.push(thread::spawn(move || {
                b.wait();
                v.write_markdown("notes/race.md", &format!("# Winner {i}\n"), Some(&h))
            }));
        }

        let mut successes = 0_usize;
        let mut conflicts = 0_usize;
        for handle in handles {
            match handle.join().map_err(|_| "thread panicked")? {
                Ok(_) => successes += 1,
                Err(VaultError::Conflict { .. }) => conflicts += 1,
                Err(other) => return Err(other.into()),
            }
        }
        assert_eq!(successes, 1);
        assert_eq!(conflicts, 7);
        Ok(())
    }

    #[test]
    fn blocks_path_escape_symlinks_and_secrets() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let outside = TempDir::new()?;
        let vault = Vault::open(tmp.path(), Path::new("inbox/agent-captures"))?;

        assert!(matches!(
            vault.write_markdown("../escape.md", "hi", None),
            Err(VaultError::PathEscape)
        ));
        assert!(matches!(
            vault.write_markdown(".git/config.md", "hi", None),
            Err(VaultError::InvalidPath(_))
        ));
        assert!(matches!(
            vault.write_markdown(".braind-tmp/a.md", "hi", None),
            Err(VaultError::InvalidPath(_))
        ));
        assert!(matches!(
            vault.write_markdown("notes/secret.txt", "hi", None),
            Err(VaultError::NotMarkdown)
        ));
        assert!(matches!(
            vault.write_markdown(
                "notes/leak.md",
                "token: ghp_1234567890abcdefghijklmnop",
                None
            ),
            Err(VaultError::SecretDetected { .. })
        ));

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(outside.path(), tmp.path().join("linked"))?;
            assert!(matches!(
                vault.write_markdown("linked/pwn.md", "hi", None),
                Err(VaultError::PathEscape)
            ));
        }
        Ok(())
    }

    #[test]
    fn capture_never_overwrites_duplicate_titles() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let vault = Vault::open(tmp.path(), Path::new("inbox/agent-captures"))?;

        let first = vault.capture("My Idea", "First body", &["research".into()], "grok")?;
        let second = vault.capture("My Idea", "Second body", &[], "grok")?;
        assert_ne!(first.path, second.path);
        assert!(second.path.ends_with("-2.md"));
        Ok(())
    }

    #[test]
    fn rejects_oversized_read_and_sanitizes_crlf_frontmatter()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let missing = tmp.path().join("does-not-exist");
        assert!(matches!(
            Vault::open(&missing, Path::new("inbox")),
            Err(VaultError::InvalidPath(msg)) if msg.contains("does not exist")
        ));

        let vault = Vault::open(tmp.path(), Path::new("inbox/agent-captures"))?;
        fs::write(tmp.path().join("huge.md"), vec![b'a'; MAX_WRITE_BYTES + 1])?;
        assert!(matches!(
            vault.read_markdown("huge.md"),
            Err(VaultError::PayloadTooLarge)
        ));

        let captured = vault.capture("Line1\r\nLine2", "Body", &["tag\rone".into()], "cli")?;
        assert!(!captured.content.contains('\r'));
        Ok(())
    }
}
