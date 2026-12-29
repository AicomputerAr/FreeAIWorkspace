export type ProviderId = "codex" | "claude" | "antigravity";

export interface ProviderMeta {
  id: ProviderId;
  name: string;
  mark: string;
  /** Tailwind classes, spelled out so they are kept in the build. */
  tile: string;
  bar: string;
  instructionsFile: string;
}

export const PROVIDERS: Record<ProviderId, ProviderMeta> = {
  codex: { id: "codex", name: "Codex", mark: "Cx", tile: "bg-codex", bar: "bg-codex", instructionsFile: "AGENTS.md" },
  claude: { id: "claude", name: "Claude Code", mark: "Cl", tile: "bg-claude", bar: "bg-claude", instructionsFile: "CLAUDE.md" },
  antigravity: { id: "antigravity", name: "Antigravity", mark: "Ag", tile: "bg-antigravity", bar: "bg-antigravity", instructionsFile: "GEMINI.md" },
};

export interface ProviderProfile {
  id: string;
  name: string;
  email: string | null;
  plan: string | null;
  created_at: string;
  last_used_at: string | null;
  is_active: boolean;
  clients: ("cli" | "ide")[];
}

export interface ProviderOverview {
  profiles: ProviderProfile[];
  signed_in: boolean;
  saved: boolean;
  email: string | null;
  running: { cli: boolean; ide: boolean };
}

export interface ContextSession {
  id: string;
  title: string;
  project: string | null;
  updated_at: number;
  size: number;
  resume_command: string | null;
}

export interface ContextMessage {
  role: "user" | "assistant" | "document";
  text: string;
}
