# Changelog

All notable changes to FreeAIWorkspace are documented here.

## [2.1.0] - 2026-12-28

### Added
- Native Claude Code profile management using isolated `CLAUDE_CONFIG_DIR` directories.
- Claude Code authentication status checks through the official `claude auth status` command.
- Per-profile sign-in, launch and sign-out workflows through the official Claude Code CLI.
- Native Antigravity app/CLI detection and launch actions.
- Antigravity account-management handoff through Google's official app settings or CLI `/logout` workflow.
- Provider-specific context library and JSON workspace export/import.
- Automated checks for native provider command registration and integration boundaries.

### Changed
- Redesigned the multi-provider workspace UI.
- Updated all application version metadata and visible labels to `2.1.0`.
- Updated the release documentation and future version bump script to synchronize UI and README version labels.
- Updated repository metadata and links to `https://github.com/AicomputerAr/FreeAIWorkspace`.

### Security
- Claude credentials remain in provider-managed local configuration directories.
- Antigravity private authentication stores and OS keychains are not scraped or modified.
- Workspace exports do not contain provider authentication secrets.

### Known limitations
- Google's public Antigravity local interface does not expose supported account identity enumeration or silent account switching. The app launches the official account controls; the user completes the switch in Antigravity.
- Claude Code and Antigravity usage quotas and model catalogs are not integrated yet.
- A complete native build could not be verified in the current development environment because package dependencies and the Rust toolchain were unavailable.
