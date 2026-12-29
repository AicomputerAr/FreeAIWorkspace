import { useCallback, useEffect, useState } from "react";
import { invokeBackend, isTauriRuntime } from "../lib/platform";
import { PROVIDERS, type ProviderOverview, type ProviderProfile } from "../lib/providers";
import { Dialog, field, primaryButton, ProviderTile, quietButton } from "./ui";

type Provider = "claude" | "antigravity";
type Pending =
  | { kind: "add" }
  | { kind: "delete"; profile: ProviderProfile }
  | { kind: "rename"; profile: ProviderProfile }
  | { kind: "running"; retry: () => Promise<void> };

const COPY: Record<Provider, { intro: string; signIn: string; command: string; tool: string }> = {
  claude: {
    intro: "Keep several Claude Code logins on this computer and switch between them. Settings, history and MCP servers stay where they are.",
    signIn: "Run Claude Code in a terminal and sign in with /login.",
    command: "claude",
    tool: "Claude Code",
  },
  antigravity: {
    intro: "Keep several Google accounts for the Antigravity app and the agy CLI, and switch between them.",
    signIn: "Sign in from the Antigravity app, or run the agy CLI and sign in there.",
    command: "agy",
    tool: "Antigravity",
  },
};

const message = (error: unknown) => (error instanceof Error ? error.message : String(error));

export function ProviderPage({ provider }: { provider: Provider }) {
  const [data, setData] = useState<ProviderOverview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [name, setName] = useState("");
  const [pending, setPending] = useState<Pending | null>(null);
  const meta = PROVIDERS[provider];
  const copy = COPY[provider];

  const load = useCallback(async () => {
    try {
      setData(await invokeBackend<ProviderOverview>("get_provider_overview", { provider }));
    } catch (err) {
      setError(message(err));
    }
  }, [provider]);

  useEffect(() => {
    void load();
    // Logins happen outside the app, so re-check when the window regains focus.
    const refresh = () => void load();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [load]);

  const run = async (action: (force: boolean) => Promise<unknown>, done: string, force = false) => {
    setBusy(true);
    setError(null);
    setNotice(null);
    setPending(null);
    try {
      await action(force);
      setNotice(done);
    } catch (err) {
      if (message(err) === "CLI_RUNNING") {
        setPending({ kind: "running", retry: () => run(action, done, true) });
      } else {
        setError(message(err));
      }
    } finally {
      await load();
      setBusy(false);
    }
  };

  const save = () =>
    run(async () => {
      await invokeBackend("capture_provider_profile", { provider, name });
      setName("");
    }, "Account saved.");

  const switchTo = (profile: ProviderProfile) =>
    run(
      (force) => invokeBackend("switch_provider_profile", { provider, profileId: profile.id, force }),
      `Switched to ${profile.name}. Restart ${copy.tool} to use it.`,
    );

  if (!isTauriRuntime()) {
    return <p className="p-8 text-sm text-gray-500">{meta.name} accounts are managed in the desktop app only.</p>;
  }

  const running = data?.running.ide ? "The Antigravity app is running. Close it before switching accounts." : data?.running.cli ? `${copy.tool} is running. Close it before switching accounts.` : null;

  return (
    <div className="mx-auto max-w-4xl px-6 py-6">
      <header className="flex flex-wrap items-start justify-between gap-4">
        <div className="flex min-w-0 flex-1 items-start gap-3">
          <ProviderTile provider={provider} className="h-11 w-11 text-sm" />
          <div>
            <h1 className="text-2xl font-extrabold tracking-tight">{meta.name}</h1>
            <p className="mt-1 max-w-xl text-sm text-gray-500 dark:text-gray-400">{copy.intro}</p>
          </div>
        </div>
        <button type="button" className={quietButton} disabled={busy || !data?.signed_in} onClick={() => setPending({ kind: "add" })}>
          Add another account
        </button>
      </header>

      <div aria-live="polite" className="mt-5 space-y-3">
        {running && <p className="rounded-xl bg-amber-50 px-4 py-3 text-sm text-amber-800 dark:bg-amber-900/30 dark:text-amber-200">{running}</p>}
        {error && <p role="alert" className="rounded-xl bg-red-50 px-4 py-3 text-sm text-red-700 dark:bg-red-900/30 dark:text-red-200">{error}</p>}
        {notice && <p className="rounded-xl bg-emerald-50 px-4 py-3 text-sm text-emerald-800 dark:bg-emerald-900/30 dark:text-emerald-200">{notice}</p>}
      </div>

      {data?.signed_in && !data.saved && (
        <form
          className="mt-5 rounded-2xl border-2 border-dashed border-gray-300 p-4 dark:border-gray-700"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <p className="text-sm font-semibold">
            The account signed in now{data.email ? ` (${data.email})` : ""} is not saved yet.
          </p>
          <div className="mt-3 flex flex-wrap gap-2">
            <input aria-label="Account name" className={`${field} max-w-xs flex-1`} placeholder="Name it, for example Work" value={name} onChange={(event) => setName(event.target.value)} />
            <button type="submit" className={primaryButton} disabled={busy || !name.trim()}>Save account</button>
          </div>
        </form>
      )}

      {!data && !error && <p className="mt-10 text-sm text-gray-500">Checking this computer…</p>}

      {data && data.profiles.length === 0 && (
        <section className="mt-6 rounded-2xl border border-gray-200 bg-white p-6 dark:border-gray-800 dark:bg-gray-900">
          <h2 className="font-bold">Add your first account</h2>
          <ol className="mt-3 list-decimal space-y-2 pl-5 text-sm text-gray-600 dark:text-gray-300">
            <li>{copy.signIn} <code className="rounded bg-gray-100 px-1.5 py-0.5 dark:bg-gray-800">{copy.command}</code></li>
            <li>Come back here and save the account with a name.</li>
            <li>Choose “Add another account” and repeat for the next one. Do not use the tool's own sign-out, which can revoke the saved login.</li>
          </ol>
        </section>
      )}

      <ul className="mt-6 space-y-3">
        {data?.profiles.map((profile) => (
          <li key={profile.id} className={`relative flex flex-wrap items-center gap-4 overflow-hidden rounded-2xl border bg-white p-4 pl-6 dark:bg-gray-900 ${profile.is_active ? "border-gray-300 shadow-md dark:border-gray-600" : "border-gray-200 dark:border-gray-800"}`}>
            {profile.is_active && <span aria-hidden="true" className={`absolute inset-y-0 left-0 w-1.5 ${meta.bar}`} />}
            <div className="min-w-48 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <h3 className="truncate font-bold">{profile.name}</h3>
                {profile.plan && <span className="rounded-full bg-gray-100 px-2 py-0.5 text-xs font-semibold capitalize dark:bg-gray-800">{profile.plan}</span>}
                {provider === "antigravity" && profile.clients.map((client) => (
                  <span key={client} className="rounded-full border border-gray-200 px-2 py-0.5 text-xs dark:border-gray-700">{client === "ide" ? "App" : "CLI"}</span>
                ))}
              </div>
              <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
                {profile.email ?? `Saved ${new Date(profile.created_at).toLocaleDateString()}`}
              </p>
            </div>
            <div className="flex items-center gap-2">
              {profile.is_active ? (
                <span className="px-3 text-sm font-bold text-emerald-600 dark:text-emerald-400">In use</span>
              ) : (
                <button type="button" className={primaryButton} disabled={busy} onClick={() => void switchTo(profile)}>Switch</button>
              )}
              <button type="button" className={quietButton} disabled={busy} onClick={() => { setName(profile.name); setPending({ kind: "rename", profile }); }}>Rename</button>
              <button type="button" className={quietButton} disabled={busy} onClick={() => setPending({ kind: "delete", profile })}>Remove</button>
            </div>
          </li>
        ))}
      </ul>

      {pending && (
        <Dialog
          title={pending.kind === "add" ? "Add another account" : pending.kind === "delete" ? `Remove ${pending.profile.name}?` : pending.kind === "rename" ? "Rename account" : `${copy.tool} is running`}
          onClose={() => { setPending(null); setName(""); }}
        >
          {pending.kind === "add" && <p>The current login is saved, then cleared from this computer without being revoked. Sign in to {copy.tool} with the other account, then come back and save it.</p>}
          {pending.kind === "delete" && <p>This deletes the saved copy only. A login that is currently in use keeps working.</p>}
          {pending.kind === "running" && <p>A running session can overwrite the login you switch to. Close it first, or continue if you are sure it is idle.</p>}
          {pending.kind === "rename" && <input aria-label="New name" autoFocus className={field} value={name} onChange={(event) => setName(event.target.value)} />}
          <div className="flex justify-end gap-2">
            <button type="button" className={quietButton} onClick={() => { setPending(null); setName(""); }}>Cancel</button>
            <button
              type="button"
              className={primaryButton}
              disabled={pending.kind === "rename" && !name.trim()}
              onClick={() => {
                if (pending.kind === "add") void run((force) => invokeBackend("sign_out_provider", { provider, force }), `Signed out locally. Sign in to ${copy.tool} with the next account.`);
                else if (pending.kind === "delete") void run(() => invokeBackend("delete_provider_profile", { profileId: pending.profile.id }), "Account removed.");
                else if (pending.kind === "rename") void run(() => invokeBackend("rename_provider_profile", { profileId: pending.profile.id, name }), "Account renamed.").then(() => setName(""));
                else void pending.retry();
              }}
            >
              {pending.kind === "add" ? "Save and sign out" : pending.kind === "delete" ? "Remove account" : pending.kind === "rename" ? "Rename" : "Continue anyway"}
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
