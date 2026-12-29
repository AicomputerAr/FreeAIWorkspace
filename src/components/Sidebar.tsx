import { PROVIDERS, type ProviderId } from "../lib/providers";
import { ProviderTile } from "./ui";

export type View = ProviderId | "context";

interface SidebarProps {
  view: View;
  onNavigate: (view: View) => void;
  onOpenSettings: () => void;
  onToggleTheme: () => void;
  dark: boolean;
  macOs: boolean;
  onDrag: (event: React.MouseEvent<HTMLDivElement>) => void;
}

const item = "flex w-full items-center gap-3 rounded-xl px-2 py-2 text-left text-sm font-semibold transition-colors";
const idle = "text-gray-300 hover:bg-white/5 hover:text-white";
const current = "bg-white/10 text-white";

export function Sidebar({ view, onNavigate, onOpenSettings, onToggleTheme, dark, macOs, onDrag }: SidebarProps) {
  const icon = (path: string) => (
    <span className="flex h-8 w-8 shrink-0 items-center justify-center">
      <svg className="h-5 w-5" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d={path} />
      </svg>
    </span>
  );

  return (
    <nav aria-label="Main" className="flex w-16 shrink-0 flex-col border-r border-gray-800 bg-gray-900 p-2 text-white md:w-56 md:p-3 dark:bg-gray-950">
      <div onMouseDown={onDrag} className={`flex select-none items-center gap-3 px-2 pb-5 ${macOs ? "pt-9" : "pt-1"}`}>
        <img src="/logo.svg" alt="" className="pointer-events-none h-8 w-8 shrink-0" />
        <span className="pointer-events-none hidden text-sm font-extrabold leading-tight md:block">FreeAI<br />Workspace</span>
      </div>

      <div className="space-y-1">
        {Object.values(PROVIDERS).map((provider) => (
          <button key={provider.id} type="button" title={provider.name} aria-current={view === provider.id ? "page" : undefined} onClick={() => onNavigate(provider.id)} className={`${item} ${view === provider.id ? current : idle}`}>
            <ProviderTile provider={provider.id} />
            <span className="hidden md:block">{provider.name}</span>
          </button>
        ))}
      </div>

      <div className="my-3 border-t border-white/10" />
      <button type="button" title="Context" aria-current={view === "context" ? "page" : undefined} onClick={() => onNavigate("context")} className={`${item} ${view === "context" ? current : idle}`}>
        {icon("M4 5h16M4 10h16M4 15h10M4 20h7")}
        <span className="hidden md:block">Context</span>
      </button>

      <div className="mt-auto space-y-1">
        <button type="button" title={dark ? "Switch to light theme" : "Switch to dark theme"} onClick={onToggleTheme} className={`${item} ${idle}`}>
          {icon(dark ? "M12 4V2m0 20v-2M4 12H2m20 0h-2M6 6 4.5 4.5m15 15L18 18M6 18l-1.5 1.5m15-15L18 6M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0Z" : "M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5Z")}
          <span className="hidden md:block">{dark ? "Light theme" : "Dark theme"}</span>
        </button>
        <button type="button" title="Settings" onClick={onOpenSettings} className={`${item} ${idle}`}>
          {icon("M4 7h10m4 0h2M4 17h2m4 0h10M16 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4ZM8 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z")}
          <span className="hidden md:block">Settings</span>
        </button>
      </div>
    </nav>
  );
}
