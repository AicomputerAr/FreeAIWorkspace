//! Account and context management for tools other than Codex
//! (Claude Code and Google Antigravity).
//!
//! Neither tool offers an account-switching API, so a "profile" is a private,
//! local snapshot of the credentials the tool itself wrote after signing in.
//! Switching restores that snapshot. Tokens are never sent anywhere.

pub mod accounts;
pub mod context;
pub mod processes;
pub mod secrets;
pub mod sources;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Codex,
    Claude,
    Antigravity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    MacOs,
    Linux,
}

/// Where things live on this machine. Injectable so tests never touch real logins.
#[derive(Debug, Clone)]
pub struct Env {
    pub home: PathBuf,
    /// Parent of the Antigravity IDE user-data folders.
    pub app_data: PathBuf,
    pub claude_dir: PathBuf,
    /// True when `CLAUDE_CONFIG_DIR` moved Claude Code away from `~/.claude`.
    pub claude_dir_overridden: bool,
    pub codex_dir: PathBuf,
    pub os: Os,
    pub user: String,
}

impl Env {
    pub fn detect() -> anyhow::Result<Self> {
        let home = dirs::home_dir().ok_or_else(|| anyhow::anyhow!("Home directory not found"))?;
        let os = if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else {
            Os::Linux
        };
        let app_data = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
        let claude_override = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty());
        Ok(Self {
            app_data,
            claude_dir_overridden: claude_override.is_some(),
            claude_dir: claude_override
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".claude")),
            codex_dir: crate::auth::get_codex_home()?,
            os,
            user: std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or_default(),
            home,
        })
    }
}
