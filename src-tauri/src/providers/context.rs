//! Read-only access to each tool's local conversations, plus editing of the
//! global instruction file (AGENTS.md, CLAUDE.md, GEMINI.md).

use std::fs::{self, File};
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::Value;

use super::{sources::write_private, Env, Provider};

const MAX_SESSIONS: usize = 300;
const SUMMARY_LINES: usize = 80;
const MAX_MESSAGES: usize = 2000;

#[derive(Debug, Clone, Serialize)]
pub struct SessionSummary {
    /// Path relative to the provider's folder, used to open the session.
    pub id: String,
    pub title: String,
    pub project: Option<String>,
    pub updated_at: u64,
    pub size: u64,
    pub resume_command: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Message {
    pub role: &'static str,
    pub text: String,
}

fn roots(provider: Provider, env: &Env) -> Vec<(&'static str, PathBuf)> {
    let gemini = env.home.join(".gemini");
    match provider {
        Provider::Codex => vec![("sessions", env.codex_dir.join("sessions"))],
        Provider::Claude => vec![("projects", env.claude_dir.join("projects"))],
        Provider::Antigravity => vec![
            ("app", gemini.join("antigravity").join("brain")),
            ("cli", gemini.join("antigravity-cli").join("brain")),
            ("ide", gemini.join("antigravity-ide").join("brain")),
        ],
    }
}

fn entries(path: &Path) -> Vec<PathBuf> {
    fs::read_dir(path)
        .map(|dir| dir.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default()
}

fn collect_jsonl(dir: &Path, depth: u8, found: &mut Vec<PathBuf>) {
    for path in entries(dir) {
        if path.is_dir() {
            if depth > 0 {
                collect_jsonl(&path, depth - 1, found);
            }
        } else if path.extension().is_some_and(|e| e == "jsonl") {
            found.push(path);
        }
    }
}

fn modified(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Files that make up one Antigravity conversation folder.
fn brain_files(dir: &Path) -> (Option<PathBuf>, Vec<PathBuf>) {
    let logs = dir.join(".system_generated").join("logs");
    let transcript = ["transcript.jsonl", "transcript_full.jsonl"]
        .iter()
        .map(|n| logs.join(n))
        .find(|p| p.is_file());
    let mut notes: Vec<PathBuf> = entries(dir)
        .into_iter()
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e == "md"))
        .collect();
    notes.sort();
    (transcript, notes)
}

pub fn list(provider: Provider, env: &Env) -> Result<Vec<SessionSummary>> {
    let mut found: Vec<(u64, &'static str, PathBuf, PathBuf)> = Vec::new();
    for (label, root) in roots(provider, env) {
        let mut paths = Vec::new();
        match provider {
            Provider::Codex => collect_jsonl(&root, 3, &mut paths),
            // Only top-level session files; sub-agent logs live deeper.
            Provider::Claude => {
                for project in entries(&root) {
                    collect_jsonl(&project, 0, &mut paths);
                }
            }
            Provider::Antigravity => paths.extend(entries(&root).into_iter().filter(|p| {
                let (transcript, notes) = brain_files(p);
                transcript.is_some() || !notes.is_empty()
            })),
        }
        for path in paths {
            let time = if path.is_dir() {
                let (transcript, notes) = brain_files(&path);
                transcript.iter().chain(&notes).map(|p| modified(p)).max().unwrap_or(0)
            } else {
                modified(&path)
            };
            found.push((time, label, root.clone(), path));
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.truncate(MAX_SESSIONS);
    Ok(found
        .into_iter()
        .filter_map(|(time, label, root, path)| summarize(provider, label, &root, &path, time))
        .collect())
}

fn summarize(
    provider: Provider,
    label: &str,
    root: &Path,
    path: &Path,
    updated_at: u64,
) -> Option<SessionSummary> {
    let relative = path.strip_prefix(root).ok()?.to_str()?.replace('\\', "/");
    let stem = path.file_stem()?.to_str()?.to_string();
    let mut project = None;
    let mut title = None;
    let mut native_id = None;
    let size;

    if path.is_dir() {
        let (transcript, notes) = brain_files(path);
        size = transcript
            .iter()
            .chain(&notes)
            .filter_map(|p| fs::metadata(p).ok())
            .map(|m| m.len())
            .sum();
        title = transcript
            .as_ref()
            .and_then(|p| parse_lines(p, SUMMARY_LINES).into_iter().find(|m| m.role == "user"))
            .map(|m| m.text);
        if title.is_none() {
            title = notes.first().and_then(|p| {
                fs::read_to_string(p).ok()?.lines().find_map(|l| {
                    let l = l.trim_start_matches('#').trim();
                    (!l.is_empty()).then(|| l.to_string())
                })
            });
        }
    } else {
        size = fs::metadata(path).ok()?.len();
        for value in json_lines(path, SUMMARY_LINES) {
            let meta = value.get("payload").unwrap_or(&value);
            if project.is_none() {
                project = meta.get("cwd").and_then(Value::as_str).map(String::from);
            }
            if value.get("type").and_then(Value::as_str) == Some("session_meta") {
                native_id = meta.get("id").and_then(Value::as_str).map(String::from);
            }
            if title.is_none() {
                title = message_of(&value)
                    .filter(|m| m.role == "user")
                    .map(|m| m.text);
            }
        }
        title.as_ref()?; // Empty or aborted sessions have nothing to show.
    }

    let title = title.unwrap_or_else(|| stem.clone());
    let title: String = title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(120)
        .collect();
    // Only identifiers that are safe to paste into a shell are offered.
    let safe = |id: &str| id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    let resume_command = match provider {
        Provider::Claude => Some(&stem).filter(|id| safe(id)).map(|id| format!("claude --resume {id}")),
        Provider::Codex => native_id
            .as_ref()
            .filter(|id| safe(id))
            .map(|id| format!("codex resume {id}")),
        Provider::Antigravity => None,
    };
    Some(SessionSummary {
        id: format!("{label}/{relative}"),
        title,
        project,
        updated_at,
        size,
        resume_command,
    })
}

fn resolve(provider: Provider, env: &Env, id: &str) -> Result<PathBuf> {
    let (label, relative) = id.split_once('/').context("Unknown session")?;
    let relative = Path::new(relative);
    if relative
        .components()
        .any(|c| !matches!(c, Component::Normal(_)))
    {
        bail!("Unknown session");
    }
    let (_, root) = roots(provider, env)
        .into_iter()
        .find(|(l, _)| *l == label)
        .context("Unknown session")?;
    let root = fs::canonicalize(root)?;
    let path = fs::canonicalize(root.join(relative))?;
    if !path.starts_with(&root) {
        bail!("Unknown session");
    }
    Ok(path)
}

fn json_lines(path: &Path, limit: usize) -> impl Iterator<Item = Value> {
    File::open(path)
        .ok()
        .into_iter()
        .flat_map(move |file| BufReader::new(file).lines().map_while(Result::ok).take(limit))
        .filter_map(|line| serde_json::from_str(&line).ok())
}

fn parse_lines(path: &Path, limit: usize) -> Vec<Message> {
    json_lines(path, limit)
        .filter_map(|v| message_of(&v))
        .collect()
}

/// Understands the Codex, Claude Code and Antigravity transcript line formats.
fn message_of(line: &Value) -> Option<Message> {
    let flag = |k| line.get(k).and_then(Value::as_bool).unwrap_or(false);
    if flag("isMeta") || flag("isSidechain") {
        return None;
    }
    let kind = line.get("type").and_then(Value::as_str).unwrap_or("");
    let (role, content) = match kind {
        "response_item" | "message" => {
            let item = line.get("payload").unwrap_or(line);
            if item.get("type").and_then(Value::as_str) != Some("message") {
                return None;
            }
            (item.get("role")?.as_str()?, item.get("content")?)
        }
        "user" | "assistant" => (kind, line.pointer("/message/content")?),
        "USER_INPUT" => ("user", line.get("content")?),
        "PLANNER_RESPONSE" => ("assistant", line.get("content")?),
        _ => return None,
    };
    let role = match role {
        "user" => "user",
        "assistant" => "assistant",
        _ => return None,
    };
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    let mut text = text.trim();
    text = text
        .strip_prefix("<USER_REQUEST>")
        .map(|t| t.split("</USER_REQUEST>").next().unwrap_or(t).trim())
        .unwrap_or(text);
    // Context the tools inject themselves is not part of the conversation.
    let injected = [
        "<environment_context",
        "<user_instructions",
        "<command-",
        "<local-command",
        "<system-reminder",
        "# AGENTS.md",
    ];
    if text.is_empty() || (role == "user" && injected.iter().any(|p| text.starts_with(p))) {
        return None;
    }
    Some(Message {
        role,
        text: text.to_string(),
    })
}

/// The newest `MAX_MESSAGES` messages of a session.
pub fn read(provider: Provider, env: &Env, id: &str) -> Result<Vec<Message>> {
    let path = resolve(provider, env, id)?;
    let mut messages = Vec::new();
    if path.is_dir() {
        let (transcript, notes) = brain_files(&path);
        if let Some(transcript) = transcript {
            messages = parse_lines(&transcript, usize::MAX);
        }
        for note in notes {
            // A symlinked note must not expose files outside the session.
            if !fs::canonicalize(&note).is_ok_and(|p| p.starts_with(&path)) {
                continue;
            }
            let name = note.file_name().and_then(|n| n.to_str()).unwrap_or("note");
            if let Ok(text) = fs::read_to_string(&note) {
                messages.push(Message {
                    role: "document",
                    text: format!("{name}\n\n{text}"),
                });
            }
        }
    } else {
        messages = parse_lines(&path, usize::MAX);
    }
    let skip = messages.len().saturating_sub(MAX_MESSAGES);
    Ok(messages.split_off(skip))
}

pub fn to_markdown(title: &str, messages: &[Message]) -> String {
    let mut out = format!("# {title}\n\n> Conversation context exported by FreeAIWorkspace.\n");
    for message in messages {
        let who = match message.role {
            "user" => "User",
            "assistant" => "Assistant",
            _ => "Document",
        };
        out.push_str(&format!("\n## {who}\n\n{}\n", message.text));
    }
    out
}

pub fn instructions_path(provider: Provider, env: &Env) -> PathBuf {
    match provider {
        Provider::Codex => env.codex_dir.join("AGENTS.md"),
        Provider::Claude => env.claude_dir.join("CLAUDE.md"),
        Provider::Antigravity => env.home.join(".gemini").join("GEMINI.md"),
    }
}

pub fn read_instructions(provider: Provider, env: &Env) -> Result<String> {
    match fs::read_to_string(instructions_path(provider, env)) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error.into()),
    }
}

pub fn write_instructions(provider: Provider, env: &Env, text: &str) -> Result<()> {
    write_private(&instructions_path(provider, env), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::super::Os;
    use super::*;
    use serde_json::json;

    #[test]
    fn lists_reads_and_confines_sessions() {
        let root = std::env::temp_dir().join(format!("faw-ctx-{}", uuid::Uuid::new_v4()));
        let env = Env {
            home: root.clone(),
            app_data: root.join("appdata"),
            claude_dir: root.join(".claude"),
            claude_dir_overridden: false,
            codex_dir: root.join(".codex"),
            os: Os::Linux,
            user: "t".into(),
        };
        let claude = env.claude_dir.join("projects/-work-app");
        fs::create_dir_all(&claude).unwrap();
        fs::write(
            claude.join("abc-123.jsonl"),
            format!(
                "{}\n{}\nnot json\n",
                json!({"type":"user","cwd":"/work/app","message":{"content":"Fix the login bug"}}),
                json!({"type":"assistant","message":{"content":[{"type":"text","text":"Done"},{"type":"tool_use"}]}}),
            ),
        )
        .unwrap();
        let codex = env.codex_dir.join("sessions/2026/12/01");
        fs::create_dir_all(&codex).unwrap();
        fs::write(
            codex.join("rollout-x.jsonl"),
            format!(
                "{}\n{}\n{}\n",
                json!({"type":"session_meta","payload":{"id":"s-1","cwd":"/w"}}),
                json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x"}]}}),
                json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Add tests"}]}}),
            ),
        )
        .unwrap();

        let sessions = list(Provider::Claude, &env).unwrap();
        assert_eq!(sessions[0].title, "Fix the login bug");
        assert_eq!(sessions[0].resume_command.as_deref(), Some("claude --resume abc-123"));
        let messages = read(Provider::Claude, &env, &sessions[0].id).unwrap();
        assert_eq!(messages.len(), 2);
        assert!(to_markdown("t", &messages).contains("## Assistant\n\nDone"));

        let sessions = list(Provider::Codex, &env).unwrap();
        assert_eq!(sessions[0].title, "Add tests");
        assert_eq!(sessions[0].resume_command.as_deref(), Some("codex resume s-1"));

        assert!(read(Provider::Claude, &env, "projects/../../secret").is_err());
        assert!(read(Provider::Claude, &env, "projects//etc/passwd").is_err());

        write_instructions(Provider::Claude, &env, "Be brief").unwrap();
        assert_eq!(read_instructions(Provider::Claude, &env).unwrap(), "Be brief");
        fs::remove_dir_all(root).unwrap();
    }
}
