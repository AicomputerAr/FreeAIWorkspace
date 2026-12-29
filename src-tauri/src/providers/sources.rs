//! The individual places a tool keeps its login, and how to read/write each.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rusqlite::{types::Value as SqlValue, Connection, OptionalExtension};
use serde_json::{Map, Value};

use super::{secrets::SecretStore, Env, Os, Provider};

/// IDE state rows that together make up an Antigravity login.
const IDE_KEYS: &[&str] = &[
    "antigravityUnifiedStateSync.oauthToken",
    "antigravityUnifiedStateSync.userStatus",
    "antigravityAuthStatus",
];

#[derive(Debug, Clone)]
pub enum Location {
    File(PathBuf),
    Keyring { service: String, account: String },
    /// VS Code style `state.vscdb` SQLite database.
    StateDb(PathBuf),
}

#[derive(Debug, Clone)]
pub struct Source {
    pub id: &'static str,
    /// Sources in one group describe the same signed-in client.
    pub group: &'static str,
    pub location: Location,
    /// Swap only these keys of a JSON document and keep everything else.
    pub json_keys: &'static [&'static str],
    /// Whether a value here means "signed in".
    pub holds_token: bool,
}

pub fn sources(provider: Provider, env: &Env) -> Vec<Source> {
    let file = |id, group, path: PathBuf, json_keys, holds_token| Source {
        id,
        group,
        location: Location::File(path),
        json_keys,
        holds_token,
    };
    let mut list = Vec::new();
    match provider {
        // Codex keeps using the original account module.
        Provider::Codex => {}
        Provider::Claude => {
            const OAUTH: &[&str] = &["claudeAiOauth"];
            if env.os == Os::MacOs && !env.claude_dir_overridden {
                list.push(Source {
                    id: "claude.keychain",
                    group: "cli",
                    location: Location::Keyring {
                        service: "Claude Code-credentials".into(),
                        account: env.user.clone(),
                    },
                    json_keys: OAUTH,
                    holds_token: true,
                });
            }
            list.push(file(
                "claude.credentials",
                "cli",
                env.claude_dir.join(".credentials.json"),
                OAUTH,
                true,
            ));
            let account_file = if env.claude_dir_overridden {
                env.claude_dir.join(".claude.json")
            } else {
                env.home.join(".claude.json")
            };
            list.push(file(
                "claude.account",
                "cli",
                account_file,
                &["oauthAccount"],
                false,
            ));
        }
        Provider::Antigravity => {
            list.push(Source {
                id: "agy.keyring",
                group: "cli",
                location: Location::Keyring {
                    service: "gemini".into(),
                    account: "antigravity".into(),
                },
                json_keys: &[],
                holds_token: true,
            });
            let cli = env.home.join(".gemini").join("antigravity-cli");
            for (id, name) in [
                ("agy.token", "antigravity-oauth-token"),
                ("agy.unified", "antigravity-oauth-token-unified"),
            ] {
                list.push(file(id, "cli", cli.join(name), &[], true));
            }
            for (id, folder) in [("ide.db", "Antigravity"), ("ide2.db", "Antigravity IDE")] {
                let path = env
                    .app_data
                    .join(folder)
                    .join("User")
                    .join("globalStorage")
                    .join("state.vscdb");
                list.push(Source {
                    id,
                    group: id,
                    location: Location::StateDb(path),
                    json_keys: IDE_KEYS,
                    holds_token: true,
                });
            }
        }
    }
    list
}

pub fn read(source: &Source, store: &dyn SecretStore) -> Result<Option<String>> {
    match &source.location {
        Location::File(path) => match fs::read_to_string(path) {
            Ok(text) => pick(text, source.json_keys)
                .with_context(|| format!("Could not parse {}", path.display())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error).with_context(|| format!("Could not read {}", path.display())),
        },
        Location::Keyring { service, account } => match store.get(service, account)? {
            Some(text) => pick(text, source.json_keys),
            None => Ok(None),
        },
        Location::StateDb(path) => read_db(path, source.json_keys),
    }
}

/// `None` removes the login from this location.
pub fn write(source: &Source, value: Option<&str>, store: &dyn SecretStore) -> Result<()> {
    match &source.location {
        Location::File(path) => {
            let current = match fs::read_to_string(path) {
                Ok(text) => Some(text),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            };
            match merge(current.as_deref(), value, source.json_keys)? {
                Merged::Keep => Ok(()),
                Merged::Write(text) => write_private(path, text.as_bytes()),
                Merged::Remove => match fs::remove_file(path) {
                    Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
                    _ => Ok(()),
                },
            }
        }
        Location::Keyring { service, account } => {
            let current = store.get(service, account)?;
            match merge(current.as_deref(), value, source.json_keys)? {
                Merged::Keep => Ok(()),
                Merged::Write(text) => store.set(service, account, &text),
                Merged::Remove => store.delete(service, account),
            }
        }
        Location::StateDb(path) => write_db(path, value, source.json_keys),
    }
}

fn pick(text: String, keys: &[&str]) -> Result<Option<String>> {
    if keys.is_empty() {
        return Ok((!text.trim().is_empty()).then_some(text));
    }
    let document: Value = serde_json::from_str(&text)?;
    let picked: Map<String, Value> = keys
        .iter()
        .filter_map(|key| {
            document
                .get(*key)
                .filter(|v| !v.is_null())
                .map(|v| (key.to_string(), v.clone()))
        })
        .collect();
    Ok((!picked.is_empty()).then(|| Value::Object(picked).to_string()))
}

enum Merged {
    Keep,
    Write(String),
    Remove,
}

fn merge(current: Option<&str>, value: Option<&str>, keys: &[&str]) -> Result<Merged> {
    if keys.is_empty() {
        return Ok(match (current, value) {
            (_, Some(value)) => Merged::Write(value.to_string()),
            (Some(_), None) => Merged::Remove,
            (None, None) => Merged::Keep,
        });
    }
    if current.is_none() && value.is_none() {
        return Ok(Merged::Keep);
    }
    let mut document: Map<String, Value> = match current {
        Some(text) if !text.trim().is_empty() => serde_json::from_str(text)
            .context("Existing file is not a JSON object; it was left untouched")?,
        _ => Map::new(),
    };
    for key in keys {
        document.remove(*key);
    }
    if let Some(value) = value {
        let incoming: Map<String, Value> = serde_json::from_str(value)?;
        document.extend(incoming);
    }
    Ok(if document.is_empty() {
        Merged::Remove
    } else {
        Merged::Write(serde_json::to_string(&document)?)
    })
}

/// Atomic replace with owner-only permissions. Symlinks are followed.
pub fn write_private(path: &Path, contents: &[u8]) -> Result<()> {
    use std::io::Write;

    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let parent = path.parent().context("Path has no parent folder")?;
    fs::create_dir_all(parent)?;
    let mut temp = path.clone().into_os_string();
    temp.push(format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let temp = PathBuf::from(temp);

    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = options
        .open(&temp)
        .and_then(|mut file| {
            file.write_all(contents)?;
            file.sync_all()
        })
        .and_then(|_| fs::rename(&temp, &path));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.with_context(|| format!("Could not write {}", path.display()))
}

fn open_db(path: &Path) -> Result<Connection> {
    let db = Connection::open(path).with_context(|| format!("Could not open {}", path.display()))?;
    db.busy_timeout(std::time::Duration::from_secs(3))?;
    Ok(db)
}

// Each row is saved as {"text": ...} or {"blob": base64} to keep its SQL type.
fn read_db(path: &Path, keys: &[&str]) -> Result<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    let db = open_db(path)?;
    let mut rows = Map::new();
    for key in keys {
        let value: Option<SqlValue> = db
            .query_row("SELECT value FROM ItemTable WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        let encoded = match value {
            Some(SqlValue::Text(text)) => serde_json::json!({ "text": text }),
            Some(SqlValue::Blob(bytes)) => serde_json::json!({ "blob": STANDARD.encode(bytes) }),
            _ => continue,
        };
        rows.insert(key.to_string(), encoded);
    }
    Ok((!rows.is_empty()).then(|| Value::Object(rows).to_string()))
}

fn write_db(path: &Path, value: Option<&str>, keys: &[&str]) -> Result<()> {
    if !path.is_file() {
        if value.is_some() {
            bail!("Antigravity IDE data was not found. Open the IDE once, close it, and retry.");
        }
        return Ok(());
    }
    let rows: Map<String, Value> = match value {
        Some(value) => serde_json::from_str(value)?,
        None => Map::new(),
    };
    let mut db = open_db(path)?;
    let transaction = db.transaction()?;
    for key in keys {
        transaction.execute("DELETE FROM ItemTable WHERE key = ?1", [key])?;
        let Some(row) = rows.get(*key) else { continue };
        let sql = if let Some(text) = row.get("text").and_then(Value::as_str) {
            SqlValue::Text(text.to_string())
        } else if let Some(blob) = row.get("blob").and_then(Value::as_str) {
            SqlValue::Blob(STANDARD.decode(blob)?)
        } else {
            bail!("Saved profile is damaged");
        };
        transaction.execute(
            "INSERT INTO ItemTable (key, value) VALUES (?1, ?2)",
            rusqlite::params![key, sql],
        )?;
    }
    transaction.commit()?;
    Ok(())
}
