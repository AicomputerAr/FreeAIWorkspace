/**
 * Provider-independent project context store.
 * This module deliberately stores no provider credentials or access tokens.
 * Browser storage is a convenience fallback; desktop integrations can replace
 * ContextRepository with a native encrypted repository without changing callers.
 */
export type ContextRecordKind =
  | "conversation"
  | "project"
  | "memory"
  | "task"
  | "file-reference"
  | "recovery";

export interface ContextRecord {
  id: string;
  projectId: string;
  kind: ContextRecordKind;
  title: string;
  content: string;
  provider?: string;
  providerConversationId?: string;
  filePath?: string;
  metadata?: Record<string, string | number | boolean | null>;
  createdAt: string;
  updatedAt: string;
}

export interface ContextRepository {
  list(projectId?: string): Promise<ContextRecord[]>;
  put(record: ContextRecord): Promise<void>;
  remove(id: string): Promise<void>;
  exportProject(projectId: string): Promise<string>;
  importProject(serialized: string): Promise<number>;
}

const STORAGE_KEY = "codex-switcher.context.v1";
const isRecord = (value: unknown): value is ContextRecord =>
  !!value && typeof value === "object" &&
  typeof (value as ContextRecord).id === "string" &&
  typeof (value as ContextRecord).projectId === "string" &&
  typeof (value as ContextRecord).content === "string";

export class LocalContextRepository implements ContextRepository {
  private read(): ContextRecord[] {
    try {
      const parsed: unknown = JSON.parse(globalThis.localStorage?.getItem(STORAGE_KEY) ?? "[]");
      return Array.isArray(parsed) ? parsed.filter(isRecord) : [];
    } catch { return []; }
  }
  private write(records: ContextRecord[]): void {
    if (!globalThis.localStorage) throw new Error("Context storage is unavailable");
    globalThis.localStorage.setItem(STORAGE_KEY, JSON.stringify(records));
  }
  async list(projectId?: string): Promise<ContextRecord[]> {
    const rows = this.read();
    return rows.filter(row => !projectId || row.projectId === projectId)
      .sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  }
  async put(record: ContextRecord): Promise<void> {
    const rows = this.read();
    const index = rows.findIndex(row => row.id === record.id);
    if (index < 0) rows.push(record); else rows[index] = record;
    this.write(rows);
  }
  async remove(id: string): Promise<void> { this.write(this.read().filter(row => row.id !== id)); }
  async exportProject(projectId: string): Promise<string> {
    return JSON.stringify({ schema: 1, projectId, records: await this.list(projectId) }, null, 2);
  }
  async importProject(serialized: string): Promise<number> {
    const parsed = JSON.parse(serialized) as { schema?: number; records?: unknown };
    if (parsed.schema !== 1 || !Array.isArray(parsed.records) || !parsed.records.every(isRecord))
      throw new Error("Unsupported or invalid context archive");
    const rows = this.read();
    const byId = new Map(rows.map(row => [row.id, row]));
    for (const row of parsed.records) byId.set(row.id, row);
    this.write([...byId.values()]);
    return parsed.records.length;
  }
}
