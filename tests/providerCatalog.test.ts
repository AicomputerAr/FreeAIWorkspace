import test from "node:test";
import assert from "node:assert/strict";
import { PROVIDER_CATALOG, UnifiedAIManager } from "../src/lib/providerAdapters.ts";

test("provider catalog includes Codex, Claude Code and Antigravity", () => {
  assert.deepEqual(PROVIDER_CATALOG.map(provider => provider.id), ["codex", "claude-code", "antigravity"]);
});

test("Claude Code exposes isolated native account profiles while Antigravity uses official account controls", () => {
  const claude = PROVIDER_CATALOG.find(item => item.id === "claude-code");
  const antigravity = PROVIDER_CATALOG.find(item => item.id === "antigravity");
  assert.ok(claude);
  assert.ok(antigravity);
  assert.equal(claude.capabilities.accountProfiles, true);
  assert.equal(claude.capabilities.projectContexts, true);
  assert.equal(claude.capabilities.nativeAccountSwitching, true);
  assert.equal(claude.capabilities.usage, false);
  assert.equal(antigravity.capabilities.accountProfiles, false);
  assert.equal(antigravity.capabilities.projectContexts, true);
  assert.equal(antigravity.capabilities.nativeAccountSwitching, false);
  assert.equal(antigravity.capabilities.usage, false);
});

test("unified manager registers and retrieves adapters by provider id", () => {
  const manager = new UnifiedAIManager();
  const adapter = {
    ...PROVIDER_CATALOG[1],
    validateConnection: async () => ({ ok: true }),
  };
  manager.register(adapter);
  assert.equal(manager.get("claude-code"), adapter);
  assert.deepEqual(manager.list(), [adapter]);
});
