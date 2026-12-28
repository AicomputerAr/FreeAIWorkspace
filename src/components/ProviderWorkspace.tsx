import { useEffect, useMemo, useState } from "react";
import { PROVIDER_CATALOG, type AIProviderId } from "../lib/providerAdapters";
import { invokeBackend, isTauriRuntime } from "../lib/platform";

type Profile = { id: string; provider: AIProviderId; name: string; accountLabel?: string; configDir?: string; createdAt?: string };
type Context = { id: string; provider: AIProviderId; project: string; title: string; content: string; updatedAt: string };
type Store = { profiles: Profile[]; contexts: Context[] };
type NativeStatus = { provider: string; installed: boolean; authenticated: boolean | null; accountLabel?: string | null; activeProfileId?: string | null; message: string; profiles: Profile[] };
const STORAGE_KEY = "freeaiworkspace.provider-workspace.v1";
const PROVIDERS: AIProviderId[] = ["codex", "claude-code", "antigravity"];
const isProfile = (v: unknown): v is Profile => !!v && typeof v === "object" && typeof (v as Profile).id === "string" && PROVIDERS.includes((v as Profile).provider) && typeof (v as Profile).name === "string";
const isContext = (v: unknown): v is Context => !!v && typeof v === "object" && typeof (v as Context).id === "string" && PROVIDERS.includes((v as Context).provider) && typeof (v as Context).project === "string" && typeof (v as Context).title === "string" && typeof (v as Context).content === "string" && typeof (v as Context).updatedAt === "string";
const uid = () => globalThis.crypto?.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(16).slice(2)}`;
const readStore = (): Store => { try { const p = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}"); return { profiles: Array.isArray(p.profiles) ? p.profiles.filter(isProfile) : [], contexts: Array.isArray(p.contexts) ? p.contexts.filter(isContext) : [] }; } catch { return { profiles: [], contexts: [] }; } };

export function ProviderWorkspace() {
  const [store, setStore] = useState<Store>(readStore);
  const [provider, setProvider] = useState<AIProviderId>("claude-code");
  const [profileName, setProfileName] = useState("");
  const [selectedProfile, setSelectedProfile] = useState("");
  const [project, setProject] = useState("");
  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  const [search, setSearch] = useState("");
  const [notice, setNotice] = useState("");
  const [busy, setBusy] = useState(false);
  const [nativeStatus, setNativeStatus] = useState<NativeStatus | null>(null);
  const [nativeProfiles, setNativeProfiles] = useState<Profile[]>([]);
  const activeProvider = PROVIDER_CATALOG.find(x => x.id === provider)!;
  const profiles = provider === "claude-code" && isTauriRuntime()
    ? [{ id: "__default__", provider: "claude-code" as AIProviderId, name: "Default Claude CLI account", configDir: "" }, ...nativeProfiles]
    : store.profiles.filter(x => x.provider === provider);
  const contexts = useMemo(() => store.contexts.filter(x => x.provider === provider && `${x.title} ${x.project} ${x.content}`.toLowerCase().includes(search.toLowerCase())).sort((a,b) => b.updatedAt.localeCompare(a.updatedAt)), [store.contexts, provider, search]);
  useEffect(() => { localStorage.setItem(STORAGE_KEY, JSON.stringify(store)); }, [store]);

  const refreshProvider = async (id = provider, profileId = selectedProfile) => {
    if (!isTauriRuntime() || id === "codex") { setNativeStatus(null); return; }
    try {
      const status = await invokeBackend<NativeStatus>("provider_status", { provider: id, profileId: profileId || null });
      setNativeStatus(status);
      if (id === "claude-code") {
        setNativeProfiles(status.profiles ?? []);
        if (!profileId) setSelectedProfile(status.profiles?.[0]?.id ?? "__default__");
      }
    } catch (e) { setNotice(String(e)); }
  };
  useEffect(() => { void refreshProvider(provider, selectedProfile); }, [provider, isTauriRuntime()]);
  const runNative = async (command: string, args: Record<string, unknown> = {}) => {
    setBusy(true); setNotice("");
    try {
      const result = await invokeBackend<string>(command, { provider, profileId: selectedProfile || null, ...args });
      setNotice(result);
      await refreshProvider(provider, selectedProfile);
    } catch (e) { setNotice(e instanceof Error ? e.message : String(e)); }
    finally { setBusy(false); }
  };
  const createProfile = async () => {
    if (!profileName.trim()) return;
    if (isTauriRuntime()) {
      setBusy(true);
      try {
        const p = await invokeBackend<Profile>("provider_create_claude_profile", { name: profileName.trim() });
        setNativeProfiles(items => [...items, p]); setSelectedProfile(p.id); setProfileName(""); setNotice("A separate Claude Code profile was created. Connect it to sign in with a distinct account.");
      } catch (e) { setNotice(String(e)); }
      finally { setBusy(false); }
    } else {
      const p: Profile = { id: uid(), provider, name: profileName.trim(), createdAt: new Date().toISOString() };
      setStore(s => ({ ...s, profiles: [...s.profiles, p] })); setProfileName(""); setNotice("Profile label saved in browser preview. Native account features require the desktop app.");
    }
  };
  const deleteProfile = async (id: string) => {
    if (provider === "claude-code" && isTauriRuntime()) {
      setBusy(true);
      try { await invokeBackend("provider_delete_claude_profile", { profileId: id }); setNativeProfiles(items => items.filter(x => x.id !== id)); if (selectedProfile === id) setSelectedProfile(""); setNotice("Profile and its isolated local credentials were deleted."); }
      catch (e) { setNotice(String(e)); } finally { setBusy(false); }
    } else setStore(s => ({ ...s, profiles: s.profiles.filter(x => x.id !== id) }));
  };
  const addContext = () => {
    if (!title.trim() || !content.trim()) return;
    setStore(s => ({ ...s, contexts: [{ id: uid(), provider, project: project.trim() || "General", title: title.trim(), content: content.trim(), updatedAt: new Date().toISOString() }, ...s.contexts] }));
    setTitle(""); setContent(""); setNotice("Project context saved.");
  };
  const exportData = () => {
    const blob = new Blob([JSON.stringify({ schema: 1, provider, profiles: store.profiles.filter(x => x.provider === provider), contexts: store.contexts.filter(x => x.provider === provider) }, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob); const a = document.createElement("a"); a.href = url; a.download = `freeaiworkspace-${provider}-workspace.json`; a.click(); URL.revokeObjectURL(url);
  };
  const importData = async (file?: File) => {
    if (!file) return;
    try { const p = JSON.parse(await file.text()); if (p.schema !== 1 || !Array.isArray(p.profiles) || !Array.isArray(p.contexts) || !p.profiles.every(isProfile) || !p.contexts.every(isContext)) throw new Error("Invalid archive");
      setStore(s => ({ profiles: [...s.profiles, ...p.profiles.filter((x: Profile) => x.provider === provider)], contexts: [...s.contexts, ...p.contexts.filter((x: Context) => x.provider === provider)] })); setNotice("Workspace imported.");
    } catch { setNotice("Invalid FreeAIWorkspace workspace archive."); }
  };
  const isClaude = provider === "claude-code";
  const isAntigravity = provider === "antigravity";
  const statusTone = nativeStatus?.authenticated === true ? "text-emerald-600 dark:text-emerald-400" : nativeStatus?.authenticated === false ? "text-amber-600 dark:text-amber-400" : "text-slate-500 dark:text-slate-400";

  return <section className="provider-workspace space-y-6">
    <div className="overflow-hidden rounded-[28px] border border-slate-800 bg-[radial-gradient(ellipse_at_top_right,_var(--tw-gradient-stops))] from-indigo-900 via-slate-950 to-slate-950 p-6 text-white shadow-2xl sm:p-8">
      <div className="flex flex-wrap items-end justify-between gap-5">
        <div className="max-w-2xl"><div className="inline-flex items-center gap-2 rounded-full border border-white/15 bg-white/10 px-3 py-1 text-[11px] font-semibold uppercase tracking-[.18em] text-indigo-100"><span className="h-1.5 w-1.5 rounded-full bg-emerald-400"/> Multi-provider workspace · 2.1.0</div><h2 className="mt-4 text-3xl font-bold tracking-tight sm:text-4xl">One workspace. Three AI providers.</h2><p className="mt-3 text-sm leading-6 text-slate-300">Manage native sign-in workflows, isolate Claude Code accounts, and keep provider-specific project context organized.</p></div>
        <div className="rounded-2xl border border-white/10 bg-white/[.07] px-5 py-3"><div className="text-2xl font-bold tabular-nums">{store.contexts.length + nativeProfiles.length}</div><div className="text-xs text-slate-300">Saved contexts & profiles</div></div>
      </div>
      <div className="mt-7 grid gap-3 md:grid-cols-3">{PROVIDER_CATALOG.map(item => <button key={item.id} onClick={() => { setProvider(item.id); setSelectedProfile(""); setNotice(""); }} className={`group rounded-2xl border p-4 text-left transition-all ${provider === item.id ? "border-indigo-300/70 bg-white/15 shadow-lg shadow-indigo-950/30" : "border-white/10 bg-white/[.04] hover:bg-white/[.09]"}`}><div className="flex items-center justify-between"><span className="font-semibold">{item.label}</span><span className={`h-2 w-2 rounded-full ${provider === item.id ? "bg-emerald-300 shadow-[0_0_12px_#6ee7b7]" : "bg-slate-600"}`}/></div><p className="mt-2 text-xs leading-5 text-slate-300">{item.description}</p></button>)}</div>
    </div>

    <div className="grid gap-5 xl:grid-cols-[minmax(0,.9fr)_minmax(0,1.1fr)]">
      <div className="space-y-5">
        <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm dark:border-slate-800 dark:bg-slate-900">
          <div className="flex items-start justify-between gap-3"><div><p className="text-[11px] font-semibold uppercase tracking-[.16em] text-indigo-600 dark:text-indigo-300">Native account connection</p><h3 className="mt-1 text-lg font-semibold">{activeProvider.label}</h3><p className="mt-1 text-xs leading-5 text-slate-500 dark:text-slate-400">Connect and launch using the provider's supported authentication flow.</p></div><button onClick={() => void refreshProvider()} disabled={busy || provider === "codex"} className="rounded-xl border border-slate-200 px-3 py-2 text-xs font-medium hover:bg-slate-50 disabled:opacity-40 dark:border-slate-700 dark:hover:bg-slate-800">Refresh</button></div>
          {provider === "codex" ? <div className="mt-4 rounded-xl bg-emerald-50 p-4 text-sm leading-6 text-emerald-800 dark:bg-emerald-950/30 dark:text-emerald-200">Codex account management remains available in the main Accounts panel. This workspace adds shared project context for Codex.</div> :
            <div className="mt-4 rounded-xl border border-slate-200 bg-slate-50 p-4 dark:border-slate-800 dark:bg-slate-950/60">
              <div className="flex items-center gap-2"><span className={`h-2.5 w-2.5 rounded-full ${nativeStatus?.installed ? "bg-emerald-500" : "bg-slate-400"}`}/><span className="text-sm font-semibold">{nativeStatus?.installed ? "Provider detected" : "Checking provider…"}</span><span className={`ml-auto text-xs font-medium ${statusTone}`}>{nativeStatus?.authenticated === true ? "Signed in" : nativeStatus?.authenticated === false ? "Not signed in" : "Account state unavailable"}</span></div>
              <p className="mt-2 text-xs leading-5 text-slate-600 dark:text-slate-300">{nativeStatus?.message ?? (isTauriRuntime() ? "Checking local installation…" : "Run this feature in the desktop application to access native provider tools.")}</p>
              {nativeStatus?.accountLabel && <p className="mt-2 text-xs font-medium text-slate-700 dark:text-slate-200">Account: {nativeStatus.accountLabel}</p>}
              {!isTauriRuntime() && <p className="mt-3 text-xs text-amber-700 dark:text-amber-300">Native account actions are disabled in browser preview.</p>}
            </div>}
          {isClaude && <div className="mt-4 space-y-3">
            <div className="flex items-center justify-between"><h4 className="text-sm font-semibold">Isolated account profiles</h4><span className="text-xs text-slate-500">{profiles.length} profiles</span></div>
            <div className="flex gap-2"><input value={profileName} onChange={e => setProfileName(e.target.value)} placeholder="New profile name (Personal, Work…)" className="workspace-input min-w-0 flex-1"/><button onClick={() => void createProfile()} disabled={!profileName.trim() || busy} className="workspace-primary whitespace-nowrap">Create</button></div>
            <div className="space-y-2">{profiles.length ? profiles.map(p => <div key={p.id} className={`flex items-center gap-2 rounded-xl border p-3 ${selectedProfile === p.id ? "border-indigo-300 bg-indigo-50/70 dark:border-indigo-800 dark:bg-indigo-950/30" : "border-slate-200 dark:border-slate-800"}`}><button onClick={() => { setSelectedProfile(p.id); void refreshProvider(provider, p.id); }} className="min-w-0 flex-1 text-left"><span className="block truncate text-sm font-medium">{p.name}</span><span className="block truncate text-[11px] text-slate-500">{p.id === "__default__" ? "Existing default CLI configuration" : "Dedicated isolated Claude config directory"}</span></button>{p.id !== "__default__" && <button onClick={() => { if (window.confirm("Delete this profile and its local Claude credentials? This cannot be undone.")) void deleteProfile(p.id); }} disabled={busy} title="Delete profile and its local credentials" className="rounded-lg px-2 py-1 text-xs text-slate-400 hover:bg-rose-50 hover:text-rose-600 dark:hover:bg-rose-950/30">Delete</button>}</div>) : <p className="rounded-xl border border-dashed border-slate-300 p-4 text-xs text-slate-500 dark:border-slate-700">Create a profile to sign in with a separate Claude Code account.</p>}</div>
            <div className="grid grid-cols-2 gap-2"><button onClick={() => void runNative("provider_connect")} disabled={!isTauriRuntime() || !selectedProfile || busy} className="workspace-primary">Connect / Sign in</button><button onClick={() => void runNative("provider_activate")} disabled={!isTauriRuntime() || !selectedProfile || busy} className="workspace-secondary">Launch profile</button></div>
            <button onClick={() => void runNative("provider_logout")} disabled={!isTauriRuntime() || !selectedProfile || busy} className="w-full rounded-xl border border-rose-200 px-3 py-2 text-xs font-medium text-rose-700 hover:bg-rose-50 disabled:opacity-40 dark:border-rose-900 dark:text-rose-300 dark:hover:bg-rose-950/30">Sign out selected profile</button>
            <p className="text-[11px] leading-5 text-slate-500">Each profile has its own Claude config directory via the official <code>CLAUDE_CONFIG_DIR</code> setting. Credentials remain local and are not uploaded or copied into FreeAIWorkspace.</p>
          </div>}
          {isAntigravity && <div className="mt-4 space-y-3">
            <button onClick={() => void runNative("provider_connect")} disabled={!isTauriRuntime() || busy || !nativeStatus?.installed} className="workspace-primary w-full">Open Antigravity / Connect Google account</button>
            <button onClick={() => void runNative("provider_activate")} disabled={!isTauriRuntime() || busy || !nativeStatus?.installed} className="workspace-secondary w-full">Open account settings to switch</button>
            <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs leading-5 text-amber-900 dark:border-amber-900/70 dark:bg-amber-950/30 dark:text-amber-200"><strong>Google authentication boundary:</strong> Antigravity currently keeps sign-in in Google's shared secure auth layer and does not expose a supported local API for listing account identities or switching between saved Google accounts. FreeAIWorkspace detects the installed app/CLI and opens its official sign-in/account controls; it does not scrape or alter keychain tokens. To switch, use Settings → Account → Manage, or run <code>/logout</code> in the Antigravity CLI, then sign in again.</div>
          </div>}
        </div>
        <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm dark:border-slate-800 dark:bg-slate-900"><h3 className="font-semibold">Workspace backup</h3><p className="mt-1 text-xs leading-5 text-slate-500 dark:text-slate-400">Export or import context and browser-managed profile labels for this provider. Native credentials are never included.</p><div className="mt-4 flex flex-wrap gap-2"><button onClick={exportData} className="workspace-secondary">Export workspace</button><label className="workspace-secondary cursor-pointer">Import workspace<input type="file" accept="application/json,.json" className="hidden" onChange={e => { void importData(e.target.files?.[0]); e.currentTarget.value = ""; }}/></label></div></div>
      </div>

      <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm dark:border-slate-800 dark:bg-slate-900">
        <div className="flex flex-wrap items-center justify-between gap-3"><div><p className="text-[11px] font-semibold uppercase tracking-[.16em] text-indigo-600 dark:text-indigo-300">Knowledge management</p><h3 className="mt-1 text-lg font-semibold">Project context library</h3><p className="mt-1 text-xs text-slate-500 dark:text-slate-400">Provider-specific notes, instructions and reusable project knowledge.</p></div><span className="rounded-full bg-indigo-50 px-3 py-1.5 text-xs font-semibold text-indigo-700 dark:bg-indigo-950 dark:text-indigo-300">{contexts.length} contexts</span></div>
        <div className="mt-5 space-y-2"><input value={project} onChange={e => setProject(e.target.value)} placeholder="Project name" className="workspace-input"/><input value={title} onChange={e => setTitle(e.target.value)} placeholder="Context title" className="workspace-input"/><textarea value={content} onChange={e => setContent(e.target.value)} placeholder="Project instructions, architecture decisions, references or reusable context…" rows={5} className="workspace-input resize-y"/><button onClick={addContext} disabled={!title.trim() || !content.trim()} className="workspace-primary">Save context</button></div>
        <div className="mt-5"><input value={search} onChange={e => setSearch(e.target.value)} placeholder="Search contexts…" className="workspace-input"/></div>
        <div className="mt-3 max-h-[520px] space-y-3 overflow-y-auto pr-1">{contexts.length === 0 ? <div className="rounded-xl border border-dashed border-slate-300 p-10 text-center dark:border-slate-700"><div className="text-2xl">✦</div><p className="mt-2 text-sm font-semibold">Your context library starts here</p><p className="mt-1 text-xs text-slate-500">Save project knowledge once and keep it organized by provider.</p></div> : contexts.map(item => <article key={item.id} className="rounded-xl border border-slate-100 p-4 dark:border-slate-800"><div className="flex items-start justify-between gap-3"><div className="min-w-0"><p className="text-[11px] font-semibold uppercase tracking-wide text-indigo-600 dark:text-indigo-300">{item.project}</p><h4 className="mt-1 break-words text-sm font-semibold">{item.title}</h4></div><button onClick={() => setStore(s => ({ ...s, contexts: s.contexts.filter(x => x.id !== item.id) }))} className="text-xs text-slate-400 hover:text-rose-600">Delete</button></div><p className="mt-2 whitespace-pre-wrap break-words text-xs leading-5 text-slate-600 dark:text-slate-300">{item.content}</p><p className="mt-3 text-[10px] text-slate-400">Updated {new Date(item.updatedAt).toLocaleString()}</p></article>)}</div>
      </div>
    </div>
    {notice && <p role="status" className="rounded-xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-800 dark:border-emerald-900 dark:bg-emerald-950/40 dark:text-emerald-200">{notice}</p>}
  </section>;
}
