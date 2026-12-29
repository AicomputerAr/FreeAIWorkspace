//! Tauri commands for Claude Code / Antigravity profiles and the context browser.

use serde::Serialize;

use crate::providers::{
    accounts::{Manager, Overview},
    context::{self, Message, SessionSummary},
    processes::{self, Running},
    secrets::SystemStore,
    Env, Provider,
};

#[derive(Debug, Serialize)]
pub struct ProviderOverview {
    #[serde(flatten)]
    pub accounts: Overview,
    pub running: Running,
}

/// Serialises every operation that reads or rewrites live credentials.
static PROFILE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

async fn blocking<T: Send + 'static>(
    work: impl FnOnce(Env) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    tokio::task::spawn_blocking(move || Env::detect().and_then(work))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

async fn with_manager<T: Send + 'static>(
    work: impl FnOnce(&Manager) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    blocking(move |env| {
        let _guard = PROFILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let store = SystemStore(env.os);
        work(&Manager {
            env: &env,
            store: &store,
            file: crate::auth::get_config_dir()?.join("profiles.json"),
        })
    })
    .await
}

/// The IDE must be closed; a running CLI can be overridden by the user.
fn ensure_closed(provider: Provider, manager: &Manager, force: bool) -> anyhow::Result<()> {
    let running = processes::detect(provider, manager.env.os);
    if running.ide {
        anyhow::bail!("Close the Antigravity app first, then try again.");
    }
    if running.cli && !force {
        anyhow::bail!("CLI_RUNNING");
    }
    Ok(())
}

#[tauri::command]
pub async fn get_provider_overview(provider: Provider) -> Result<ProviderOverview, String> {
    with_manager(move |m| {
        Ok(ProviderOverview {
            accounts: m.overview(provider)?,
            running: processes::detect(provider, m.env.os),
        })
    })
    .await
}

#[tauri::command]
pub async fn capture_provider_profile(provider: Provider, name: String) -> Result<(), String> {
    with_manager(move |m| m.capture(provider, &name)).await
}

#[tauri::command]
pub async fn switch_provider_profile(
    provider: Provider,
    profile_id: String,
    force: bool,
) -> Result<(), String> {
    with_manager(move |m| {
        ensure_closed(provider, m, force)?;
        m.switch(provider, &profile_id)
    })
    .await
}

#[tauri::command]
pub async fn sign_out_provider(provider: Provider, force: bool) -> Result<(), String> {
    with_manager(move |m| {
        ensure_closed(provider, m, force)?;
        m.sign_out(provider)
    })
    .await
}

#[tauri::command]
pub async fn rename_provider_profile(profile_id: String, name: String) -> Result<(), String> {
    with_manager(move |m| m.rename(&profile_id, &name)).await
}

#[tauri::command]
pub async fn delete_provider_profile(profile_id: String) -> Result<(), String> {
    with_manager(move |m| m.delete(&profile_id)).await
}

#[tauri::command]
pub async fn list_context_sessions(provider: Provider) -> Result<Vec<SessionSummary>, String> {
    blocking(move |env| context::list(provider, &env)).await
}

#[tauri::command]
pub async fn read_context_session(
    provider: Provider,
    session_id: String,
) -> Result<Vec<Message>, String> {
    blocking(move |env| context::read(provider, &env, &session_id)).await
}

#[tauri::command]
pub async fn get_context_markdown(
    provider: Provider,
    session_id: String,
    title: String,
) -> Result<String, String> {
    blocking(move |env| {
        Ok(context::to_markdown(
            &title,
            &context::read(provider, &env, &session_id)?,
        ))
    })
    .await
}

/// `path` comes from the native save dialog; only Markdown files are written.
#[tauri::command]
pub async fn export_context_session(
    provider: Provider,
    session_id: String,
    title: String,
    path: String,
) -> Result<(), String> {
    blocking(move |env| {
        let path = std::path::PathBuf::from(path);
        if path.extension().is_none_or(|e| e != "md") {
            anyhow::bail!("Choose a file name ending in .md");
        }
        let text = context::to_markdown(&title, &context::read(provider, &env, &session_id)?);
        crate::providers::sources::write_private(&path, text.as_bytes())
    })
    .await
}

#[tauri::command]
pub async fn get_instructions(provider: Provider) -> Result<(String, String), String> {
    blocking(move |env| {
        Ok((
            context::instructions_path(provider, &env).display().to_string(),
            context::read_instructions(provider, &env)?,
        ))
    })
    .await
}

#[tauri::command]
pub async fn save_instructions(provider: Provider, text: String) -> Result<(), String> {
    blocking(move |env| context::write_instructions(provider, &env, &text)).await
}
