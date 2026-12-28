<div align="center">
  <img src="src-tauri/icons/logo.svg" alt="FreeAIWorkspace" width="88" />
  <h1>FreeAIWorkspace</h1>
  <p><strong>Your AI accounts, provider workflows, and project knowledge — in one desktop workspace.</strong></p>
  <p>
    <a href="https://github.com/AicomputerAr/FreeAIWorkspace/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/AicomputerAr/FreeAIWorkspace?style=flat-square&color=6366f1"></a>
    <a href="https://github.com/AicomputerAr/FreeAIWorkspace/blob/main/LICENSE"><img alt="License" src="https://img.shields.io/badge/license-see%20LICENSE-64748b?style=flat-square"></a>
    <a href="https://github.com/AicomputerAr/FreeAIWorkspace/actions"><img alt="Builds" src="https://img.shields.io/github/actions/workflow/status/AicomputerAr/FreeAIWorkspace/release.yml?style=flat-square&label=release%20build"></a>
    <img alt="Version" src="https://img.shields.io/badge/version-2.1.0-0f172a?style=flat-square">
  </p>
  <p><a href="https://github.com/AicomputerAr/FreeAIWorkspace/releases">Download</a> · <a href="https://github.com/AicomputerAr/FreeAIWorkspace/issues">Report an issue</a> · <a href="https://github.com/AicomputerAr/FreeAIWorkspace/discussions">Discussions</a></p>
</div>

---

## Overview

**FreeAIWorkspace 2.1.0** is a cross-platform desktop workspace for managing AI coding tools and their project context. It brings the existing Codex account manager together with native Claude Code profile isolation and Google Antigravity's official sign-in workflow.

The application is built with **React, TypeScript, Tauri 2 and Rust**. Provider credentials remain in the providers' own local authentication stores. FreeAIWorkspace does not upload, export, or ask users to paste provider secrets.

## What's new in 2.1.0

### Multi-provider account workflows

| Provider | Native integration | Account handling |
|---|---|---|
| **OpenAI Codex** | Existing native integration | Existing account detection, OAuth, switching, usage and backup workflows are retained. |
| **Claude Code** | Native CLI integration | Detect CLI, create isolated profiles, authenticate each profile, inspect auth status, launch a selected profile, and sign out. |
| **Google Antigravity** | Native app/CLI detection and launch | Detect the installed app/CLI and open Google's own sign-in/account controls. Account identity remains managed by Google's secure auth layer. |

### Claude Code: isolated account profiles

Claude Code supports a documented `CLAUDE_CONFIG_DIR` environment variable. FreeAIWorkspace uses that mechanism to give each managed Claude profile its own configuration directory:

- Create multiple named profiles (for example, Personal and Work).
- Start the official `claude auth login` flow inside the selected profile.
- Check the selected profile with `claude auth status`.
- Launch Claude Code with the selected profile's configuration directory.
- Sign out of a selected profile using `claude auth logout`.
- Remove a profile and its local configuration directory.

The application does not copy tokens between profiles or transmit them to a remote service. Profile directories are stored under the operating system's application-data directory and are restricted to the current user on Unix-like systems.

**Important:** Claude Code may use the macOS Keychain for credentials depending on its own configuration and platform behavior. The profile isolation follows Claude Code's supported config-directory behavior; it does not attempt to extract or edit Keychain items.

### Google Antigravity: official account controls

Antigravity uses Google's shared local authentication layer across its app, CLI and supported IDE surfaces. Google's public documentation does not expose a supported local API for enumerating Google account identities or silently switching between saved identities.

FreeAIWorkspace therefore:
- Detects the Antigravity app/CLI when its executable is available in `PATH`.
- Launches the official Antigravity surface for sign-in.
- Opens Antigravity so the user can manage the current account through its own UI.
- Does not scrape SQLite databases, read OS keychains, copy OAuth tokens, or modify private authentication stores.

To switch a Google account, use **Settings → Account → Manage** in Antigravity, or use `/logout` in the Antigravity CLI, then complete Google's sign-in flow again. Account identity and authentication state are intentionally shown as provider-managed rather than guessed by this app.

### Project context library

- Keep separate context libraries for Codex, Claude Code and Antigravity.
- Save project instructions, architecture notes, decisions, references and reusable prompts.
- Search, edit through re-saving, and remove context entries.
- Import and export provider workspace data as JSON.
- Provider workspace backups contain context and browser-managed labels only; native authentication secrets are excluded.

### Desktop experience

- Windows, macOS and Linux desktop packaging through Tauri 2.
- Existing Codex tray and menu-bar workflows.
- Light and dark themes.
- GitHub Releases-based update checks and signed updater artifact support.
- Native provider actions are available in the desktop application; browser preview intentionally cannot access local CLIs or account stores.

## Screenshots

The following screenshots are retained from the project's earlier interface. They document the existing Codex account-management experience and are marked as **legacy UI captures**; they are not presented as screenshots of the redesigned 2.1.0 provider workspace.

<table>
  <tr>
    <td width="50%">
      <img src="docs/screenshots/main-window.png" alt="Legacy FreeAIWorkspace main window" />
      <p align="center"><sub>Legacy main window</sub></p>
    </td>
    <td width="50%">
      <img src="docs/screenshots/dark-main-window.png" alt="Legacy FreeAIWorkspace dark theme" />
      <p align="center"><sub>Legacy dark theme</sub></p>
    </td>
  </tr>
  <tr>
    <td>
      <img src="docs/screenshots/account-management.png" alt="Legacy account management" />
      <p align="center"><sub>Legacy account management</sub></p>
    </td>
    <td>
      <img src="docs/screenshots/add-accounts.png" alt="Legacy add account screen" />
      <p align="center"><sub>Legacy add account flow</sub></p>
    </td>
  </tr>
  <tr>
    <td>
      <img src="docs/screenshots/add-accounts-2.png" alt="Legacy account import flow" />
      <p align="center"><sub>Legacy account import flow</sub></p>
    </td>
    <td>
      <img src="docs/screenshots/setting.png" alt="Legacy settings screen" />
      <p align="center"><sub>Legacy settings</sub></p>
    </td>
  </tr>
</table>

## Installation

1. Open the [GitHub Releases](https://github.com/AicomputerAr/FreeAIWorkspace/releases) page.
2. Download the installer for your operating system.
3. Install and launch FreeAIWorkspace.

For native provider features, install the relevant provider tool separately and ensure its executable is available in `PATH`:

- Claude Code: install the official [Claude Code CLI](https://code.claude.com/docs/en/overview).
- Antigravity: install the official [Antigravity app or CLI](https://antigravity.google/docs/getting-started/).

## Development

### Requirements

- Node.js 22+
- pnpm 10+
- Rust stable toolchain
- Platform-specific Tauri prerequisites

### Run locally

```bash
git clone https://github.com/AicomputerAr/FreeAIWorkspace.git
cd FreeAIWorkspace
pnpm install
pnpm dev
```

### Build the desktop application

```bash
pnpm install
pnpm build
pnpm tauri build
```

### Tests

```bash
pnpm test
```

## Automatic updates and release process

FreeAIWorkspace checks for signed update metadata from the repository's GitHub Releases endpoint:

`https://github.com/AicomputerAr/FreeAIWorkspace/releases/latest/download/latest.json`

To publish an update:

1. Update the application version consistently.
2. Commit and push the release changes.
3. Create and push a version tag such as `v2.1.1`.
4. The GitHub Actions release workflow builds the supported desktop targets and publishes the installers and updater metadata.

Example:

```bash
pnpm version:bump 2.1.1
git add .
git commit -m "Release v2.1.1"
git tag v2.1.1
git push origin main --tags
```

For signed updater artifacts, configure these repository Actions secrets:

- `TAURI_SIGNING_PRIVATE_KEY`
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`

The updater public key in `src-tauri/tauri.conf.json` must correspond to the private key used by the release workflow. Do not replace the private key with a public key or commit private signing material.

## Security and privacy

- Provider credentials are handled by the provider's own CLI, app, keychain or local config mechanism.
- Claude Code profiles use isolated config directories and do not share credential files with each other.
- Antigravity authentication is not reverse-engineered or manipulated.
- Workspace JSON exports exclude native provider credentials.
- Keep your operating-system user account protected; local profile directories may contain provider-managed authentication data.

## Known integration boundaries

FreeAIWorkspace deliberately uses supported provider interfaces instead of reverse-engineering private authentication databases.

- Codex retains its existing native account integration.
- Claude Code supports isolated config-directory profiles and official CLI authentication commands.
- Antigravity account identity enumeration and programmatic account switching are not exposed through a documented local API. The app launches the official sign-in and account-management surfaces, but the final Google account selection is performed by the user inside Antigravity.
- Usage quotas and model catalogs for Claude Code and Antigravity are not yet integrated in this release.

## License and attribution

This repository retains the original project's `LICENSE` file. Please review that file for the applicable terms and attribution requirements.

## Links

- [GitHub repository](https://github.com/AicomputerAr/FreeAIWorkspace)
- [Releases](https://github.com/AicomputerAr/FreeAIWorkspace/releases)
- [Issues](https://github.com/AicomputerAr/FreeAIWorkspace/issues)
- [Discussions](https://github.com/AicomputerAr/FreeAIWorkspace/discussions)
