# FreeAIWorkspace

**A Desktop Workspace for Managing Multiple OpenAI Codex Accounts**

FreeAIWorkspace is a desktop application designed to help users manage multiple personal OpenAI Codex accounts from a single interface.

It provides account switching, usage monitoring, scheduled warm-ups, system tray controls, and conversation recovery features in one workspace.

---

## Features

- **Multi-Account Management** — Add, import, export, rename, mask, and manage multiple accounts.
- **Quick Account Switching** — Switch between accounts from the main window or system tray.
- **Usage Monitoring** — Track 5-hour session limits, weekly usage, reset times, and subscription information.
- **Usage Statistics** — View token activity, daily and weekly usage, activity insights, streaks, and integrations.
- **Manual Reset Credits** — Monitor available reset credits and their expiration dates.
- **Automatic Warm-Up** — Schedule account warm-ups after usage window resets.
- **Timed Warm-Up** — Configure specific times of day to warm up accounts.
- **System Tray Integration** — Access account switching, usage information, and application controls from the tray.
- **Session Recovery** — Optionally resume interrupted conversations after account switching.
- **Multiple Authentication Methods** — Authenticate through ChatGPT OAuth or import an existing `auth.json` file.
- **Desktop Integration** — Native desktop functionality powered by Tauri.

## Screenshots
![Main Window](docs/screenshots/main-window.png)
![Main Window](docs/screenshots/dark-main-window.png)
![Account Management](docs/screenshots/account-management.png)
![Settings](docs/screenshots/setting.png)
![logins](docs/screenshots/add-accounts.png)
![logins](docs/screenshots/add-accounts-2.png)

## Installation

### Windows

1. Visit the [Releases](https://github.com/AicomputerAr/FreeAIWorkspace/releases) page.
2. Download the latest Windows installer.
3. Run the downloaded installer.
4. Follow the installation instructions.

Available Windows packages may include:

- NSIS installer (`.exe`)
- Windows Installer (`.msi`)

See the Releases page for the available downloads.

### macOS and Linux

Platform-specific packages can be published through GitHub Releases when available.

## Building from Source

### Requirements

- [Node.js](https://nodejs.org/)
- [pnpm](https://pnpm.io/)
- [Rust](https://www.rust-lang.org/tools/install)
- Microsoft C++ Build Tools and the Windows SDK (for Windows development)
- WebView2 Runtime (Windows)

### Clone the Repository

```bash
git clone https://github.com/AicomputerAr/FreeAIWorkspace.git
cd FreeAIWorkspace
```

### Install Dependencies

```bash
pnpm install
```

### Run in Development Mode

On Windows:

```powershell
pnpm tauri:win dev
```

### Build for Production

On Windows:

```powershell
pnpm tauri:win build
```

The generated installers and application bundles are available under:

```text
src-tauri/target/release/bundle/
```

## Usage

### Adding Accounts

Add an account using ChatGPT OAuth authentication or import an existing Codex `auth.json` file.

### Switching Accounts

Select an account from the main window or system tray. FreeAIWorkspace manages the account transition and preserves the latest available authentication tokens.

Close running Codex or ChatGPT processes when requested by the application before switching accounts.

### Monitoring Usage

The account dashboard provides available usage information, including:

- Current 5-hour session usage
- Weekly usage
- Reset countdowns
- Subscription information
- Usage statistics and activity insights

### Warm-Up Scheduling

Accounts can be warmed up manually, automatically after usage resets, or at configured times of day.

### Conversation Recovery

When enabled, session recovery can help resume eligible interrupted conversations after an account switch.

This feature requires compatible Codex CLI and desktop application support.

## Security and Privacy

FreeAIWorkspace uses local account data and authentication information to perform account management operations.

- Keep your authentication files private.
- Never share your account credentials or private signing keys.
- Do not commit local secrets or environment files to the repository.
- Review imported account files before using them.

Account data and authentication files should be treated as sensitive information.

## Important Notice

FreeAIWorkspace is an independent, third-party application and is not affiliated with, endorsed by, or officially supported by OpenAI.

This software is intended for managing accounts that you personally own.

It is not designed for account sharing, credential pooling, or bypassing service restrictions.

Users are responsible for ensuring that their use of the application complies with applicable service terms and policies.

## Technology Stack

- **React**
- **TypeScript**
- **Vite**
- **Tauri 2**
- **Rust**
- **Tailwind CSS**

## Versioning

FreeAIWorkspace uses Semantic Versioning.

Release versions follow this format:

```text
MAJOR.MINOR.PATCH
```

For example:

```text
1.0.0
1.0.1
1.1.0
2.0.0
```

## License

The licensing terms for this project have not yet been specified.

See the repository for licensing information.

---

<p align="center">
  <strong>FreeAIWorkspace</strong><br>
  Account management in one desktop workspace.
</p>