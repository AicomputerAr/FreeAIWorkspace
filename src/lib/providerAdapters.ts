/** Provider-neutral contracts. Provider credentials and API payloads remain adapter-owned. */
export type AIProviderId = "codex" | "claude" | "gemini";

export interface ProviderConversationRef {
  provider: AIProviderId;
  nativeId: string;
}

export interface ProviderCapabilities {
  resumeConversation: boolean;
  listModels: boolean;
  usage: boolean;
}

export interface ProviderAdapter {
  readonly id: AIProviderId;
  readonly capabilities: ProviderCapabilities;
  validateConnection(): Promise<{ ok: boolean; message?: string }>;
  listModels?(): Promise<Array<{ id: string; label: string }>>;
  resumeConversation?(ref: ProviderConversationRef): Promise<void>;
  getUsage?(): Promise<{ usedPercent?: number; resetsAt?: number }>;
}

/** Register explicit adapters; no cross-provider token or conversation assumptions. */
export class UnifiedAIManager {
  private readonly adapters = new Map<AIProviderId, ProviderAdapter>();
  register(adapter: ProviderAdapter): void { this.adapters.set(adapter.id, adapter); }
  get(provider: AIProviderId): ProviderAdapter | undefined { return this.adapters.get(provider); }
  list(): AIProviderId[] { return [...this.adapters.keys()]; }
}
