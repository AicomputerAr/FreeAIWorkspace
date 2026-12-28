import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const rust = readFileSync(new URL("../src-tauri/src/commands/providers.rs", import.meta.url), "utf8");
const lib = readFileSync(new URL("../src-tauri/src/lib.rs", import.meta.url), "utf8");

test("native bridge uses documented Claude Code isolated config directories and auth commands", () => {
  assert.match(rust, /CLAUDE_CONFIG_DIR/);
  assert.match(rust, /auth", "status/);
  assert.match(rust, /auth login/);
  assert.match(rust, /auth", "logout/);
  assert.match(rust, /provider_create_claude_profile/);
  assert.match(rust, /provider_activate/);
});

test("Antigravity integration launches official app or CLI without reading private credentials", () => {
  assert.match(rust, /launch_antigravity_app_or_cli/);
  assert.match(rust, /launch_antigravity_account_controls/);
  assert.match(rust, /does not expose a supported account-status API/);
  assert.doesNotMatch(rust, /state\.vscdb|keychain.*read|oauth.*extract/i);
});

test("all provider commands are registered with Tauri", () => {
  for (const command of ["provider_list_profiles", "provider_create_claude_profile", "provider_delete_claude_profile", "provider_status", "provider_connect", "provider_activate", "provider_logout"]) {
    assert.ok(lib.includes(command), `missing Tauri registration for ${command}`);
  }
});
