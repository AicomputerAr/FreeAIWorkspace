//! Native multi-provider account bridge.
//! Claude Code uses documented CLAUDE_CONFIG_DIR isolation. Antigravity uses
//! its official shared local auth surface; we never read or modify its keyring.
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}, process::Command};
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderProfile {
    pub id: String,
    pub provider: String,
    pub name: String,
    pub config_dir: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub provider: String,
    pub installed: bool,
    pub authenticated: Option<bool>,
    pub account_label: Option<String>,
    pub active_profile_id: Option<String>,
    pub message: String,
    pub profiles: Vec<ProviderProfile>,
}

fn app_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}
fn registry_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app_root(app)?.join("provider-accounts.json"))
}
fn claude_profiles_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app_root(app)?.join("providers").join("claude-code").join("profiles"))
}
fn read_profiles(app: &tauri::AppHandle) -> Result<Vec<ProviderProfile>, String> {
    let path = registry_path(app)?;
    if !path.exists() { return Ok(Vec::new()); }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Invalid provider registry: {e}"))
}
fn write_profiles(app: &tauri::AppHandle, profiles: &[ProviderProfile]) -> Result<(), String> {
    let path = registry_path(app)?;
    if let Some(parent) = path.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, serde_json::to_vec_pretty(profiles).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    fs::rename(temp, path).map_err(|e| e.to_string())
}
fn find_executable(candidates: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&path_var) {
        for name in candidates {
            let candidate = directory.join(name);
            if candidate.is_file() { return Some(candidate); }
            #[cfg(windows)] {
                for ext in ["exe", "cmd", "bat"] {
                    let candidate = directory.join(format!("{name}.{ext}"));
                    if candidate.is_file() { return Some(candidate); }
                }
            }
        }
    }
    None
}
fn profile_dir(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    if id == "__default__" {
        return Ok(std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from)
            .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".claude")));
    }
    let profiles = read_profiles(app)?;
    let p = profiles.iter().find(|p| p.id == id && p.provider == "claude-code")
        .ok_or_else(|| "Claude Code profile not found".to_string())?;
    Ok(PathBuf::from(&p.config_dir))
}
fn run_claude_status(exe: &Path, config_dir: &Path) -> (Option<bool>, Option<String>, String) {
    let output = Command::new(exe).args(["auth", "status"])
        .env("CLAUDE_CONFIG_DIR", config_dir).output();
    match output {
        Ok(out) => {
            let raw = String::from_utf8_lossy(&out.stdout);
            let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap_or(serde_json::Value::Null);
            let authenticated = parsed.get("loggedIn").and_then(|v| v.as_bool())
                .or_else(|| parsed.get("isLoggedIn").and_then(|v| v.as_bool()))
                .or_else(|| parsed.get("authMethod").and_then(|v| v.as_str()).map(|s| s != "none"));
            let email = find_json_string(&parsed, &["email", "emailAddress", "accountEmail"]);
            let msg = if out.status.success() { "Claude Code status checked.".to_string() }
                else { "Claude Code is installed, but this profile is not authenticated.".to_string() };
            (authenticated.or(Some(out.status.success())), email, msg)
        }
        Err(e) => (None, None, format!("Could not run Claude Code auth status: {e}"))
    }
}
fn find_json_string(value: &serde_json::Value, keys: &[&str]) -> Option<String> {
    match value {
        serde_json::Value::Object(map) => {
            for key in keys {
                if let Some(s) = map.get(*key).and_then(|v| v.as_str()) { return Some(s.to_string()); }
            }
            map.values().find_map(|v| find_json_string(v, keys))
        }
        serde_json::Value::Array(items) => items.iter().find_map(|v| find_json_string(v, keys)),
        _ => None
    }
}
fn launch_in_terminal(command: &str, envs: &[(&str, &str)]) -> Result<(), String> {
    #[cfg(target_os = "windows")] {
        let mut assignments = String::new();
        for (k,v) in envs { assignments.push_str(&format!("$env:{k}='{}'; ", v.replace('\'', "''"))); }
        let script = format!("{assignments}{command}; Write-Host 'Close this window when finished.'; Read-Host");
        Command::new("cmd").args(["/C", "start", "powershell", "-NoExit", "-Command", &script])
            .spawn().map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(target_os = "macos")] {
        let mut script = String::new();
        for (k,v) in envs { script.push_str(&format!("export {k}='{}'; ", v.replace('\'', "'\\''"))); }
        script.push_str(command);
        let osa = format!("tell application \"Terminal\" to do script \"{}\"", script.replace('\\', "\\\\").replace('"', "\\\""));
        Command::new("osascript").args(["-e", &osa]).spawn().map_err(|e| e.to_string())?;
        return Ok(());
    }
    #[cfg(all(unix, not(target_os = "macos")))] {
        let mut script = String::new();
        for (k,v) in envs { script.push_str(&format!("export {k}='{}'; ", v.replace('\'', "'\\''"))); }
        script.push_str(command);
        let terminals = ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal"];
        for terminal in terminals {
            if let Ok(mut child) = Command::new(terminal).args(["-e", "sh", "-lc", &script]).spawn() {
                let _ = child; return Ok(());
            }
        }
        return Err("No supported terminal emulator found. Run the command from your terminal.".into());
    }
}
fn quote_path(path: &Path) -> String {
    let s = path.to_string_lossy();
    format!("\"{}\"", s.replace('"', "\\\""))
}

fn launch_antigravity_app_or_cli() -> Result<String, String> {
    if let Some(exe) = find_executable(&["antigravity-app", "antigravity"]) {
        Command::new(exe).spawn().map_err(|e| format!("Could not launch Antigravity: {e}"))?;
        return Ok("Antigravity opened. Complete Google sign-in in its official authentication window.".into());
    }
    if let Some(exe) = find_executable(&["agy"]) {
        launch_in_terminal(&quote_path(&exe), &[])?;
        return Ok("Antigravity CLI opened in a terminal. Complete its official sign-in flow there.".into());
    }
    Err("Antigravity app/CLI was not found in PATH.".into())
}
fn launch_antigravity_account_controls() -> Result<String, String> {
    if let Some(exe) = find_executable(&["agy"]) {
        launch_in_terminal(&quote_path(&exe), &[])?;
        return Ok("Antigravity CLI opened. Use /logout to disconnect, then sign in again with the other Google account.".into());
    }
    if let Some(exe) = find_executable(&["antigravity-app", "antigravity"]) {
        Command::new(exe).spawn().map_err(|e| format!("Could not launch Antigravity: {e}"))?;
        return Ok("Antigravity opened. Switch accounts in Settings > Account > Manage.".into());
    }
    Err("Antigravity app/CLI was not found in PATH.".into())
}

#[tauri::command]
pub async fn provider_list_profiles(app: tauri::AppHandle) -> Result<Vec<ProviderProfile>, String> {
    read_profiles(&app)
}

#[tauri::command]
pub async fn provider_create_claude_profile(app: tauri::AppHandle, name: String) -> Result<ProviderProfile, String> {
    let clean = name.trim();
    if clean.is_empty() || clean.len() > 80 { return Err("Profile name must be between 1 and 80 characters.".into()); }
    let id = uuid::Uuid::new_v4().to_string();
    let dir = claude_profiles_root(&app)?.join(&id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(unix)] {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    }
    let profile = ProviderProfile { id, provider: "claude-code".into(), name: clean.into(),
        config_dir: dir.to_string_lossy().to_string(), created_at: chrono::Utc::now().to_rfc3339() };
    let mut all = read_profiles(&app)?;
    all.push(profile.clone());
    write_profiles(&app, &all)?;
    Ok(profile)
}

#[tauri::command]
pub async fn provider_delete_claude_profile(app: tauri::AppHandle, profile_id: String) -> Result<(), String> {
    let mut all = read_profiles(&app)?;
    let item = all.iter().find(|p| p.id == profile_id && p.provider == "claude-code")
        .ok_or_else(|| "Claude Code profile not found".to_string())?.clone();
    all.retain(|p| p.id != profile_id);
    write_profiles(&app, &all)?;
    let dir = PathBuf::from(item.config_dir);
    if dir.exists() { fs::remove_dir_all(dir).map_err(|e| format!("Profile removed from list, but credential directory could not be deleted: {e}"))?; }
    Ok(())
}

#[tauri::command]
pub async fn provider_status(app: tauri::AppHandle, provider: String, profile_id: Option<String>) -> Result<ProviderStatus, String> {
    let profiles = read_profiles(&app)?;
    match provider.as_str() {
        "claude-code" => {
            let exe = find_executable(&["claude"]);
            let selected = profile_id.as_deref().filter(|id| *id != "__default__")
                .and_then(|id| profiles.iter().find(|p| p.id == id && p.provider == provider));
            let target_dir = if let Some(p) = selected { PathBuf::from(&p.config_dir) }
                else { std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".claude")) };
            let (authenticated, email, message) = match &exe {
                Some(exe) => run_claude_status(exe, &target_dir),
                None => (None, None, "Claude Code CLI was not found in PATH.".into())
            };
            Ok(ProviderStatus { provider, installed: exe.is_some(), authenticated, account_label: email,
                active_profile_id: selected.map(|p| p.id.clone()), message, profiles: profiles.into_iter().filter(|p| p.provider == "claude-code").collect() })
        }
        "antigravity" => {
            let agy = find_executable(&["agy"]);
            let app_bin = find_executable(&["antigravity-app", "antigravity"]);
            let installed = agy.is_some() || app_bin.is_some();
            Ok(ProviderStatus { provider, installed, authenticated: None, account_label: None, active_profile_id: None,
                message: if installed { "Antigravity is installed. Google keeps its account session in its own secure authentication layer; the official CLI does not expose a supported account-status API. Open Antigravity to view or change the signed-in account.".into() }
                    else { "Antigravity app/CLI was not found. Install it using Google's official installer.".into() },
                profiles: Vec::new() })
        }
        _ => Err("Unsupported provider".into())
    }
}

#[tauri::command]
pub async fn provider_connect(app: tauri::AppHandle, provider: String, profile_id: Option<String>) -> Result<String, String> {
    match provider.as_str() {
        "claude-code" => {
            let exe = find_executable(&["claude"]).ok_or("Claude Code CLI was not found in PATH.")?;
            let id = profile_id.ok_or("Select or create a Claude Code profile first.")?;
            let dir = profile_dir(&app, &id)?;
            let cmd = format!("{} auth login", quote_path(&exe));
            let dir_string = dir.to_string_lossy().to_string();
            launch_in_terminal(&cmd, &[("CLAUDE_CONFIG_DIR", &dir_string)])?;
            Ok("Claude Code sign-in opened in a separate terminal for this isolated profile.".into())
        }
        "antigravity" => launch_antigravity_app_or_cli(),
        _ => Err("Unsupported provider".into())
    }
}

#[tauri::command]
pub async fn provider_activate(app: tauri::AppHandle, provider: String, profile_id: Option<String>) -> Result<String, String> {
    match provider.as_str() {
        "claude-code" => {
            let exe = find_executable(&["claude"]).ok_or("Claude Code CLI was not found in PATH.")?;
            let id = profile_id.ok_or("Select a Claude Code profile first.")?;
            let dir = profile_dir(&app, &id)?;
            let cmd = format!("{} ", quote_path(&exe));
            let dir_string = dir.to_string_lossy().to_string();
            launch_in_terminal(&cmd, &[("CLAUDE_CONFIG_DIR", &dir_string)])?;
            Ok("Claude Code launched with the selected isolated account profile.".into())
        }
        "antigravity" => launch_antigravity_app_or_cli(),
        _ => Err("Unsupported provider".into())
    }
}

#[tauri::command]
pub async fn provider_logout(app: tauri::AppHandle, provider: String, profile_id: Option<String>) -> Result<String, String> {
    match provider.as_str() {
        "claude-code" => {
            let exe = find_executable(&["claude"]).ok_or("Claude Code CLI was not found in PATH.")?;
            let id = profile_id.ok_or("Select a Claude Code profile first.")?;
            let dir = profile_dir(&app, &id)?;
            let output = Command::new(exe).args(["auth", "logout"]).env("CLAUDE_CONFIG_DIR", dir)
                .output().map_err(|e| e.to_string())?;
            if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).to_string()); }
            Ok("Signed out of the selected Claude Code profile.".into())
        }
        "antigravity" => launch_antigravity_account_controls(),
        _ => Err("Unsupported provider".into())
    }
}
