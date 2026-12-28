/** Provider-neutral contracts. Credentials stay in each provider's official CLI/app. */
export type AIProviderId = "codex" | "claude-code" | "antigravity";
export interface ProviderConversationRef { provider: AIProviderId; nativeId: string; }
export interface ProviderCapabilities { accountProfiles: boolean; projectContexts: boolean; nativeAccountSwitching: boolean; listModels: boolean; usage: boolean; }
export interface ProviderAdapter {
  readonly id: AIProviderId; readonly label: string; readonly description: string; readonly capabilities: ProviderCapabilities;
  validateConnection(): Promise<{ ok: boolean; message?: string }>;
  listModels?(): Promise<Array<{ id: string; label: string }>>;
  resumeConversation?(ref: ProviderConversationRef): Promise<void>;
  getUsage?(): Promise<{ usedPercent?: number; resetsAt?: number }>;
}
export class UnifiedAIManager {
  private readonly adapters = new Map<AIProviderId, ProviderAdapter>();
  register(adapter: ProviderAdapter): void { this.adapters.set(adapter.id, adapter); }
  get(provider: AIProviderId): ProviderAdapter | undefined { return this.adapters.get(provider); }
  list(): ProviderAdapter[] { return [...this.adapters.values()]; }
}
export const PROVIDER_CATALOG: ReadonlyArray<Pick<ProviderAdapter, "id" | "label" | "description" | "capabilities">> = [
  { id: "codex", label: "OpenAI Codex", description: "Codex account management and usage tools.", capabilities: { accountProfiles: true, projectContexts: true, nativeAccountSwitching: true, listModels: true, usage: true } },
  { id: "claude-code", label: "Claude Code", description: "Isolated native CLI account profiles using CLAUDE_CONFIG_DIR, with sign-in, status and switching.", capabilities: { accountProfiles: true, projectContexts: true, nativeAccountSwitching: true, listModels: false, usage: false } },
  { id: "antigravity", label: "Antigravity", description: "Detect and launch the official app/CLI with Google-managed sign-in and account controls.", capabilities: { accountProfiles: false, projectContexts: true, nativeAccountSwitching: false, listModels: false, usage: false } },
];
