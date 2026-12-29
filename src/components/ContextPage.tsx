import { useEffect, useMemo, useRef, useState } from "react";
import { invokeBackend, isTauriRuntime } from "../lib/platform";
import { PROVIDERS, type ContextMessage, type ContextSession, type ProviderId } from "../lib/providers";
import { field, primaryButton, ProviderTile, quietButton } from "./ui";

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));
const ids = Object.keys(PROVIDERS) as ProviderId[];

export function ContextPage() {
  const [provider, setProvider] = useState<ProviderId>("codex");
  const [tab, setTab] = useState<"sessions" | "instructions">("sessions");

  if (!isTauriRuntime()) {
    return <p className="p-8 text-sm text-gray-500">The context browser is available in the desktop app only.</p>;
  }

  const segment = (active: boolean) =>
    `flex items-center gap-2 rounded-lg px-3 py-1.5 text-sm font-semibold ${active ? "bg-white shadow-sm dark:bg-gray-700" : "text-gray-500 dark:text-gray-400"}`;

  return (
    <div className="mx-auto flex h-full max-w-5xl flex-col px-6 py-6">
      <h1 className="text-2xl font-extrabold tracking-tight">Context</h1>
      <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
        Find past conversations, carry them into another account or tool, and edit global instructions. Everything is read from this computer.
      </p>
      <div className="mt-4 flex flex-wrap justify-between gap-3">
        <div className="flex gap-1 rounded-xl bg-gray-100 p-1 dark:bg-gray-800">
          {ids.map((id) => (
            <button key={id} type="button" aria-pressed={provider === id} className={segment(provider === id)} onClick={() => setProvider(id)}>
              <ProviderTile provider={id} className="h-5 w-5 text-[10px]" />
              {PROVIDERS[id].name}
            </button>
          ))}
        </div>
        <div className="flex gap-1 rounded-xl bg-gray-100 p-1 dark:bg-gray-800">
          <button type="button" aria-pressed={tab === "sessions"} className={segment(tab === "sessions")} onClick={() => setTab("sessions")}>Conversations</button>
          <button type="button" aria-pressed={tab === "instructions"} className={segment(tab === "instructions")} onClick={() => setTab("instructions")}>Instructions</button>
        </div>
      </div>
      {tab === "sessions" ? <Sessions key={provider} provider={provider} /> : <Instructions key={provider} provider={provider} />}
    </div>
  );
}

function Sessions({ provider }: { provider: ProviderId }) {
  const [sessions, setSessions] = useState<ContextSession[] | null>(null);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<ContextSession | null>(null);
  const [messages, setMessages] = useState<ContextMessage[] | null>(null);
  const [status, setStatus] = useState<string | null>(null);
  const request = useRef(0);

  useEffect(() => {
    invokeBackend<ContextSession[]>("list_context_sessions", { provider })
      .then(setSessions)
      .catch((err) => { setSessions([]); setStatus(message(err)); });
  }, [provider]);

  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    return (sessions ?? []).filter((s) => !needle || `${s.title} ${s.project ?? ""}`.toLowerCase().includes(needle));
  }, [sessions, query]);

  const open = async (session: ContextSession) => {
    const current = ++request.current;
    setSelected(session);
    setMessages(null);
    setStatus(null);
    try {
      const result = await invokeBackend<ContextMessage[]>("read_context_session", { provider, sessionId: session.id });
      if (current === request.current) setMessages(result);
    } catch (err) {
      if (current === request.current) setStatus(message(err));
    }
  };

  const act = async (action: () => Promise<string | null>) => {
    try {
      setStatus(await action());
    } catch (err) {
      setStatus(message(err));
    }
  };

  const args = selected && { provider, sessionId: selected.id, title: selected.title };

  return (
    <div className="mt-4 grid min-h-0 flex-1 grid-cols-1 gap-4 lg:grid-cols-[20rem_1fr]">
      <div className="flex min-h-64 flex-col overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-gray-900">
        <div className="p-2">
          <input type="search" aria-label="Search conversations" placeholder="Search title or project" className={field} value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <ul className="min-h-0 flex-1 overflow-y-auto">
          {!sessions && <li className="p-4 text-sm text-gray-500">Reading conversations…</li>}
          {sessions && visible.length === 0 && (
            <li className="p-4 text-sm text-gray-500">
              {query ? "Nothing matches this search." : `No ${PROVIDERS[provider].name} conversations found on this computer yet.`}
            </li>
          )}
          {visible.map((session) => (
            <li key={session.id} className="border-t border-gray-100 dark:border-gray-800">
              <button type="button" onClick={() => void open(session)} className={`block w-full px-4 py-3 text-left ${selected?.id === session.id ? "bg-brand-100 dark:bg-brand-600/25" : "hover:bg-gray-50 dark:hover:bg-gray-800"}`}>
                <span className="line-clamp-2 text-sm font-semibold">{session.title}</span>
                <span className="mt-1 block truncate text-xs text-gray-500 dark:text-gray-400" dir="ltr">
                  {new Date(session.updated_at * 1000).toLocaleDateString()}
                  {session.project && `, ${session.project}`}
                </span>
              </button>
            </li>
          ))}
        </ul>
      </div>

      <div className="flex min-h-80 flex-col overflow-hidden rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-gray-900">
        {!selected ? (
          <p className="m-auto max-w-xs p-6 text-center text-sm text-gray-500">Choose a conversation to read it, copy it as context, or export it.</p>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-2 border-b border-gray-100 p-3 dark:border-gray-800">
              <button type="button" className={primaryButton} disabled={!messages?.length} onClick={() => void act(async () => {
                await navigator.clipboard.writeText(await invokeBackend<string>("get_context_markdown", args!));
                return "Copied. Paste it into a new chat in any tool or account.";
              })}>Copy as context</button>
              <button type="button" className={quietButton} disabled={!messages?.length} onClick={() => void act(async () => {
                const { save } = await import("@tauri-apps/plugin-dialog");
                const path = await save({ defaultPath: "context.md", filters: [{ name: "Markdown", extensions: ["md"] }] });
                if (!path) return null;
                await invokeBackend("export_context_session", { ...args!, path });
                return "Exported.";
              })}>Export .md</button>
              {selected.resume_command && (
                <button type="button" className={quietButton} onClick={() => void act(async () => {
                  await navigator.clipboard.writeText(selected.resume_command!);
                  return `Copied: ${selected.resume_command}`;
                })}>Copy resume command</button>
              )}
              {status && <p role="status" className="basis-full text-xs text-gray-500 dark:text-gray-400">{status}</p>}
            </div>
            <div className="min-h-0 flex-1 space-y-3 overflow-y-auto p-4">
              {!messages && !status && <p className="text-sm text-gray-500">Opening…</p>}
              {messages?.length === 0 && <p className="text-sm text-gray-500">This conversation has no readable text.</p>}
              {messages?.map((item, index) => (
                <article key={index} className={`rounded-xl p-3 text-sm ${item.role === "user" ? "ml-8 bg-brand-100 dark:bg-brand-600/25" : "mr-8 bg-gray-50 dark:bg-gray-800"}`}>
                  <h4 className="mb-1 text-xs font-bold text-gray-500 dark:text-gray-400">{item.role === "user" ? "You" : item.role === "assistant" ? PROVIDERS[provider].name : "Document"}</h4>
                  <p dir="auto" className="whitespace-pre-wrap break-words">{item.text}</p>
                </article>
              ))}
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function Instructions({ provider }: { provider: ProviderId }) {
  const [path, setPath] = useState("");
  const [text, setText] = useState("");
  const [saved, setSaved] = useState("");
  const [loaded, setLoaded] = useState(false);
  const [status, setStatus] = useState<string | null>(null);

  useEffect(() => {
    invokeBackend<[string, string]>("get_instructions", { provider })
      .then(([file, content]) => { setPath(file); setText(content); setSaved(content); setLoaded(true); })
      .catch((err) => setStatus(message(err)));
  }, [provider]);

  const save = async () => {
    try {
      await invokeBackend("save_instructions", { provider, text });
      setSaved(text);
      setStatus("Saved.");
    } catch (err) {
      setStatus(message(err));
    }
  };

  const copyFrom = async (source: ProviderId) => {
    try {
      const [, content] = await invokeBackend<[string, string]>("get_instructions", { provider: source });
      if (!content) return setStatus(`${PROVIDERS[source].instructionsFile} is empty.`);
      setText(content);
      setStatus(`Loaded from ${PROVIDERS[source].instructionsFile}. Review it, then save.`);
    } catch (err) {
      setStatus(message(err));
    }
  };

  return (
    <div className="mt-4 flex min-h-96 flex-1 flex-col rounded-2xl border border-gray-200 bg-white p-4 dark:border-gray-800 dark:bg-gray-900">
      <p className="text-sm font-semibold">{PROVIDERS[provider].instructionsFile}</p>
      <p className="break-all text-xs text-gray-500" dir="ltr">{path}</p>
      <textarea dir="auto" aria-label="Instructions" disabled={!loaded} className={`${field} mt-3 min-h-64 flex-1 resize-none font-mono`} placeholder="Instructions this tool reads in every project." value={text} onChange={(e) => setText(e.target.value)} />
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <button type="button" className={primaryButton} disabled={!loaded || text === saved} onClick={() => void save()}>Save</button>
        {ids.filter((id) => id !== provider).map((id) => (
          <button key={id} type="button" className={quietButton} disabled={!loaded} onClick={() => void copyFrom(id)}>Copy from {PROVIDERS[id].instructionsFile}</button>
        ))}
        {status && <span role="status" className="text-xs text-gray-500 dark:text-gray-400">{status}</span>}
      </div>
    </div>
  );
}
