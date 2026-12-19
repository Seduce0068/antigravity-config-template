# AGENTS.md — antigravity-config-template

## Tier 0 Public Template Boundary

- **Repository:** `antigravity-config-template` — sanitized Tier 0 public
  template for Antigravity CLI (`agy`) and Gemini CLI configuration snapshots.
- **Sanitization rules:** never commit raw `mcp_config.json`, OAuth tokens,
  Google account identifiers, personal domains, local absolute paths, or
  conversation/brain artifacts. Keep `.gitignore` exclusions intact.
- `rules/AGENTS.reference.md` and `rules/GEMINI.md` are reference rule files
  synced from upstream; repository-level constraints live in this file.

## Repository Layout

- `sanitized/` — sanitized JSON configuration snapshots
  (`antigravity-cli-settings.json`, `config.json`, `gemini-cli-settings.json`,
  `inventory.json`, `mcp-audit.json`)
- `rules/` — reference agent rules (`AGENTS.reference.md`, `GEMINI.md`)
- `bin/export-antigravity.rs` — Rust export/sanitization helper script
- `REVIEW_SNAPSHOT.md` — sanitized review snapshot metadata
- `.betterleaks.toml` / `.pre-commit-config.yaml` — secret-scanning rules

## Local Verification Commands

Run these before opening a PR:

```bash
# Validate JSON syntax for all sanitized snapshots
python3 -c 'import glob, json; [json.load(open(p)) for p in sorted(glob.glob("sanitized/*.json"))]; print("JSON OK")'

# Run Betterleaks against staged changes (if installed locally)
betterleaks git --pre-commit --redact --staged --config .betterleaks.toml
```

## CI Workflows

- `.github/workflows/lint.yml` — runs `markdownlint` (`README.md`, `AGENTS.md`,
  `REVIEW_SNAPSHOT.md`), `jq` JSON validation on `sanitized/*.json`, and
  `bin/export-antigravity.rs` unit tests on PRs and pushes to `main` (default
  runner: `ubuntu-latest`).
- `.github/workflows/secret-scan.yml` — runs pinned `betterleaks` v1.10.1
  (verified by pinned SHA-256) against full commit history on PRs and pushes to
  `main`.
