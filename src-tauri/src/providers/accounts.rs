//! Saved profiles: capture, switch, sign out, rename, delete.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine as _,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{
    secrets::SecretStore,
    sources::{self, Source},
    Env, Provider,
};

/// Source id -> saved value.
pub type Snapshot = BTreeMap<String, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub provider: Provider,
    pub name: String,
    pub email: Option<String>,
    pub plan: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub snapshot: Snapshot,
}

#[derive(Debug, Serialize, Deserialize)]
struct ProfileStore {
    version: u32,
    profiles: Vec<Profile>,
}

/// Highest `profiles.json` schema this build understands.
const STORE_VERSION: u32 = 1;

/// Profile data without any credential.
#[derive(Debug, Clone, Serialize)]
pub struct ProfileInfo {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub plan: Option<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub is_active: bool,
    /// Which clients this profile can restore: "cli" and/or "ide".
    pub clients: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub profiles: Vec<ProfileInfo>,
    pub signed_in: bool,
    /// The current login already matches a saved profile.
    pub saved: bool,
    pub email: Option<String>,
}

pub struct Manager<'a> {
    pub env: &'a Env,
    pub store: &'a dyn SecretStore,
    pub file: PathBuf,
}

fn client_of(source_id: &str) -> &'static str {
    if source_id.starts_with("ide") {
        "ide"
    } else {
        "cli"
    }
}

impl Manager<'_> {
    fn load(&self) -> Result<ProfileStore> {
        match fs::read_to_string(&self.file) {
            Ok(text) => {
                let store: ProfileStore =
                    serde_json::from_str(&text).context("profiles.json is damaged")?;
                if store.version > STORE_VERSION {
                    bail!("These profiles were saved by a newer version. Please update the app.");
                }
                Ok(store)
            }
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(ProfileStore {
                version: STORE_VERSION,
                profiles: Vec::new(),
            }),
            Err(error) => Err(error.into()),
        }
    }

    fn save(&self, store: &ProfileStore) -> Result<()> {
        sources::write_private(&self.file, &serde_json::to_vec_pretty(store)?)
    }

    fn live(&self, list: &[Source]) -> Result<Snapshot> {
        let mut snapshot = Snapshot::new();
        for source in list {
            if let Some(value) = sources::read(source, self.store)? {
                snapshot.insert(source.id.to_string(), value);
            }
        }
        // Drop groups that hold metadata only (signed out).
        let signed_in: Vec<&str> = list
            .iter()
            .filter(|s| s.holds_token && snapshot.contains_key(s.id))
            .map(|s| s.group)
            .collect();
        snapshot.retain(|id, _| list.iter().any(|s| s.id == id && signed_in.contains(&s.group)));
        Ok(snapshot)
    }

    pub fn overview(&self, provider: Provider) -> Result<Overview> {
        let list = sources::sources(provider, self.env);
        let live = self.live(&list)?;
        let marks = fingerprints(provider, &list, &live);
        let mut saved_groups = Vec::new();
        let profiles = self
            .load()?
            .profiles
            .into_iter()
            .filter(|p| p.provider == provider)
            .map(|p| {
                let own = fingerprints(provider, &list, &p.snapshot);
                let matching: Vec<_> = marks
                    .iter()
                    .filter(|(group, mark)| own.get(*group) == Some(mark))
                    .map(|(group, _)| group.clone())
                    .collect();
                let is_active = !matching.is_empty();
                saved_groups.extend(matching);
                let mut clients: Vec<&'static str> =
                    p.snapshot.keys().map(|id| client_of(id)).collect();
                clients.sort_unstable();
                clients.dedup();
                ProfileInfo {
                    id: p.id,
                    name: p.name,
                    email: p.email,
                    plan: p.plan,
                    created_at: p.created_at,
                    last_used_at: p.last_used_at,
                    is_active,
                    clients,
                }
            })
            .collect();
        Ok(Overview {
            profiles,
            signed_in: !live.is_empty(),
            saved: !marks.is_empty() && marks.keys().all(|g| saved_groups.contains(g)),
            email: describe(provider, &live).0,
        })
    }

    /// Save the login that is currently on this machine.
    pub fn capture(&self, provider: Provider, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            bail!("Enter a name for this account");
        }
        let list = sources::sources(provider, self.env);
        let live = self.live(&list)?;
        if live.is_empty() {
            bail!("No signed-in account was found. Sign in with the tool first, then save it.");
        }
        let mut store = self.load()?;
        if store
            .profiles
            .iter()
            .any(|p| p.provider == provider && p.name == name)
        {
            bail!("An account named '{name}' already exists");
        }
        store.profiles.push(new_profile(provider, name, live));
        self.save(&store)
    }

    /// Before the live login is replaced, keep the matching profiles current
    /// (tokens are refreshed by the tools) and save any unknown login.
    fn preserve(&self, provider: Provider, list: &[Source], store: &mut ProfileStore) -> Result<()> {
        let live = self.live(list)?;
        let marks = fingerprints(provider, list, &live);
        let group_of = |id: &str| list.iter().find(|s| s.id == id).map(|s| s.group);
        let mut unknown = Snapshot::new();
        for (group, mark) in &marks {
            let values = live
                .iter()
                .filter(|(id, _)| group_of(id) == Some(group.as_str()));
            let mut found = false;
            for profile in store.profiles.iter_mut().filter(|p| p.provider == provider) {
                if fingerprints(provider, list, &profile.snapshot).get(group) == Some(mark) {
                    profile
                        .snapshot
                        .retain(|id, _| group_of(id) != Some(group.as_str()));
                    profile
                        .snapshot
                        .extend(values.clone().map(|(k, v)| (k.clone(), v.clone())));
                    found = true;
                }
            }
            if !found {
                unknown.extend(values.map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        if !unknown.is_empty() {
            let stamp = chrono::Local::now().format("%Y-%m-%d %H.%M.%S");
            let name = format!("Auto-saved {stamp}");
            store.profiles.push(new_profile(provider, &name, unknown));
        }
        Ok(())
    }

    /// Write `target` to the groups it covers; restore everything on failure.
    fn apply(&self, list: &[Source], target: &Snapshot, groups: &[&str]) -> Result<()> {
        let selected: Vec<&Source> = list.iter().filter(|s| groups.contains(&s.group)).collect();
        let mut before = Vec::new();
        for source in &selected {
            before.push(sources::read(source, self.store)?);
        }
        for (index, source) in selected.iter().enumerate() {
            let value = target.get(source.id).map(String::as_str);
            if let Err(error) = sources::write(source, value, self.store) {
                for (source, old) in selected.iter().zip(&before).take(index + 1) {
                    let _ = sources::write(source, old.as_deref(), self.store);
                }
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn switch(&self, provider: Provider, id: &str) -> Result<()> {
        let list = sources::sources(provider, self.env);
        let mut store = self.load()?;
        self.preserve(provider, &list, &mut store)?;
        // Persist before touching the live login so nothing can be lost.
        self.save(&store)?;
        let profile = store
            .profiles
            .iter_mut()
            .find(|p| p.provider == provider && p.id == id)
            .context("Account not found")?;
        let groups: Vec<&str> = list
            .iter()
            .filter(|s| profile.snapshot.contains_key(s.id))
            .map(|s| s.group)
            .collect();
        self.apply(&list, &profile.snapshot, &groups)?;
        profile.last_used_at = Some(Utc::now());
        self.save(&store)
    }

    /// Clear the local login without revoking it, ready for another sign-in.
    pub fn sign_out(&self, provider: Provider) -> Result<()> {
        let list = sources::sources(provider, self.env);
        let mut store = self.load()?;
        self.preserve(provider, &list, &mut store)?;
        self.save(&store)?;
        let live = self.live(&list)?;
        let groups: Vec<&str> = list
            .iter()
            .filter(|s| live.contains_key(s.id))
            .map(|s| s.group)
            .collect();
        self.apply(&list, &Snapshot::new(), &groups)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            bail!("Enter a name for this account");
        }
        let mut store = self.load()?;
        let provider = store
            .profiles
            .iter()
            .find(|p| p.id == id)
            .context("Account not found")?
            .provider;
        if store
            .profiles
            .iter()
            .any(|p| p.provider == provider && p.id != id && p.name == name)
        {
            bail!("An account named '{name}' already exists");
        }
        for profile in store.profiles.iter_mut().filter(|p| p.id == id) {
            profile.name = name.to_string();
        }
        self.save(&store)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let mut store = self.load()?;
        store.profiles.retain(|p| p.id != id);
        self.save(&store)
    }
}

fn new_profile(provider: Provider, name: &str, snapshot: Snapshot) -> Profile {
    let (email, plan) = describe(provider, &snapshot);
    Profile {
        id: uuid::Uuid::new_v4().to_string(),
        provider,
        name: name.to_string(),
        email,
        plan,
        created_at: Utc::now(),
        last_used_at: None,
        snapshot,
    }
}

fn json(snapshot: &Snapshot, id: &str) -> Option<Value> {
    serde_json::from_str(snapshot.get(id)?).ok()
}

/// Email and plan, where the tool records them locally.
fn describe(provider: Provider, snapshot: &Snapshot) -> (Option<String>, Option<String>) {
    if provider != Provider::Claude {
        return (None, None);
    }
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(String::from);
    let email = json(snapshot, "claude.account")
        .and_then(|v| text(v.pointer("/oauthAccount/emailAddress")));
    let plan = ["claude.keychain", "claude.credentials"]
        .iter()
        .find_map(|id| {
            json(snapshot, id).and_then(|v| text(v.pointer("/claudeAiOauth/subscriptionType")))
        });
    (email, plan)
}

/// One stable identifier per signed-in group, so the same account is recognised
/// after its access token has been refreshed.
fn fingerprints(
    provider: Provider,
    list: &[Source],
    snapshot: &Snapshot,
) -> BTreeMap<String, String> {
    let mut marks = BTreeMap::new();
    for source in list.iter().filter(|s| s.holds_token) {
        let Some(value) = snapshot.get(source.id) else {
            continue;
        };
        let mark = match provider {
            Provider::Claude => json(snapshot, "claude.account")
                .and_then(|v| {
                    let account = v.pointer("/oauthAccount/accountUuid")?.as_str()?.to_string();
                    let org = v
                        .pointer("/oauthAccount/organizationUuid")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    Some(format!("{account}/{org}"))
                })
                .or_else(|| {
                    serde_json::from_str::<Value>(value)
                        .ok()?
                        .pointer("/claudeAiOauth/refreshToken")?
                        .as_str()
                        .map(String::from)
                }),
            _ => google_refresh_token(value.as_bytes(), 0),
        }
        .unwrap_or_else(|| value.clone());
        marks.entry(source.group.to_string()).or_insert(mark);
    }
    marks
}

/// Google refresh tokens start with `1//`. They may sit inside JSON, or inside
/// base64 wrapped protobuf, so base64 runs are unpacked a few levels deep.
fn google_refresh_token(bytes: &[u8], depth: u8) -> Option<String> {
    let is_token = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    if let Some(start) = bytes.windows(3).position(|w| w == b"1//") {
        let tail: Vec<u8> = bytes[start + 3..]
            .iter()
            .copied()
            .take_while(|b| is_token(*b))
            .collect();
        if tail.len() >= 20 {
            return Some(format!("1//{}", String::from_utf8_lossy(&tail)));
        }
    }
    if depth >= 4 {
        return None;
    }
    bytes
        .split(|b| !(is_token(*b) || *b == b'+' || *b == b'/' || *b == b'='))
        .filter(|run| run.len() >= 24)
        .find_map(|run| {
            let trimmed: Vec<u8> = run.iter().copied().filter(|b| *b != b'=').collect();
            let standard = base64::engine::general_purpose::STANDARD_NO_PAD;
            let decoded = standard
                .decode(&trimmed)
                .or_else(|_| URL_SAFE_NO_PAD.decode(&trimmed))
                .or_else(|_| STANDARD.decode(run))
                .ok()?;
            google_refresh_token(&decoded, depth + 1)
        })
}

#[cfg(test)]
mod tests {
    use super::super::{secrets::testing::MemoryStore, Os};
    use super::*;
    use serde_json::json;

    struct Fixture {
        root: PathBuf,
        env: Env,
        store: MemoryStore,
    }

    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("faw-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            let env = Env {
                home: root.clone(),
                app_data: root.join("appdata"),
                claude_dir: root.join(".claude"),
                claude_dir_overridden: false,
                codex_dir: root.join(".codex"),
                os: Os::Linux,
                user: "tester".into(),
            };
            Self {
                root,
                env,
                store: MemoryStore::default(),
            }
        }
        fn manager(&self) -> Manager<'_> {
            Manager {
                env: &self.env,
                store: &self.store,
                file: self.root.join("profiles.json"),
            }
        }
        fn login_claude(&self, user: &str, token: &str) {
            sources::write_private(
                &self.env.claude_dir.join(".credentials.json"),
                json!({"claudeAiOauth": {"refreshToken": token, "subscriptionType": "pro"},
                       "mcpOAuth": {"keep": true}})
                .to_string()
                .as_bytes(),
            )
            .unwrap();
            sources::write_private(
                &self.root.join(".claude.json"),
                json!({"theme": "dark", "oauthAccount":
                       {"accountUuid": user, "emailAddress": format!("{user}@example.com")}})
                .to_string()
                .as_bytes(),
            )
            .unwrap();
        }
        fn read(&self, path: &str) -> Value {
            serde_json::from_str(&fs::read_to_string(self.root.join(path)).unwrap()).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn switching_claude_restores_login_and_keeps_other_settings() {
        let f = Fixture::new();
        let m = f.manager();
        f.login_claude("alice", "a1");
        m.capture(Provider::Claude, "Alice").unwrap();
        m.sign_out(Provider::Claude).unwrap();
        assert!(!m.overview(Provider::Claude).unwrap().signed_in);
        assert_eq!(f.read(".claude.json")["theme"], "dark");
        assert_eq!(f.read(".claude/.credentials.json")["mcpOAuth"]["keep"], true);

        f.login_claude("bob", "b1");
        m.capture(Provider::Claude, "Bob").unwrap();
        // Claude Code rotates the refresh token while Bob is in use.
        f.login_claude("bob", "b2");

        let alice = m.overview(Provider::Claude).unwrap().profiles[0].id.clone();
        let bob = m.overview(Provider::Claude).unwrap().profiles[1].id.clone();
        m.switch(Provider::Claude, &alice).unwrap();
        assert_eq!(
            f.read(".claude/.credentials.json")["claudeAiOauth"]["refreshToken"],
            "a1"
        );
        let view = m.overview(Provider::Claude).unwrap();
        assert!(view.profiles[0].is_active && !view.profiles[1].is_active);
        assert_eq!(view.profiles.len(), 2);

        m.switch(Provider::Claude, &bob).unwrap();
        assert_eq!(
            f.read(".claude/.credentials.json")["claudeAiOauth"]["refreshToken"],
            "b2",
            "the rotated token must have been kept"
        );
    }

    #[test]
    fn unknown_login_is_saved_before_it_is_replaced() {
        let f = Fixture::new();
        let m = f.manager();
        f.login_claude("alice", "a1");
        m.capture(Provider::Claude, "Alice").unwrap();
        let alice = m.overview(Provider::Claude).unwrap().profiles[0].id.clone();
        f.login_claude("carol", "c1");
        assert!(!m.overview(Provider::Claude).unwrap().saved);

        m.switch(Provider::Claude, &alice).unwrap();

        let view = m.overview(Provider::Claude).unwrap();
        assert_eq!(view.profiles.len(), 2);
        assert_eq!(view.profiles[1].email.as_deref(), Some("carol@example.com"));
    }

    #[test]
    fn antigravity_keyring_and_ide_database_round_trip() {
        let f = Fixture::new();
        let m = f.manager();
        let db_path = f
            .env
            .app_data
            .join("Antigravity/User/globalStorage/state.vscdb");
        fs::create_dir_all(db_path.parent().unwrap()).unwrap();
        let db = rusqlite::Connection::open(&db_path).unwrap();
        db.execute_batch("CREATE TABLE ItemTable (key TEXT UNIQUE, value BLOB);
                          INSERT INTO ItemTable VALUES ('unrelated', 'stay');")
            .unwrap();
        let login = |who: &str| {
            let token = format!("1//{who}{}", "x".repeat(30));
            f.store
                .set("gemini", "antigravity", &json!({"refresh_token": token}).to_string())
                .unwrap();
            db.execute(
                "INSERT OR REPLACE INTO ItemTable VALUES ('antigravityUnifiedStateSync.oauthToken', ?1)",
                [STANDARD.encode(token)],
            )
            .unwrap();
        };
        let ide_value = || -> String {
            db.query_row(
                "SELECT value FROM ItemTable WHERE key = 'antigravityUnifiedStateSync.oauthToken'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };

        login("first");
        m.capture(Provider::Antigravity, "First").unwrap();
        let first_value = ide_value();
        m.sign_out(Provider::Antigravity).unwrap();
        assert_eq!(f.store.get("gemini", "antigravity").unwrap(), None);
        login("second");
        m.capture(Provider::Antigravity, "Second").unwrap();

        let view = m.overview(Provider::Antigravity).unwrap();
        assert_eq!(view.profiles[0].clients, vec!["cli", "ide"]);
        m.switch(Provider::Antigravity, &view.profiles[0].id).unwrap();

        assert_eq!(ide_value(), first_value);
        assert!(f.store.get("gemini", "antigravity").unwrap().unwrap().contains("first"));
        let kept: String = db
            .query_row("SELECT value FROM ItemTable WHERE key='unrelated'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(kept, "stay");
        assert_eq!(m.overview(Provider::Antigravity).unwrap().profiles.len(), 2);
    }

    #[test]
    fn capture_requires_a_login_and_newer_stores_are_refused() {
        let f = Fixture::new();
        let m = f.manager();
        assert!(m.capture(Provider::Claude, "none").is_err());
        fs::write(&m.file, r#"{"version":99,"profiles":[]}"#).unwrap();
        assert!(m.overview(Provider::Claude).is_err());
    }
}
