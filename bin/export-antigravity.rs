#!/usr/bin/env rust-script
//! ```cargo
//! [dependencies]
//! serde_json = "1"
//! ```
//!
//! Antigravity のローカル設定を許可リスト方式で読み取り、サニタイズ済みの設定ファイルと
//! Gemini アプリ向けレビュー用スナップショット（`REVIEW_SNAPSHOT.md`）を生成する。
//!
//! 使い方:
//!   export-antigravity.rs [--write] [--repo <PATH>]
//!   export-antigravity.rs --check   [--repo <PATH>]

#![forbid(unsafe_code)]
#![deny(warnings)]

use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicU64, Ordering};

const SECRET_PREFIXES: &[&str] = &[
    "sk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "AIza",
    "tvly-",
    "xoxb-",
    "xoxp-",
    "eyJhbGci",
];

const SENSITIVE_KEY_SUBSTRINGS: &[&str] = &[
    "hostname",
    "token",
    "secret",
    "password",
    "passwd",
    "apikey",
    "api_key",
    "authorization",
    "bearer",
    "cookie",
    "credential",
    "private_key",
];

const MCP_SECRET_KEY_SUBSTRINGS: &[&str] = &[
    "auth",
    "token",
    "key",
    "secret",
    "pass",
    "bearer",
    "cookie",
];

const PERSONAL_DOMAIN_SUFFIXES: &[&str] = &[
    ".pp.ua",
    ".ts.net",
    ".workers.dev",
    ".trycloudflare.com",
    ".ngrok-free.app",
    ".ngrok.io",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Write,
    Check,
}

struct CliArgs {
    mode: Mode,
    repo_root: Option<PathBuf>,
}

struct ConfigSummary {
    auto_execution_policy: String,
    permission_preset: String,
    enable_terminal_sandbox: String,
    non_workspace_file_access: String,
    remote_control_enabled: String,
    allow_total: usize,
    allow_redacted: usize,
    cli_model: String,
    cli_tool_permission: String,
    trusted_workspaces: Vec<String>,
    gemini_default_approval: String,
    gemini_debug_keystroke: String,
    gemini_tool_sandboxing: String,
    gemini_disable_yolo: String,
    gemini_browser_confirm: String,
    gemini_auth_type: String,
}

struct McpAuditEntry {
    name: String,
    kind: String,
    transport_host: Option<String>,
    command: Option<String>,
    env_keys: Vec<String>,
    header_keys: Vec<String>,
    inline_secret_warnings: Vec<String>,
    in_agents_mcp_example: bool,
}

struct InventorySummary {
    symlink_to_agents: Vec<String>,
    local_real_dirs: Vec<String>,
    other_symlinks: Vec<(String, String)>,
    enabled_plugins: Vec<String>,
    disabled_plugins: Vec<String>,
    installed_plugin_dirs: usize,
    gemini_md_bytes: usize,
    gemini_md_lines: usize,
    agents_md_bytes: usize,
    agents_md_lines: usize,
    excluded_sensitive: BTreeMap<String, bool>,
}

struct AuditInputs {
    home: String,
    raw_hostnames: Vec<String>,
    raw_mcp_secrets: Vec<String>,
}

fn parse_args() -> Result<CliArgs, String> {
    parse_args_from(env::args().skip(1))
}

fn parse_args_from<I>(args: I) -> Result<CliArgs, String>
where
    I: IntoIterator<Item = String>,
{
    let mut mode = Mode::Write;
    let mut explicit_mode: Option<Mode> = None;
    let mut repo_root = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--write" | "--check" => {
                let requested = if arg == "--check" {
                    Mode::Check
                } else {
                    Mode::Write
                };
                if let Some(previous) = explicit_mode {
                    if previous != requested {
                        return Err("--write と --check は同時に指定できません".to_string());
                    }
                }
                explicit_mode = Some(requested);
                mode = requested;
            }
            "--repo" => {
                let path = args
                    .next()
                    .ok_or_else(|| "--repo にはパス指定が必要です".to_string())?;
                repo_root = Some(PathBuf::from(path));
            }
            "-h" | "--help" => {
                println!(
                    "Usage: export-antigravity.rs [--write | --check] [--repo <PATH>]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("不明な引数です: {other}")),
        }
    }
    Ok(CliArgs { mode, repo_root })
}

fn home_dir() -> Result<PathBuf, String> {
    let raw = env::var("HOME").map_err(|_| "環境変数 HOME が未設定です".to_string())?;
    let trimmed = raw.trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("HOME が不正です".to_string());
    }
    Ok(PathBuf::from(trimmed))
}

fn read_text(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("読み取り失敗 {}: {e}", path.display()))
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = read_text(path)?;
    serde_json::from_str(&text)
        .map_err(|e| format!("JSON 解析失敗 {}: {e}", path.display()))
}

/// Optional inputs: a missing file warns and yields Null instead of aborting
/// the whole export (present-but-malformed still fails via `read_json`).
fn read_json_optional(path: &Path) -> Result<Value, String> {
    if !path.exists() {
        eprintln!(
            "警告: 任意ファイルが無いため空として扱います: {}",
            path.display()
        );
        return Ok(Value::Null);
    }
    read_json(path)
}

fn key_matches_any(key: &str, patterns: &[&str]) -> bool {
    let lower = key.to_ascii_lowercase();
    patterns.iter().any(|p| lower.contains(p))
}

fn strip_bearer_prefix(s: &str) -> Option<&str> {
    let bytes = s.as_bytes();
    if bytes.len() < 7 || !bytes[..6].eq_ignore_ascii_case(b"bearer") {
        return None;
    }
    let ws_len = bytes[6..]
        .iter()
        .take_while(|b| **b == b' ' || **b == b'\t')
        .count();
    if ws_len == 0 {
        return None;
    }
    Some(&s[6 + ws_len..])
}

fn looks_like_secret_value(val: &str) -> bool {
    let trimmed = val.trim();
    if SECRET_PREFIXES.iter().any(|p| trimmed.starts_with(p)) {
        return true;
    }
    if let Some(rest) = strip_bearer_prefix(trimmed) {
        let token = rest.trim();
        if token.len() >= 16
            && token != "<REDACTED_SECRET>"
            && !token.contains("${")
            && !token.contains("{env:")
        {
            return true;
        }
    }
    false
}

fn is_env_reference(val: &str) -> bool {
    let t = val.trim();
    if t.is_empty() {
        return false;
    }
    if t.starts_with("${") && t.ends_with('}') {
        return true;
    }
    if t.starts_with("{env:") && t.ends_with('}') {
        return true;
    }
    if let Some(rest) = strip_bearer_prefix(t) {
        let r = rest.trim();
        return (r.starts_with("${") && r.ends_with('}'))
            || (r.starts_with("{env:") && r.ends_with('}'));
    }
    false
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    h.windows(n.len())
        .position(|w| w.eq_ignore_ascii_case(n))
}

fn is_word_boundary_before(s: &str, idx: usize) -> bool {
    if idx == 0 {
        return true;
    }
    let prev = s.as_bytes()[idx - 1];
    !(prev.is_ascii_alphanumeric() || prev == b'_')
}

fn redact_bearer_runs(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = find_ascii_case_insensitive(rest, "Bearer") {
        let after_word = &rest[idx + 6..];
        let ws_len = after_word
            .bytes()
            .take_while(|b| *b == b' ' || *b == b'\t')
            .count();
        if ws_len == 0 || !is_word_boundary_before(rest, idx) {
            out.push_str(&rest[..idx + 6]);
            rest = after_word;
            continue;
        }
        out.push_str(&rest[..idx]);
        let prefix = &rest[idx..idx + 6 + ws_len];
        let after = &after_word[ws_len..];
        let token_len = after
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(c, '"' | '\'' | ',' | ')' | ']' | '}' | ';')
            })
            .unwrap_or(after.len());
        let token = &after[..token_len];
        if token_len >= 16
            && token != "<REDACTED_SECRET>"
            && !token.contains("${")
            && !token.contains("{env:")
        {
            out.push_str("Bearer <REDACTED_SECRET>");
            rest = &after[token_len..];
        } else {
            out.push_str(prefix);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn contains_unredacted_bearer(input: &str) -> bool {
    let mut rest = input;
    while let Some(idx) = find_ascii_case_insensitive(rest, "Bearer") {
        let after_word = &rest[idx + 6..];
        let ws_len = after_word
            .bytes()
            .take_while(|b| *b == b' ' || *b == b'\t')
            .count();
        if ws_len == 0 || !is_word_boundary_before(rest, idx) {
            rest = after_word;
            continue;
        }
        let after = &after_word[ws_len..];
        let token_len = after
            .find(|c: char| {
                c.is_whitespace()
                    || matches!(c, '"' | '\'' | ',' | ')' | ']' | '}' | ';')
            })
            .unwrap_or(after.len());
        let token = &after[..token_len];
        if token_len >= 16
            && token != "<REDACTED_SECRET>"
            && !token.contains("${")
            && !token.contains("{env:")
        {
            return true;
        }
        rest = after;
    }
    false
}

fn env_redact_domains() -> Vec<String> {
    env::var("ANTIGRAVITY_REDACT_DOMAINS")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

fn redact_single_host(host_port: &str, extra_domains: &[String]) -> Option<String> {
    if host_port.starts_with('[') {
        return None;
    }
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (h, Some(p)),
        _ => (host_port, None),
    };
    let lower = host.to_ascii_lowercase();
    if lower.ends_with(".<redacted>") || lower == "<redacted>" {
        return None;
    }

    let mut matched = false;
    let mut preserved_label: Option<&str> = None;

    for dom in extra_domains {
        let d = dom.trim().trim_start_matches('.').to_ascii_lowercase();
        if d.is_empty() {
            continue;
        }
        if lower == d {
            matched = true;
            preserved_label = None;
            break;
        }
        if lower.ends_with(&format!(".{d}")) {
            matched = true;
            let prefix = &host[..host.len() - d.len() - 1];
            preserved_label = prefix.split('.').next().filter(|l| !l.is_empty());
            break;
        }
    }

    if !matched {
        for suffix in PERSONAL_DOMAIN_SUFFIXES {
            if lower.ends_with(suffix) && lower.len() > suffix.len() {
                matched = true;
                let before_suffix = &host[..host.len() - suffix.len()];
                // If there is a subdomain before the registered label (e.g. memory-mcp.personal.pp.ua),
                // keep only the leftmost service label (`memory-mcp.<redacted>`).
                if let Some((first, _)) = before_suffix.split_once('.') {
                    if !first.is_empty() {
                        preserved_label = Some(first);
                    }
                }
                break;
            }
        }
    }

    if !matched {
        return None;
    }

    let redacted_host = match preserved_label {
        Some(label) => format!("{label}.<redacted>"),
        None => "<redacted>".to_string(),
    };
    Some(match port {
        Some(p) => format!("{redacted_host}:{p}"),
        None => redacted_host,
    })
}

fn is_host_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b':')
}

fn redact_personal_domains_in_text(input: &str, extra_domains: &[String]) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if is_host_char(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_host_char(bytes[i]) {
                i += 1;
            }
            let raw_tok = &input[start..i];
            let trimmed = raw_tok.trim_end_matches(|c| matches!(c, '.' | ':'));
            let trailing = &raw_tok[trimmed.len()..];
            if trimmed.contains('.') {
                if let Some(redacted) = redact_single_host(trimmed, extra_domains) {
                    out.push_str(&redacted);
                    out.push_str(trailing);
                    continue;
                }
            }
            out.push_str(raw_tok);
        } else {
            let ch = input[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn sanitize_text_with_domains(input: &str, home: &str, extra_domains: &[String]) -> String {
    let mut s = input.replace(home, "$HOME");
    s = redact_bearer_runs(&s);
    for prefix in SECRET_PREFIXES {
        while let Some(idx) = s.find(prefix) {
            let tail = &s[idx..];
            let end_rel = tail
                .find(|c: char| {
                    c.is_whitespace()
                        || matches!(c, '"' | '\'' | ',' | ')' | ']' | '}' | ';')
                })
                .unwrap_or(tail.len());
            let mut next = String::with_capacity(s.len());
            next.push_str(&s[..idx]);
            next.push_str("<REDACTED_SECRET>");
            next.push_str(&s[idx + end_rel..]);
            s = next;
        }
    }
    redact_personal_domains_in_text(&s, extra_domains)
}

fn sanitize_text(input: &str, home: &str) -> String {
    sanitize_text_with_domains(input, home, &[])
}

fn sanitize_json_string(val: &str, home: &str) -> String {
    if looks_like_secret_value(val) {
        return "<REDACTED_SECRET>".to_string();
    }
    sanitize_text(val, home)
}

fn sanitize_value_recursive(val: &Value, key_hint: Option<&str>, home: &str) -> Value {
    match val {
        Value::Null | Value::Bool(_) | Value::Number(_) => val.clone(),
        Value::String(s) => {
            if let Some(k) = key_hint {
                if key_matches_any(k, SENSITIVE_KEY_SUBSTRINGS) {
                    return Value::String("<REDACTED>".to_string());
                }
            }
            Value::String(sanitize_json_string(s, home))
        }
        Value::Array(arr) => {
            let items = arr
                .iter()
                .map(|v| sanitize_value_recursive(v, key_hint, home))
                .collect();
            Value::Array(items)
        }
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k.clone(), sanitize_value_recursive(v, Some(k), home));
            }
            let mut out = Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
    }
}

fn extract_grant_tool_prefix(s: &str) -> String {
    let raw = s
        .split(|c: char| c == '(' || c.is_whitespace())
        .next()
        .unwrap_or("grant");
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if cleaned.is_empty() {
        "grant".to_string()
    } else {
        cleaned
    }
}

fn should_redact_grant(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    s.len() > 120
        || s.contains('\n')
        || s.contains('\r')
        || s.contains('=')
        || lower.contains("http://")
        || lower.contains("https://")
        || looks_like_secret_value(s)
        || key_matches_any(s, MCP_SECRET_KEY_SUBSTRINGS)
}

fn sanitize_permission_allow_list(arr: &[Value], home: &str) -> (Vec<Value>, usize) {
    let mut out = Vec::with_capacity(arr.len());
    let mut redacted_count = 0usize;
    for item in arr {
        match item {
            Value::String(s) => {
                if should_redact_grant(s) {
                    redacted_count += 1;
                    let tool = extract_grant_tool_prefix(s);
                    let multiline = s.contains('\n') || s.contains('\r');
                    let has_assign = s.contains('=');
                    out.push(Value::String(format!(
                        "{tool}(<REDACTED_GRANT: len={}, multiline={}, has_assign={}>)",
                        s.len(),
                        multiline,
                        has_assign
                    )));
                } else {
                    out.push(Value::String(sanitize_json_string(s, home)));
                }
            }
            other => out.push(sanitize_value_recursive(other, None, home)),
        }
    }
    (out, redacted_count)
}

fn sanitize_config_json(
    raw: &Value,
    home: &str,
) -> Result<(Value, Vec<String>, usize, usize), String> {
    let obj = raw
        .as_object()
        .ok_or_else(|| "config.json のルートが JSON オブジェクトではありません".to_string())?;
    let mut root = BTreeMap::<String, Value>::new();
    let mut raw_hostnames = Vec::new();
    let mut allow_total = 0usize;
    let mut allow_redacted = 0usize;

    for (top_k, top_v) in obj {
        match top_k.as_str() {
            "userSettings" => {
                let us = top_v
                    .as_object()
                    .ok_or_else(|| "userSettings がオブジェクトではありません".to_string())?;
                let mut us_map = BTreeMap::<String, Value>::new();
                for (k, v) in us {
                    if (k == "cliRemoteControlHostname" || k == "remoteControlHostname")
                        && v.as_str().map(|s| !s.is_empty()).unwrap_or(false)
                    {
                        if let Some(h) = v.as_str() {
                            raw_hostnames.push(h.to_string());
                        }
                    }
                    if k == "globalPermissionGrants" {
                        if let Some(gpg) = v.as_object() {
                            let mut gpg_map = BTreeMap::<String, Value>::new();
                            for (gk, gv) in gpg {
                                if gk == "allow" {
                                    if let Some(arr) = gv.as_array() {
                                        allow_total = arr.len();
                                        let (sanitized, red) =
                                            sanitize_permission_allow_list(arr, home);
                                        allow_redacted = red;
                                        gpg_map.insert(gk.clone(), Value::Array(sanitized));
                                        continue;
                                    }
                                }
                                gpg_map.insert(
                                    gk.clone(),
                                    sanitize_value_recursive(gv, Some(gk), home),
                                );
                            }
                            us_map.insert(k.clone(), btree_to_value(gpg_map));
                            continue;
                        }
                    }
                    us_map.insert(k.clone(), sanitize_value_recursive(v, Some(k), home));
                }
                root.insert(top_k.clone(), btree_to_value(us_map));
            }
            "plugins" => {
                let pl = top_v
                    .as_object()
                    .ok_or_else(|| "plugins がオブジェクトではありません".to_string())?;
                let mut pl_map = BTreeMap::<String, Value>::new();
                for (pname, pval) in pl {
                    if let Some(pobj) = pval.as_object() {
                        let mut entry = BTreeMap::<String, Value>::new();
                        for field in ["enabled", "installedFrom", "installProvenance"] {
                            if let Some(fv) = pobj.get(field) {
                                // installedFrom.id 等はプラグイン識別子であり秘密ではないため、
                                // 値チェックとホームパス置換のみ行う（id というキー名では伏せない）
                                entry.insert(
                                    field.to_string(),
                                    sanitize_plugin_value(fv, home),
                                );
                            }
                        }
                        pl_map.insert(pname.clone(), btree_to_value(entry));
                    } else {
                        pl_map.insert(pname.clone(), sanitize_plugin_value(pval, home));
                    }
                }
                root.insert(top_k.clone(), btree_to_value(pl_map));
            }
            "sidecars" => {
                let sc = top_v
                    .as_object()
                    .ok_or_else(|| "sidecars がオブジェクトではありません".to_string())?;
                let mut sc_map = BTreeMap::<String, Value>::new();
                for (sname, sval) in sc {
                    if let Some(sobj) = sval.as_object() {
                        let mut entry = BTreeMap::<String, Value>::new();
                        for (fk, fv) in sobj {
                            if fk == "projectId" {
                                entry.insert(
                                    fk.clone(),
                                    Value::String("<REDACTED_LOCAL_UUID>".to_string()),
                                );
                            } else {
                                entry.insert(
                                    fk.clone(),
                                    sanitize_value_recursive(fv, Some(fk), home),
                                );
                            }
                        }
                        sc_map.insert(sname.clone(), btree_to_value(entry));
                    } else {
                        sc_map.insert(sname.clone(), sanitize_value_recursive(sval, None, home));
                    }
                }
                root.insert(top_k.clone(), btree_to_value(sc_map));
            }
            _ => {
                root.insert(
                    top_k.clone(),
                    sanitize_value_recursive(top_v, Some(top_k), home),
                );
            }
        }
    }

    Ok((
        btree_to_value(root),
        raw_hostnames,
        allow_total,
        allow_redacted,
    ))
}

fn sanitize_plugin_value(val: &Value, home: &str) -> Value {
    match val {
        Value::Null | Value::Bool(_) | Value::Number(_) => val.clone(),
        Value::String(s) => Value::String(sanitize_json_string(s, home)),
        Value::Array(arr) => {
            Value::Array(arr.iter().map(|v| sanitize_plugin_value(v, home)).collect())
        }
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                let sv = if key_matches_any(
                    k,
                    &["token", "secret", "password", "apikey", "api_key", "authorization", "cookie"],
                ) {
                    Value::String("<REDACTED>".to_string())
                } else {
                    sanitize_plugin_value(v, home)
                };
                sorted.insert(k.clone(), sv);
            }
            btree_to_value(sorted)
        }
    }
}

fn btree_to_value(map: BTreeMap<String, Value>) -> Value {
    let mut out = Map::new();
    for (k, v) in map {
        out.insert(k, v);
    }
    Value::Object(out)
}

fn to_pretty_json(val: &Value) -> Result<String, String> {
    let mut s = serde_json::to_string_pretty(val)
        .map_err(|e| format!("JSON シリアライズ失敗: {e}"))?;
    s.push('\n');
    Ok(s)
}

fn parse_url_host_and_query_keys(
    raw_url: &str,
    extra_domains: &[String],
    warnings: &mut Vec<String>,
    raw_secrets: &mut Vec<String>,
) -> (String, Vec<String>) {
    let (without_frag, _) = raw_url.split_once('#').unwrap_or((raw_url, ""));
    let (base, query) = without_frag.split_once('?').unwrap_or((without_frag, ""));

    let transport_host = if let Some((scheme, rest)) = base.split_once("://") {
        let authority = rest.split('/').next().unwrap_or("");
        let host_only = match authority.rsplit_once('@') {
            Some((userinfo, h)) => {
                if !userinfo.is_empty() && !is_env_reference(userinfo) {
                    warnings.push("url.userinfo".to_string());
                    if let Some((_, pass)) = userinfo.split_once(':') {
                        let trimmed = pass.trim();
                        if trimmed.len() >= 12 && !is_env_reference(trimmed) {
                            raw_secrets.push(trimmed.to_string());
                        }
                    }
                }
                h
            }
            None => authority,
        };
        let safe_host = redact_single_host(host_only, extra_domains)
            .unwrap_or_else(|| host_only.to_string());
        format!("{scheme}://{safe_host}")
    } else {
        "<INVALID_URL>".to_string()
    };

    let mut qkeys = BTreeSet::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, val) = pair.split_once('=').unwrap_or((pair, ""));
        if !key.is_empty() {
            qkeys.insert(key.to_string());
            let trimmed = val.trim();
            if !trimmed.is_empty()
                && !is_env_reference(trimmed)
                && (key_matches_any(key, MCP_SECRET_KEY_SUBSTRINGS)
                    || looks_like_secret_value(trimmed))
            {
                warnings.push(format!("url.query.{key}"));
                if trimmed.len() >= 12 {
                    raw_secrets.push(trimmed.to_string());
                }
            }
        }
    }

    (transport_host, qkeys.into_iter().collect())
}

fn collect_kv_keys_and_warnings(
    obj: Option<&Map<String, Value>>,
    prefix: &str,
    warnings: &mut Vec<String>,
    raw_secrets: &mut Vec<String>,
) -> Vec<String> {
    let Some(map) = obj else {
        return Vec::new();
    };
    let mut keys = BTreeSet::new();
    for (k, v) in map {
        keys.insert(k.clone());
        if let Some(sv) = v.as_str() {
            let trimmed = sv.trim();
            if !trimmed.is_empty() && !is_env_reference(trimmed) {
                let is_secret =
                    key_matches_any(k, MCP_SECRET_KEY_SUBSTRINGS) || looks_like_secret_value(trimmed);
                if is_secret {
                    warnings.push(format!("{prefix}.{k}"));
                    if trimmed.len() >= 12 {
                        raw_secrets.push(trimmed.to_string());
                    }
                }
            }
        }
    }
    keys.into_iter().collect()
}

type McpAuditResult = (Value, Vec<McpAuditEntry>, Vec<String>, Vec<String>);

fn build_mcp_audit(
    mcp_cfg: &Value,
    agents_example: &Value,
    home: &str,
    extra_domains: &[String],
) -> Result<McpAuditResult, String> {
    let servers = mcp_cfg
        .get("mcpServers")
        .and_then(|v| v.as_object())
        .ok_or_else(|| "mcp_config.json に mcpServers オブジェクトがありません".to_string())?;
    let agents_servers: BTreeSet<String> = agents_example
        .get("servers")
        .and_then(|v| v.as_object())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();

    let mut sorted_names: Vec<String> = servers.keys().cloned().collect();
    sorted_names.sort();

    let mut entries = Vec::new();
    let mut json_entries = Vec::new();
    let mut raw_secrets = Vec::new();

    for name in &sorted_names {
        let cfg = servers.get(name).and_then(|v| v.as_object());
        let Some(cfg) = cfg else {
            continue;
        };
        let url_val = cfg
            .get("url")
            .or_else(|| cfg.get("serverUrl"))
            .and_then(|v| v.as_str());
        let cmd_val = cfg.get("command").and_then(|v| v.as_str());
        let kind = if url_val.is_some() {
            "remote"
        } else if cmd_val.is_some() {
            "local"
        } else {
            "unknown"
        };

        let mut warnings = Vec::new();
        let (transport_host, url_query_keys) = match url_val {
            Some(u) => {
                let (h, qk) = parse_url_host_and_query_keys(u, extra_domains, &mut warnings, &mut raw_secrets);
                (Some(h), qk)
            }
            None => (None, Vec::new()),
        };

        let command = cmd_val.map(|c| sanitize_json_string(c, home));
        let args_count = cfg
            .get("args")
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(0);
        let env_keys = collect_kv_keys_and_warnings(
            cfg.get("env").and_then(|v| v.as_object()),
            "env",
            &mut warnings,
            &mut raw_secrets,
        );
        let header_keys = collect_kv_keys_and_warnings(
            cfg.get("headers").and_then(|v| v.as_object()),
            "headers",
            &mut warnings,
            &mut raw_secrets,
        );
        warnings.sort();

        let in_agents = agents_servers.contains(name);

        let mut item = BTreeMap::new();
        item.insert("args_count".to_string(), Value::from(args_count as u64));
        item.insert(
            "command".to_string(),
            command
                .as_ref()
                .map(|c| Value::String(c.clone()))
                .unwrap_or(Value::Null),
        );
        item.insert("env_keys".to_string(), vec_str_to_json(&env_keys));
        item.insert("header_keys".to_string(), vec_str_to_json(&header_keys));
        item.insert("in_agents_mcp_example".to_string(), Value::Bool(in_agents));
        item.insert(
            "inline_secret_warnings".to_string(),
            vec_str_to_json(&warnings),
        );
        item.insert("kind".to_string(), Value::String(kind.to_string()));
        item.insert("name".to_string(), Value::String(name.clone()));
        item.insert(
            "transport_host".to_string(),
            transport_host
                .as_ref()
                .map(|h| Value::String(h.clone()))
                .unwrap_or(Value::Null),
        );
        item.insert(
            "url_query_keys".to_string(),
            vec_str_to_json(&url_query_keys),
        );
        json_entries.push(btree_to_value(item));

        entries.push(McpAuditEntry {
            name: name.clone(),
            kind: kind.to_string(),
            transport_host,
            command,
            env_keys,
            header_keys,
            inline_secret_warnings: warnings,
            in_agents_mcp_example: in_agents,
        });
    }

    let present: BTreeSet<String> = sorted_names.into_iter().collect();
    let agents_only: Vec<String> = agents_servers
        .into_iter()
        .filter(|s| !present.contains(s))
        .collect();

    let mut root = BTreeMap::new();
    root.insert("agents_only_servers".to_string(), vec_str_to_json(&agents_only));
    root.insert("antigravity_servers".to_string(), Value::Array(json_entries));

    Ok((btree_to_value(root), entries, agents_only, raw_secrets))
}

fn vec_str_to_json(items: &[String]) -> Value {
    Value::Array(items.iter().map(|s| Value::String(s.clone())).collect())
}

fn build_inventory(
    home_path: &Path,
    home: &str,
    sanitized_config: &Value,
    gemini_md: &str,
    agents_md: &str,
) -> Result<(Value, InventorySummary), String> {
    let skills_dir = home_path.join(".gemini/config/skills");
    let agents_skills_dir = home_path.join(".agents/skills");
    let plugins_dir = home_path.join(".gemini/config/plugins");

    let mut symlink_to_agents = Vec::new();
    let mut local_real_dirs = Vec::new();
    let mut other_symlinks = Vec::new();

    let skills_entries: Vec<_> = match fs::read_dir(&skills_dir) {
        Ok(rd) => rd.collect(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            eprintln!(
                "警告: skills ディレクトリが無いため空として扱います: {}",
                skills_dir.display()
            );
            Vec::new()
        }
        Err(e) => {
            return Err(format!(
                "skills ディレクトリ読込失敗 {}: {e}",
                skills_dir.display()
            ))
        }
    };
    for entry in skills_entries {
        let entry = entry.map_err(|e| format!("skills エントリ読込失敗: {e}"))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("metadata 取得失敗 {}: {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            let target = fs::read_link(&path)
                .map_err(|e| format!("read_link 失敗 {}: {e}", path.display()))?;
            let resolved = if target.is_absolute() {
                normalize_lexical(&target)
            } else {
                normalize_lexical(&skills_dir.join(&target))
            };
            if resolved.starts_with(&agents_skills_dir) {
                symlink_to_agents.push(name);
            } else {
                other_symlinks.push((name, sanitize_text(&target.to_string_lossy(), home)));
            }
        } else if meta.is_dir() {
            local_real_dirs.push(name);
        }
    }

    symlink_to_agents.sort();
    local_real_dirs.sort();
    other_symlinks.sort_by(|a, b| a.0.cmp(&b.0));

    let mut enabled_plugins = Vec::new();
    let mut disabled_plugins = Vec::new();
    if let Some(pl) = sanitized_config.get("plugins").and_then(|v| v.as_object()) {
        for (name, v) in pl {
            let enabled = v.get("enabled").and_then(|b| b.as_bool()).unwrap_or(false);
            if enabled {
                enabled_plugins.push(name.clone());
            } else {
                disabled_plugins.push(name.clone());
            }
        }
    }
    enabled_plugins.sort();
    disabled_plugins.sort();

    let mut installed_plugin_dirs = 0usize;
    if plugins_dir.is_dir() {
        for entry in fs::read_dir(&plugins_dir)
            .map_err(|e| format!("plugins ディレクトリ読込失敗 {}: {e}", plugins_dir.display()))?
        {
            let entry = entry.map_err(|e| format!("plugins エントリ読込失敗: {e}"))?;
            if entry.path().is_dir() {
                installed_plugin_dirs += 1;
            }
        }
    }

    let sensitive_targets = [
        ("~/.gemini/oauth_creds.json", home_path.join(".gemini/oauth_creds.json")),
        (
            "~/.gemini/gemini-credentials.json",
            home_path.join(".gemini/gemini-credentials.json"),
        ),
        (
            "~/.gemini/google_accounts.json",
            home_path.join(".gemini/google_accounts.json"),
        ),
        ("~/.gemini/antigravity-ide/", home_path.join(".gemini/antigravity-ide")),
        (
            "~/.gemini/config/mcp_config.json",
            home_path.join(".gemini/config/mcp_config.json"),
        ),
        (
            "~/.gemini/antigravity-cli/antigravity-oauth-token",
            home_path.join(".gemini/antigravity-cli/antigravity-oauth-token"),
        ),
        (
            "~/.gemini/antigravity-cli/brain/",
            home_path.join(".gemini/antigravity-cli/brain"),
        ),
        (
            "~/.gemini/antigravity-cli/conversations/",
            home_path.join(".gemini/antigravity-cli/conversations"),
        ),
        (
            "~/.gemini/antigravity-cli/conversation_summaries.db",
            home_path.join(".gemini/antigravity-cli/conversation_summaries.db"),
        ),
        (
            "~/.gemini/antigravity-cli/plugin_data/",
            home_path.join(".gemini/antigravity-cli/plugin_data"),
        ),
    ];
    let mut excluded_sensitive = BTreeMap::new();
    for (label, path) in sensitive_targets {
        excluded_sensitive.insert(label.to_string(), fs::symlink_metadata(&path).is_ok());
    }

    let gemini_md_bytes = gemini_md.len();
    let gemini_md_lines = gemini_md.lines().count();
    let agents_md_bytes = agents_md.len();
    let agents_md_lines = agents_md.lines().count();

    let mut skills_json = BTreeMap::new();
    skills_json.insert(
        "local_real_dirs".to_string(),
        vec_str_to_json(&local_real_dirs),
    );
    skills_json.insert(
        "local_real_dirs_count".to_string(),
        Value::from(local_real_dirs.len() as u64),
    );
    let other_json: Vec<Value> = other_symlinks
        .iter()
        .map(|(n, t)| {
            let mut m = BTreeMap::new();
            m.insert("name".to_string(), Value::String(n.clone()));
            m.insert("target".to_string(), Value::String(t.clone()));
            btree_to_value(m)
        })
        .collect();
    skills_json.insert("other_symlinks".to_string(), Value::Array(other_json));
    skills_json.insert(
        "symlink_to_agents".to_string(),
        vec_str_to_json(&symlink_to_agents),
    );
    skills_json.insert(
        "symlink_to_agents_count".to_string(),
        Value::from(symlink_to_agents.len() as u64),
    );

    let mut plugins_json = BTreeMap::new();
    plugins_json.insert("disabled".to_string(), vec_str_to_json(&disabled_plugins));
    plugins_json.insert(
        "disabled_count".to_string(),
        Value::from(disabled_plugins.len() as u64),
    );
    plugins_json.insert("enabled".to_string(), vec_str_to_json(&enabled_plugins));
    plugins_json.insert(
        "enabled_count".to_string(),
        Value::from(enabled_plugins.len() as u64),
    );
    plugins_json.insert(
        "installed_dir_count".to_string(),
        Value::from(installed_plugin_dirs as u64),
    );

    let mut rules_json = BTreeMap::new();
    rules_json.insert("agents_md_bytes".to_string(), Value::from(agents_md_bytes as u64));
    rules_json.insert("agents_md_lines".to_string(), Value::from(agents_md_lines as u64));
    rules_json.insert("gemini_md_bytes".to_string(), Value::from(gemini_md_bytes as u64));
    rules_json.insert("gemini_md_lines".to_string(), Value::from(gemini_md_lines as u64));

    let mut excluded_json = BTreeMap::new();
    for (k, v) in &excluded_sensitive {
        excluded_json.insert(k.clone(), Value::Bool(*v));
    }

    let mut root = BTreeMap::new();
    root.insert(
        "excluded_sensitive_paths_present".to_string(),
        btree_to_value(excluded_json),
    );
    root.insert("plugins".to_string(), btree_to_value(plugins_json));
    root.insert("rules_stats".to_string(), btree_to_value(rules_json));
    root.insert("skills".to_string(), btree_to_value(skills_json));

    let summary = InventorySummary {
        symlink_to_agents,
        local_real_dirs,
        other_symlinks,
        enabled_plugins,
        disabled_plugins,
        installed_plugin_dirs,
        gemini_md_bytes,
        gemini_md_lines,
        agents_md_bytes,
        agents_md_lines,
        excluded_sensitive,
    };

    Ok((btree_to_value(root), summary))
}

fn json_str_at(val: &Value, path: &[&str]) -> String {
    let mut cur = val;
    for key in path {
        match cur.get(*key) {
            Some(next) => cur = next,
            None => return "<unset>".to_string(),
        }
    }
    match cur {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}

fn build_config_summary(
    cfg: &Value,
    cli_settings: &Value,
    gemini_settings: &Value,
    allow_total: usize,
    allow_redacted: usize,
) -> ConfigSummary {
    let trusted_workspaces = cli_settings
        .get("trustedWorkspaces")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    ConfigSummary {
        auto_execution_policy: json_str_at(cfg, &["userSettings", "autoExecutionPolicy"]),
        permission_preset: json_str_at(cfg, &["userSettings", "permissionPreset"]),
        enable_terminal_sandbox: json_str_at(cfg, &["userSettings", "enableTerminalSandbox"]),
        non_workspace_file_access: json_str_at(cfg, &["userSettings", "nonWorkspaceFileAccessPolicy"]),
        remote_control_enabled: json_str_at(cfg, &["userSettings", "remoteControlEnabled"]),
        allow_total,
        allow_redacted,
        cli_model: json_str_at(cli_settings, &["model"]),
        cli_tool_permission: json_str_at(cli_settings, &["toolPermission"]),
        trusted_workspaces,
        gemini_default_approval: json_str_at(gemini_settings, &["general", "defaultApprovalMode"]),
        gemini_debug_keystroke: json_str_at(gemini_settings, &["general", "debugKeystrokeLogging"]),
        gemini_tool_sandboxing: json_str_at(gemini_settings, &["security", "toolSandboxing"]),
        gemini_disable_yolo: json_str_at(gemini_settings, &["security", "disableYoloMode"]),
        gemini_browser_confirm: json_str_at(
            gemini_settings,
            &["agents", "browser", "confirmSensitiveActions"],
        ),
        gemini_auth_type: json_str_at(gemini_settings, &["security", "auth", "selectedType"]),
    }
}

fn render_review_snapshot(
    cfg: &ConfigSummary,
    mcp_entries: &[McpAuditEntry],
    agents_only_mcp: &[String],
    inv: &InventorySummary,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    let push = |buf: &mut Vec<String>, s: &str| buf.push(s.to_string());

    push(&mut lines, "# Antigravity 設定レビュー用スナップショット");
    push(&mut lines, "");
    push(
        &mut lines,
        "このファイルは `~/.gemini/` および `~/.agents/AGENTS.md` から許可リスト抽出・マスク処理を行って生成した、",
    );
    push(
        &mut lines,
        "Gemini アプリによる設定レビュー用の要約です。生成元は `bin/export-antigravity.rs` です。",
    );
    push(&mut lines, "");

    push(&mut lines, "## 1. リポジトリ内の参照ファイルマップ");
    push(&mut lines, "");
    push(&mut lines, "| リポジトリ内パス | 元ファイル | 内容・用途 |");
    push(&mut lines, "| --- | --- | --- |");
    push(
        &mut lines,
        "| `rules/GEMINI.md` | `~/.gemini/GEMINI.md` | Antigravity グローバル指示（絶対パスを `$HOME` 化） |",
    );
    push(
        &mut lines,
        "| `rules/AGENTS.reference.md` | `~/.agents/AGENTS.md` | 全ハーネス共通指示の参照コピー（クロスチェック用） |",
    );
    push(
        &mut lines,
        "| `sanitized/config.json` | `~/.gemini/config/config.json` | 権限・プラグイン・sidecar 設定（ホスト名・長大許可・UUID をマスク） |",
    );
    push(
        &mut lines,
        "| `sanitized/antigravity-cli-settings.json` | `~/.gemini/antigravity-cli/settings.json` | Antigravity CLI 既定モデル・権限・信頼ワークスペース |",
    );
    push(
        &mut lines,
        "| `sanitized/gemini-cli-settings.json` | `~/.gemini/settings.json` | Gemini CLI 側設定（Antigravity CLI との住み分け確認用） |",
    );
    push(
        &mut lines,
        "| `sanitized/mcp-audit.json` | `mcp_config.json` + `mcp.example.json` | MCP サーバの接続先ホスト・キー名・インライン秘密警告（生値は非出力） |",
    );
    push(
        &mut lines,
        "| `sanitized/inventory.json` | `~/.gemini/config/{skills,plugins}` | スキル symlink/実体・プラグイン有効数・意図的除外パス一覧 |",
    );
    push(&mut lines, "");

    push(&mut lines, "## 2. セキュリティ・権限設定の要点");
    push(&mut lines, "");
    push(
        &mut lines,
        &format!(
            "- **コマンド自動実行 (`autoExecutionPolicy`)**: `{}`",
            cfg.auto_execution_policy
        ),
    );
    push(
        &mut lines,
        &format!(
            "- **権限プリセット (`permissionPreset`)**: `{}`",
            cfg.permission_preset
        ),
    );
    push(
        &mut lines,
        &format!(
            "- **ターミナルサンドボックス (`enableTerminalSandbox`)**: `{}`",
            cfg.enable_terminal_sandbox
        ),
    );
    push(
        &mut lines,
        &format!(
            "- **ワークスペース外アクセス (`nonWorkspaceFileAccessPolicy`)**: `{}`",
            cfg.non_workspace_file_access
        ),
    );
    push(
        &mut lines,
        &format!(
            "- **リモートコントロール (`remoteControlEnabled`)**: `{}`（ホスト名は `<REDACTED>`）",
            cfg.remote_control_enabled
        ),
    );
    push(
        &mut lines,
        &format!(
            "- **常時許可ルール (`globalPermissionGrants.allow`)**: 全 {} 件（うち長大・代入・改行含む {} 件を縮約マスク）",
            cfg.allow_total, cfg.allow_redacted
        ),
    );
    push(
        &mut lines,
        &format!(
            "- **Antigravity CLI 設定**: `model={}`, `toolPermission={}`",
            cfg.cli_model, cfg.cli_tool_permission
        ),
    );
    if cfg.trusted_workspaces.is_empty() {
        push(&mut lines, "- **信頼済みワークスペース (`trustedWorkspaces`)**: なし");
    } else {
        push(&mut lines, "- **信頼済みワークスペース (`trustedWorkspaces`)**:");
        for w in &cfg.trusted_workspaces {
            push(&mut lines, &format!("  - `{w}`"));
        }
    }
    push(&mut lines, "- **Gemini CLI 設定 (`~/.gemini/settings.json`)**:");
    push(
        &mut lines,
        &format!("  - `defaultApprovalMode`: `{}`", cfg.gemini_default_approval),
    );
    push(
        &mut lines,
        &format!("  - `debugKeystrokeLogging`: `{}`", cfg.gemini_debug_keystroke),
    );
    push(
        &mut lines,
        &format!("  - `toolSandboxing`: `{}`", cfg.gemini_tool_sandboxing),
    );
    push(
        &mut lines,
        &format!("  - `disableYoloMode`: `{}`", cfg.gemini_disable_yolo),
    );
    push(
        &mut lines,
        &format!(
            "  - `agents.browser.confirmSensitiveActions`: `{}`",
            cfg.gemini_browser_confirm
        ),
    );
    push(
        &mut lines,
        &format!("  - `security.auth.selectedType`: `{}`", cfg.gemini_auth_type),
    );
    push(&mut lines, "");

    push(&mut lines, "## 3. ルール二重管理の状況");
    push(&mut lines, "");
    push(
        &mut lines,
        &format!(
            "- `rules/GEMINI.md`（正本 `~/.gemini/GEMINI.md`）: {} バイト / {} 行",
            inv.gemini_md_bytes, inv.gemini_md_lines
        ),
    );
    push(
        &mut lines,
        &format!(
            "- `rules/AGENTS.reference.md`（参照 `~/.agents/AGENTS.md`）: {} バイト / {} 行",
            inv.agents_md_bytes, inv.agents_md_lines
        ),
    );
    push(
        &mut lines,
        "- 両者間で役割分担の重複、古い表記、または指示の矛盾がないか突き合わせレビューが必要です。",
    );
    push(&mut lines, "");

    push(&mut lines, "## 4. プラグイン棚卸し");
    push(&mut lines, "");
    let total_plugins = inv.enabled_plugins.len() + inv.disabled_plugins.len();
    let enabled_str = if inv.enabled_plugins.is_empty() {
        "なし".to_string()
    } else {
        inv.enabled_plugins
            .iter()
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    push(
        &mut lines,
        &format!(
            "- `config.json` 登録数: {} 件（有効: {} 件 [{}] / 無効: {} 件）",
            total_plugins,
            inv.enabled_plugins.len(),
            enabled_str,
            inv.disabled_plugins.len()
        ),
    );
    push(
        &mut lines,
        &format!(
            "- `~/.gemini/config/plugins/` 配下の実ディレクトリ数: {} 個",
            inv.installed_plugin_dirs
        ),
    );
    push(&mut lines, "");

    push(&mut lines, "## 5. スキルの分断状況");
    push(&mut lines, "");
    push(
        &mut lines,
        &format!(
            "- `~/.agents/skills/` への symlink: {} 本",
            inv.symlink_to_agents.len()
        ),
    );
    push(
        &mut lines,
        &format!(
            "- `~/.gemini/config/skills/` 内のローカル実体ディレクトリ: {} 本",
            inv.local_real_dirs.len()
        ),
    );
    if !inv.other_symlinks.is_empty() {
        push(
            &mut lines,
            &format!("- その他の symlink: {} 本", inv.other_symlinks.len()),
        );
    }
    push(&mut lines, "");
    if !inv.local_real_dirs.is_empty() {
        push(&mut lines, "未統合のローカル実体スキル一覧:");
        push(&mut lines, "");
        for d in &inv.local_real_dirs {
            push(&mut lines, &format!("- `{d}`"));
        }
        push(&mut lines, "");
    }

    push(&mut lines, "## 6. MCP 監査結果");
    push(&mut lines, "");
    push(
        &mut lines,
        "| サーバ名 | 種別 | 接続先 / コマンド | env キー | header キー | 秘密直書き警告 | agents 例と一致 |",
    );
    push(&mut lines, "| --- | --- | --- | --- | --- | --- | --- |");
    for e in mcp_entries {
        let endpoint = e
            .transport_host
            .as_deref()
            .or(e.command.as_deref())
            .unwrap_or("-");
        let env_str = if e.env_keys.is_empty() {
            "-".to_string()
        } else {
            e.env_keys.join(", ")
        };
        let hdr_str = if e.header_keys.is_empty() {
            "-".to_string()
        } else {
            e.header_keys.join(", ")
        };
        let warn_str = if e.inline_secret_warnings.is_empty() {
            "なし".to_string()
        } else {
            format!("**{}**", e.inline_secret_warnings.join(", "))
        };
        let match_str = if e.in_agents_mcp_example { "Yes" } else { "No" };
        push(
            &mut lines,
            &format!(
                "| `{}` | `{}` | `{}` | `{}` | `{}` | {} | {} |",
                e.name, e.kind, endpoint, env_str, hdr_str, warn_str, match_str
            ),
        );
    }
    push(&mut lines, "");
    let warned_servers: Vec<&McpAuditEntry> = mcp_entries
        .iter()
        .filter(|e| !e.inline_secret_warnings.is_empty())
        .collect();
    if !warned_servers.is_empty() {
        for w in warned_servers {
            push(
                &mut lines,
                &format!(
                    "- **要対応（秘密直書き検出）**: `{}` の `{}` が環境変数参照ではなく生値として設定されています。",
                    w.name,
                    w.inline_secret_warnings.join("`, `")
                ),
            );
        }
    }
    if !agents_only_mcp.is_empty() {
        push(
            &mut lines,
            &format!(
                "- `~/.agents/mcp.example.json` 側のみに存在するキー（{} 件）:",
                agents_only_mcp.len()
            ),
        );
        for s in agents_only_mcp {
            push(&mut lines, &format!("  - `{s}`"));
        }
    }
    push(&mut lines, "");

    push(&mut lines, "## 7. 意図的にリポジトリから除外した機密・状態ファイル");
    push(&mut lines, "");
    for (label, present) in &inv.excluded_sensitive {
        let status = if *present { "ローカルに存在（除外済）" } else { "ローカルに無し" };
        push(&mut lines, &format!("- `{label}`: {status}"));
    }
    push(&mut lines, "");

    push(&mut lines, "## 8. Gemini アプリ向け推奨レビュー観点");
    push(&mut lines, "");
    push(&mut lines, "<!-- markdownlint-disable MD013 -->");
    let mut perm_flags: Vec<String> = Vec::new();
    if cfg.permission_preset != "<unset>" {
        perm_flags.push(format!("`permissionPreset: {}`", cfg.permission_preset));
    }
    if cfg.auto_execution_policy != "<unset>" {
        perm_flags.push(format!("`autoExecutionPolicy: {}`", cfg.auto_execution_policy));
    }
    if cfg.enable_terminal_sandbox == "false" {
        perm_flags.push("`enableTerminalSandbox: false`".to_string());
    }
    if cfg.non_workspace_file_access != "<unset>"
        && cfg.non_workspace_file_access.contains("ALLOW")
    {
        perm_flags.push(format!(
            "`nonWorkspaceFileAccessPolicy: {}`",
            cfg.non_workspace_file_access
        ));
    }
    if cfg.cli_tool_permission != "<unset>" && cfg.cli_tool_permission != "default" {
        perm_flags.push(format!("`toolPermission: {}`", cfg.cli_tool_permission));
    }
    if !cfg.trusted_workspaces.is_empty() {
        perm_flags.push(format!(
            "`trustedWorkspaces` ({} 件)",
            cfg.trusted_workspaces.len()
        ));
    }
    let perm_summary = if perm_flags.is_empty() {
        "現在の権限・サンドボックス設定".to_string()
    } else {
        perm_flags.join(" + ")
    };
    push(
        &mut lines,
        &format!(
            "1. **過剰な権限緩和の妥当性**: {perm_summary} の組み合わせにリスクがないか。"
        ),
    );
    push(
        &mut lines,
        "2. **ルール二重管理の整理**: `rules/GEMINI.md` と `rules/AGENTS.reference.md` の重複・役割分担の曖昧さ・陳腐化記述がないか。",
    );
    let warned_names: Vec<String> = mcp_entries
        .iter()
        .filter(|e| !e.inline_secret_warnings.is_empty())
        .map(|e| format!("`{}`", e.name))
        .collect();
    if warned_names.is_empty() {
        push(
            &mut lines,
            "3. **MCP 設定の秘密管理と正本統合**: インライン秘密警告は未検出。引き続き `~/.agents/mcp.json` からの単一ソース化を確認。",
        );
    } else {
        push(
            &mut lines,
            &format!(
                "3. **MCP 設定の秘密管理と正本統合**: インライン秘密警告（{}）の `${{ENV}}` 化と、`~/.agents/mcp.json` からの単一ソース化。",
                warned_names.join(", ")
            ),
        );
    }
    push(
        &mut lines,
        &format!(
            "4. **プラグイン・スキルの棚卸し**: 無効プラグイン {} 件の整理と、ローカル実体スキル {} 本の統合要否。",
            inv.disabled_plugins.len(),
            inv.local_real_dirs.len()
        ),
    );
    push(
        &mut lines,
        "5. **Antigravity CLI と Gemini CLI の設定整合性**: `antigravity-cli-settings.json` と `gemini-cli-settings.json` の競合や不要設定。",
    );
    push(&mut lines, "<!-- markdownlint-enable MD013 -->");

    let mut result = lines.join("\n");
    result.push('\n');
    result
}

fn self_audit(files: &BTreeMap<PathBuf, String>, audit: &AuditInputs) -> Result<(), String> {
    let mut violations = Vec::new();
    for (rel_path, content) in files {
        let path_str = rel_path.display().to_string();
        if content.contains(&audit.home) {
            violations.push(format!("{path_str}: 生の HOME パスが残存しています"));
        }
        if contains_unredacted_bearer(content) {
            violations.push(format!(
                "{path_str}: 未マスクの Bearer トークンが残存しています"
            ));
        }
        for prefix in SECRET_PREFIXES {
            if content.contains(prefix) {
                violations.push(format!(
                    "{path_str}: 既知の秘密接頭辞パターン ({prefix}*) を検出しました"
                ));
            }
        }
        for (idx, _) in audit
            .raw_hostnames
            .iter()
            .enumerate()
            .filter(|(_, h)| !h.is_empty() && content.contains(h.as_str()))
        {
            violations.push(format!(
                "{path_str}: マスク対象のホスト名 #{idx} が残存しています"
            ));
        }
        for (idx, _) in audit
            .raw_mcp_secrets
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.is_empty() && content.contains(s.as_str()))
        {
            violations.push(format!(
                "{path_str}: mcp_config.json 由来の生秘密値 #{idx} が残存しています"
            ));
        }
    }

    if violations.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "自己秘密検証（Self-Audit）に失敗したため出力を中止しました:\n  - {}",
            violations.join("\n  - ")
        ))
    }
}

fn run() -> Result<ExitCode, String> {
    let cli = parse_args()?;
    let home_path = home_dir()?;
    let home = home_path.to_string_lossy().into_owned();
    let repo_root = cli
        .repo_root
        .unwrap_or_else(|| home_path.join("antigravity-config"));

    let gemini_md_raw = read_text(&home_path.join(".gemini/GEMINI.md"))?;
    let agents_md_raw = read_text(&home_path.join(".agents/AGENTS.md"))?;
    let config_raw = read_json(&home_path.join(".gemini/config/config.json"))?;
    let cli_settings_raw =
        read_json_optional(&home_path.join(".gemini/antigravity-cli/settings.json"))?;
    let gemini_settings_raw = read_json_optional(&home_path.join(".gemini/settings.json"))?;
    let mcp_cfg_raw = read_json(&home_path.join(".gemini/config/mcp_config.json"))?;
    let agents_mcp_example_raw = read_json_optional(&home_path.join(".agents/mcp.example.json"))?;

    let (sanitized_config, raw_hostnames, allow_total, allow_redacted) =
        sanitize_config_json(&config_raw, &home)?;
    let mut extra_domains = env_redact_domains();
    for h in &raw_hostnames {
        let lower = h.trim().to_ascii_lowercase();
        if !lower.is_empty() && !extra_domains.contains(&lower) {
            extra_domains.push(lower);
        }
    }

    let gemini_md = sanitize_text_with_domains(&gemini_md_raw, &home, &extra_domains);
    let agents_md = sanitize_text_with_domains(&agents_md_raw, &home, &extra_domains);

    let sanitized_cli_settings = sanitize_value_recursive(&cli_settings_raw, None, &home);
    let sanitized_gemini_settings = sanitize_value_recursive(&gemini_settings_raw, None, &home);

    let (mcp_audit_json, mcp_entries, agents_only_mcp, raw_mcp_secrets) =
        build_mcp_audit(&mcp_cfg_raw, &agents_mcp_example_raw, &home, &extra_domains)?;
    let (inventory_json, inventory_summary) = build_inventory(
        &home_path,
        &home,
        &sanitized_config,
        &gemini_md,
        &agents_md,
    )?;

    let cfg_summary = build_config_summary(
        &sanitized_config,
        &sanitized_cli_settings,
        &sanitized_gemini_settings,
        allow_total,
        allow_redacted,
    );
    let review_snapshot = render_review_snapshot(
        &cfg_summary,
        &mcp_entries,
        &agents_only_mcp,
        &inventory_summary,
    );

    let mut outputs = BTreeMap::<PathBuf, String>::new();
    outputs.insert(PathBuf::from("rules/GEMINI.md"), gemini_md);
    outputs.insert(PathBuf::from("rules/AGENTS.reference.md"), agents_md);
    outputs.insert(
        PathBuf::from("sanitized/config.json"),
        to_pretty_json(&sanitized_config)?,
    );
    outputs.insert(
        PathBuf::from("sanitized/antigravity-cli-settings.json"),
        to_pretty_json(&sanitized_cli_settings)?,
    );
    outputs.insert(
        PathBuf::from("sanitized/gemini-cli-settings.json"),
        to_pretty_json(&sanitized_gemini_settings)?,
    );
    outputs.insert(
        PathBuf::from("sanitized/mcp-audit.json"),
        to_pretty_json(&mcp_audit_json)?,
    );
    outputs.insert(
        PathBuf::from("sanitized/inventory.json"),
        to_pretty_json(&inventory_json)?,
    );
    outputs.insert(PathBuf::from("REVIEW_SNAPSHOT.md"), review_snapshot);

    let audit_inputs = AuditInputs {
        home,
        raw_hostnames,
        raw_mcp_secrets,
    };
    self_audit(&outputs, &audit_inputs)?;

    match cli.mode {
        Mode::Check => {
            let mut drifted = Vec::new();
            for (rel, expected) in &outputs {
                let dst = repo_root.join(rel);
                match fs::read_to_string(&dst) {
                    Ok(actual) if actual == *expected => {}
                    Ok(_) => drifted.push(format!("差分あり: {}", rel.display())),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        drifted.push(format!("未生成: {}", rel.display()))
                    }
                    Err(e) => drifted.push(format!("読み取り失敗 ({e}): {}", rel.display())),
                }
            }
            if drifted.is_empty() {
                println!(
                    "OK: {} ファイルが最新かつ自己秘密検証をパスしています。",
                    outputs.len()
                );
                Ok(ExitCode::SUCCESS)
            } else {
                eprintln!("DRIFT: 再生成が必要です:");
                for d in drifted {
                    eprintln!("  - {d}");
                }
                Ok(ExitCode::FAILURE)
            }
        }
        Mode::Write => {
            for (rel, content) in &outputs {
                let dst = repo_root.join(rel);
                if let Some(parent) = dst.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("ディレクトリ作成失敗 {}: {e}", parent.display()))?;
                }
                atomic_write(&dst, content)?;
            }
            println!(
                "DONE: {} ファイルを {} に書き出し、自己秘密検証をパスしました。",
                outputs.len(),
                repo_root.display()
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("ERROR: {msg}");
            ExitCode::FAILURE
        }
    }
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("親ディレクトリが不明です: {}", path.display()))?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("ファイル名が不正です: {}", path.display()))?;
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));
    let write_res = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .and_then(|mut f| f.write_all(content.as_bytes()));
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("一時ファイル書き込み失敗 {}: {e}", tmp_path.display()));
    }
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("原子的置換失敗 {}: {e}", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_bearer_with_multiple_spaces_or_tabs() {
        let input = "Authorization: Bearer   abcdefghijklmnop1234] and Bearer\tzzzzzzzzzzzzzzzz}";
        let out = redact_bearer_runs(input);
        assert_eq!(
            out,
            "Authorization: Bearer <REDACTED_SECRET>] and Bearer <REDACTED_SECRET>}"
        );
    }

    #[test]
    fn sanitize_text_preserves_json_braces() {
        let input = r#"{"k":"sk-1234567890abcdef"}"#;
        let out = sanitize_text(input, "/home/alice");
        assert_eq!(out, r#"{"k":"<REDACTED_SECRET>"}"#);
    }

    #[test]
    fn url_query_and_userinfo_secrets_raise_warnings() {
        let mut warnings = Vec::new();
        let mut raw_secrets = Vec::new();
        let (host, qkeys) = parse_url_host_and_query_keys(
            "https://user:supersecretpass123@mcp.example.invalid/sse?api_key=rawsecretvalue1234&mode=fast",
            &[],
            &mut warnings,
            &mut raw_secrets,
        );
        assert_eq!(host, "https://mcp.example.invalid");
        assert_eq!(qkeys, vec!["api_key".to_string(), "mode".to_string()]);
        assert!(warnings.contains(&"url.userinfo".to_string()));
        assert!(warnings.contains(&"url.query.api_key".to_string()));
        assert!(raw_secrets.contains(&"supersecretpass123".to_string()));
        assert!(raw_secrets.contains(&"rawsecretvalue1234".to_string()));
    }

    #[test]
    fn normalize_lexical_resolves_relative_agents_symlink() {
        let skills_dir = Path::new("/home/alice/.gemini/config/skills");
        let agents_dir = Path::new("/home/alice/.agents/skills");
        let resolved = normalize_lexical(&skills_dir.join("../../../.agents/skills/my-skill"));
        assert!(resolved.starts_with(agents_dir));
    }

    #[test]
    fn bearer_detection_and_redaction_are_case_insensitive() {
        assert!(looks_like_secret_value("BEARER abcdefghijklmnop1234"));
        assert!(looks_like_secret_value("bearer\tabcdefghijklmnop1234"));
        assert!(looks_like_secret_value("BeArEr abcdefghijklmnop1234"));
        assert!(!looks_like_secret_value("BEARER ${MY_TOKEN}"));
        assert!(is_env_reference("BEARER ${MY_TOKEN}"));
        assert!(is_env_reference("bearer\t{env:MY_TOKEN}"));

        let input = "auth=BEARER abcdefghijklmnop1234, alt=bearer zzzzzzzzzzzzzzzz";
        let out = redact_bearer_runs(input);
        assert_eq!(
            out,
            "auth=Bearer <REDACTED_SECRET>, alt=Bearer <REDACTED_SECRET>"
        );
        assert!(!contains_unredacted_bearer(&out));
        assert!(contains_unredacted_bearer("Authorization: BEARER abcdefghijklmnop1234"));
    }

    #[test]
    fn personal_domains_are_redacted_in_urls_and_text() {
        let mut warnings = Vec::new();
        let mut raw_secrets = Vec::new();
        let (host1, _) = parse_url_host_and_query_keys(
            "https://memory-mcp.myhome.pp.ua/mcp",
            &[],
            &mut warnings,
            &mut raw_secrets,
        );
        assert_eq!(host1, "https://memory-mcp.<redacted>");

        let (host2, _) = parse_url_host_and_query_keys(
            "https://node1.tail1234.ts.net:8443/api",
            &[],
            &mut warnings,
            &mut raw_secrets,
        );
        assert_eq!(host2, "https://node1.<redacted>:8443");

        let (host3, _) = parse_url_host_and_query_keys(
            "https://api.custom.internal.test/v1",
            &["custom.internal.test".to_string()],
            &mut warnings,
            &mut raw_secrets,
        );
        assert_eq!(host3, "https://api.<redacted>");

        let text = sanitize_text_with_domains(
            "See https://app.myhome.pp.ua/path and https://mcp.context7.com/ok",
            "/home/alice",
            &[],
        );
        assert_eq!(
            text,
            "See https://app.<redacted>/path and https://mcp.context7.com/ok"
        );
    }

    #[test]
    fn review_snapshot_section8_is_dynamic() {
        let cfg = ConfigSummary {
            auto_execution_policy: "CASCADE_COMMANDS_AUTO_EXECUTION_EAGER".to_string(),
            permission_preset: "AGENT_PERMISSION_PRESET_TURBO".to_string(),
            enable_terminal_sandbox: "true".to_string(),
            non_workspace_file_access: "AGENT_SETTING_POLICY_ALLOW".to_string(),
            remote_control_enabled: "false".to_string(),
            allow_total: 10,
            allow_redacted: 2,
            cli_model: "Gemini".to_string(),
            cli_tool_permission: "always-proceed".to_string(),
            trusted_workspaces: vec![],
            gemini_default_approval: "default".to_string(),
            gemini_debug_keystroke: "false".to_string(),
            gemini_tool_sandboxing: "true".to_string(),
            gemini_disable_yolo: "true".to_string(),
            gemini_browser_confirm: "true".to_string(),
            gemini_auth_type: "gemini-api-key".to_string(),
        };
        let inv = InventorySummary {
            symlink_to_agents: vec![],
            local_real_dirs: vec!["s1".to_string(), "s2".to_string()],
            other_symlinks: vec![],
            enabled_plugins: vec!["swarm".to_string()],
            disabled_plugins: vec!["p1".to_string(), "p2".to_string(), "p3".to_string()],
            installed_plugin_dirs: 4,
            gemini_md_bytes: 100,
            gemini_md_lines: 5,
            agents_md_bytes: 200,
            agents_md_lines: 10,
            excluded_sensitive: BTreeMap::new(),
        };
        let md = render_review_snapshot(&cfg, &[], &[], &inv);
        assert!(!md.contains("enableTerminalSandbox: false"));
        assert!(!md.contains("21 本"));
        assert!(md.contains("無効プラグイン 3 件の整理と、ローカル実体スキル 2 本の統合要否。"));
        assert!(md.contains("インライン秘密警告は未検出"));
    }

    #[test]
    fn sensitive_key_context_is_preserved_into_array_elements() {
        let raw: Value = serde_json::from_str(
            r#"{"apiKey":["plain-value-one","plain-value-two"],"nested":{"token":["plain-token"]},"label":["sk-1234567890abcdef"],"plainList":["plain-item"]}"#,
        )
        .expect("test JSON must parse");
        let sanitized = sanitize_value_recursive(&raw, None, "/home/alice");
        assert_eq!(
            sanitized["apiKey"][0],
            Value::String("<REDACTED>".to_string())
        );
        assert_eq!(
            sanitized["apiKey"][1],
            Value::String("<REDACTED>".to_string())
        );
        assert_eq!(
            sanitized["nested"]["token"][0],
            Value::String("<REDACTED>".to_string())
        );
        assert_eq!(
            sanitized["label"][0],
            Value::String("<REDACTED_SECRET>".to_string())
        );
        assert_eq!(
            sanitized["plainList"][0],
            Value::String("plain-item".to_string())
        );
    }

    #[test]
    fn conflicting_mode_flags_are_rejected() {
        let err = match parse_args_from(["--check", "--write"].into_iter().map(String::from)) {
            Err(e) => e,
            Ok(_) => panic!("conflicting mode flags must fail"),
        };
        assert!(err.contains("--write"), "unexpected error: {err}");
        assert!(parse_args_from(["--check"].into_iter().map(String::from)).is_ok());
        assert!(parse_args_from(["--check", "--check"].into_iter().map(String::from)).is_ok());
        assert!(parse_args_from(
            ["--check", "--repo", "/tmp/ag"]
                .into_iter()
                .map(String::from)
        )
        .is_ok());
    }
}
