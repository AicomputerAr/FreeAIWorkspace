<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="112" alt="FreeAIWorkspace logo">
</p>

<h1 align="center">FreeAIWorkspace</h1>

<p align="center">
  <b>One desktop workspace for your Codex, Claude Code and Antigravity accounts and conversations.</b>
</p>

<p align="center">
  <a href="https://github.com/AicomputerAr/FreeAIWorkspace/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/AicomputerAr/FreeAIWorkspace?style=flat-square&color=5a46dc"></a>
  <a href="https://github.com/AicomputerAr/FreeAIWorkspace/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/AicomputerAr/FreeAIWorkspace/total?style=flat-square"></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-161a2c?style=flat-square">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-0e9f8a?style=flat-square"></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#updates-and-releasing">Releasing</a> ·
  <a href="README.fa.md">فارسی</a>
</p>

![Codex dashboard](docs/screenshots/codex-light.png)

## Features

### Accounts

| | Codex | Claude Code | Antigravity |
|---|:---:|:---:|:---:|
| Save several accounts and switch between them | ✅ | ✅ | ✅ (app and `agy` CLI) |
| Sign in from inside FreeAIWorkspace | ✅ | Sign in with the tool, then save | Sign in with the tool, then save |
| Usage limits and reset times | ✅ | — | — |
| Scheduled warm-ups | ✅ | — | — |
| Switch from the system tray | ✅ | — | — |
| Encrypted backup and restore | ✅ | — | — |

### Context

- **Browse conversations** from all three tools and search by title or project.
- **Copy as context** or **export to Markdown**, then continue the work in another account or another tool.
- **Copy the resume command** for Codex and Claude Code sessions.
- **Edit global instructions** (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`) and copy them between tools.

### App

- Light and dark themes.
- Signed automatic updates from GitHub Releases.

## Screenshots

> All screenshots use demo data.

| Claude Code | Antigravity |
|---|---|
| ![Claude Code accounts](docs/screenshots/claude-code.png) | ![Antigravity accounts](docs/screenshots/antigravity.png) |

| Context browser | Settings |
|---|---|
| ![Context browser](docs/screenshots/context.png) | ![Settings](docs/screenshots/settings.png) |

![Dark theme](docs/screenshots/codex-dark.png)

## Installation

Download the installer for your system from the [latest release](https://github.com/AicomputerAr/FreeAIWorkspace/releases/latest).

| System | Package |
|---|---|
| Windows x64 | `.exe` (recommended) or `.msi` |
| macOS (Apple Silicon and Intel) | `.dmg` |
| Linux x64 | `.AppImage`, `.deb` or `.rpm` |

On Linux, saving logins that live in the system keyring needs `secret-tool` (`sudo apt install libsecret-tools`).

## Getting started

### Codex

Open **Accounts → Add Account**, then sign in with ChatGPT or import an `auth.json` file.

### Claude Code and Antigravity

1. Sign in with the tool itself (`claude` then `/login`, the Antigravity app, or `agy`).
2. In FreeAIWorkspace, open the tool's page, name the account and choose **Save account**.
3. Choose **Add another account**. The current login is saved and cleared locally; sign in with the next account and save it.
4. Choose **Switch** whenever you need another account, then restart the tool.

> [!IMPORTANT]
> Do not use the tool's own sign-out (for example `/logout`) on a saved account. It can revoke the tokens, and you would have to sign in again.

Close the Antigravity app before switching. A login that was never saved is stored automatically as `Auto-saved …` before it is replaced.

## Where your data is

| Data | Location |
|---|---|
| Codex accounts and settings | `~/.codex-switcher/` |
| Claude Code and Antigravity profiles | `~/.codex-switcher/profiles.json` |

The folder name is kept from earlier versions so that upgrades keep your accounts.

- These files contain **login tokens in plain text**, readable only by your user on macOS and Linux. Never share or commit them. This also applies to logins that the tool itself kept in the system keychain.
- Conversations are read locally. Nothing is uploaded by the context browser.

## Limitations

- Claude Code and Antigravity have no official account-switching interface. This app saves and restores the files and keychain entries they create, so a future change in those tools can require an app update.
- If you set `CLAUDE_CONFIG_DIR` on macOS, only the file-based login is managed.
- Antigravity does not record the account email in a readable form, so name each profile yourself.

## Updates and releasing

Installed apps check `releases/latest/download/latest.json` at launch and every 6 hours, verify the signature, and offer to install the new version. Saved accounts are not touched by updates.

### One-time setup

Updates must be signed with the private key that matches `plugins.updater.pubkey` in `src-tauri/tauri.conf.json`.

- **You already have that private key:** add it as the repository secret `TAURI_SIGNING_PRIVATE_KEY` (and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
- **You do not:** run `pnpm updater:setup`, commit the changed config, and add the two secrets it prints. Copies built with the old key have to be reinstalled once by hand.

Also allow **Settings → Actions → General → Workflow permissions → Read and write** in the GitHub repository.

### Publishing a version

```bash
pnpm release patch --note "Short description of the change" --push   # 2.0.0 → 2.0.1
pnpm release minor --note "..." --push                               # 2.0.0 → 2.1.0
```

This updates the version everywhere, commits, tags and pushes. GitHub Actions builds every platform into a draft and publishes it only when `latest.json` is complete. The note appears in the in-app update prompt.

To publish the current version (the first 2.0.0 release) without bumping it:

```bash
git tag -a v2.0.0 -m "FreeAIWorkspace 2.0.0"
git push origin main v2.0.0
```

## Building from source

Requirements: [Node.js 22+](https://nodejs.org/), [pnpm](https://pnpm.io/), [Rust](https://rustup.rs/) and the [Tauri system prerequisites](https://tauri.app/start/prerequisites/).

```bash
git clone https://github.com/AicomputerAr/FreeAIWorkspace.git
cd FreeAIWorkspace
pnpm install
pnpm tauri dev       # Windows: pnpm tauri:win dev
pnpm tauri build     # Windows: pnpm tauri:win build
```

```bash
pnpm test                       # frontend tests
cd src-tauri && cargo test      # backend tests
```

Built with Tauri 2, Rust, React, TypeScript and Tailwind CSS.

## Responsible use

FreeAIWorkspace is an independent project. It is not affiliated with or endorsed by OpenAI, Anthropic or Google. Use it only with accounts that belong to you and within each provider's terms. It is not meant for sharing accounts or bypassing usage limits.

## License

Released under the [MIT License](LICENSE). Based on an MIT-licensed project by Lampese, whose copyright notice is preserved.
