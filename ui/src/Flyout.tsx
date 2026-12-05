import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import { ChartColumn, ExternalLink, Heart, LayoutGrid, Monitor, Pause, Play, Settings, Shuffle, SkipBack, SkipForward } from "lucide-react";
import logo from "./assets/mindswall.png";
import { FIT_MODES, INTERVALS, formatInterval } from "./SettingControls";
import { Spinner } from "./Spinner";
import { applyTheme, type ThemeSetting } from "./theme";
import { formatCountdown } from "./formatDuration";
import { useFavorites } from "./useFavorites";
import { useLoadedImage } from "./useLoadedImage";

type FlyoutConfig = {
  theme: ThemeSetting;
  shuffle: boolean;
  interval_seconds: number;
  fit_mode: string;
  collage: { enabled: boolean };
  folders: { enabled: boolean }[];
} & Record<string, unknown>;
type Status = { state: string; current: string | null; display: string | null; combined: string[]; next_change_secs: number | null; paused_reason?: string | null };

const fileName = (path: string) => path.split(/[\\/]/).pop() || path;
const title = (mode: string) => mode[0].toUpperCase() + mode.slice(1);

/** The panel the tray icon opens with a left click. Escape or a click outside closes it. */
export function Flyout() {
  const [config, setConfig] = useState<FlyoutConfig | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [remaining, setRemaining] = useState<number | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [shown, setShown] = useState(0);
  const [fitOpen, setFitOpen] = useState(false);
  const [interval, setIntervalDraft] = useState<number | null>(null);
  const { isFavorite, toggle } = useFavorites();
  const loadStatus = useCallback(async () => {
    try { setStatus(await invoke<Status>("overview_status")); }
    catch { setStatus({ state: "stopped", current: null, display: null, combined: [], next_change_secs: null }); }
  }, []);
  const loadConfig = useCallback(async () => {
    try { setConfig(await invoke<FlyoutConfig>("get_config")); } catch (e) { setError(String(e)); }
  }, []);
  useEffect(() => {
    document.documentElement.classList.add("flyout-page");
    loadConfig(); loadStatus();
    const disposers: (() => void)[] = []; let active = true;
    const keep = (dispose: () => void) => { if (active) disposers.push(dispose); else dispose(); };
    listen("flyout-shown", () => { setShown(count => count + 1); setError(""); setFitOpen(false); loadConfig(); loadStatus(); }).then(keep).catch(() => {});
    listen("slideshow-changed", () => { loadStatus(); }).then(keep).catch(() => {});
    listen("config-changed", () => { loadConfig(); }).then(keep).catch(() => {});
    const close = (event: KeyboardEvent) => { if (event.key === "Escape") invoke("hide_flyout").catch(() => {}); };
    window.addEventListener("keydown", close);
    return () => { active = false; disposers.forEach(dispose => dispose()); window.removeEventListener("keydown", close); };
  }, [loadConfig, loadStatus]);
  useEffect(() => applyTheme(config?.theme ?? "system"), [config?.theme]);
  // Count down locally between status updates.
  useEffect(() => {
    const started = Date.now();
    const total = status?.state === "running" ? status.next_change_secs : null;
    setRemaining(total);
    if (total === null || total === undefined) return;
    const timer = window.setInterval(() => {
      const left = total - Math.floor((Date.now() - started) / 1000);
      setRemaining(Math.max(0, left));
      if (left < -2) loadStatus();
    }, 1000);
    return () => window.clearInterval(timer);
  }, [status, loadStatus]);

  async function act(action: string) {
    setBusy(true); setError("");
    try { await invoke("control", { action }); await loadStatus(); } catch (e) { setError(String(e)); } finally { setBusy(false); }
  }
  async function save(next: FlyoutConfig) {
    setConfig(next); setError("");
    try { await invoke("save_config", { config: next }); await emit("config-changed"); await loadStatus(); }
    catch (e) { setError(String(e)); loadConfig(); }
  }
  // The rotation slider saves once it stops moving.
  const pending = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (interval === null || !config || interval === config.interval_seconds) return;
    pending.current = window.setTimeout(() => { save({ ...config, interval_seconds: interval }); setIntervalDraft(null); }, 500);
    return () => window.clearTimeout(pending.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [interval]);

  const current = status?.current ?? "";
  const preview = status?.display || current;
  const { src, loading } = useLoadedImage(preview, preview ? () => invoke<ArrayBuffer>("current_preview", { path: preview }) : null);
  const open = (page: string) => invoke("open_main_page", { page }).catch(e => setError(String(e)));
  const running = status?.state === "running";
  const stopped = !status || status.state === "stopped";
  const values = config ? (INTERVALS.includes(config.interval_seconds) ? INTERVALS : [...INTERVALS, config.interval_seconds].sort((a, b) => a - b)) : INTERVALS;
  const shownInterval = interval ?? config?.interval_seconds ?? 600;
  const favorite = current ? isFavorite(current, status?.combined ?? []) : false;
  const subtitle = stopped ? (config?.folders.some(folder => folder.enabled) ? "Starting…" : "Add a folder to begin.") : !running ? (status?.paused_reason ? "Paused: wallpaper changed in Windows" : "Paused") : remaining !== null ? `Next change in ${formatCountdown(remaining)}` : "Playing";

  return <div className="flyout" key={shown}>
    <header className="flyout-header">
      <img src={logo} alt="" draggable={false}/><strong>MindsWall</strong>
      <button className="flyout-icon" aria-label="Open settings" title="Settings" onClick={() => open("settings")}><Settings size={16}/></button>
    </header>
    <div className="flyout-preview">
      {src ? <img src={src} alt=""/> : <div className="flyout-preview-empty">{loading ? <Spinner size="small" label="Loading preview"/> : "No wallpaper yet"}</div>}
      {status && status.combined.length > 0 && <span className="combined-badge">+{status.combined.length}</span>}
    </div>
    <div className="flyout-title">
      <div><strong title={current ? fileName(current) : undefined}>{current ? fileName(current) : "Current wallpaper"}</strong><small aria-live="polite">{subtitle}</small></div>
      <button className={`flyout-icon favorite-button${favorite ? " active" : ""}`} disabled={!current} aria-pressed={favorite} aria-label={favorite ? "Remove from favorites" : "Add to favorites"} title={favorite ? "Remove from favorites" : "Add to favorites"} onClick={() => toggle(current, status?.combined ?? []).catch(e => setError(String(e)))}><Heart size={17} fill={favorite ? "currentColor" : "none"}/></button>
    </div>
    <div className="flyout-grid">
      <button disabled={busy || stopped} onClick={() => act("previous")}><SkipBack size={18}/>Previous</button>
      <button disabled={busy || stopped} onClick={() => act(running ? "pause" : "resume")}>{running ? <Pause size={18}/> : <Play size={18}/>}{running ? "Pause" : "Resume"}</button>
      <button disabled={busy || stopped} onClick={() => act("next")}><SkipForward size={18}/>Next</button>
      <button className={config?.shuffle ? "on" : ""} aria-pressed={config?.shuffle ?? false} disabled={!config} onClick={() => config && save({ ...config, shuffle: !config.shuffle })}><Shuffle size={18}/>Shuffle</button>
      <button className={fitOpen ? "on" : ""} aria-expanded={fitOpen} disabled={!config} onClick={() => setFitOpen(open => !open)}><Monitor size={18}/>{config ? title(config.fit_mode) : "Display"}</button>
      <button className={config?.collage.enabled ? "on" : ""} aria-pressed={config?.collage.enabled ?? false} disabled={!config} onClick={() => config && save({ ...config, collage: { ...config.collage, enabled: !config.collage.enabled } })}><LayoutGrid size={18}/>Combine</button>
    </div>
    {fitOpen && config && <div className="flyout-fit" role="group" aria-label="Wallpaper fit mode">{FIT_MODES.map(mode => <button key={mode} aria-pressed={config.fit_mode === mode} onClick={() => { save({ ...config, fit_mode: mode }); setFitOpen(false); }}>{title(mode)}</button>)}</div>}
    <div className="flyout-rotation">
      <div><span id="flyout-rotation">Change picture every</span><strong>{formatInterval(shownInterval)}</strong></div>
      <input type="range" aria-labelledby="flyout-rotation" aria-valuetext={formatInterval(shownInterval)} min={0} max={values.length - 1} step={1} disabled={!config}
        value={Math.max(0, values.indexOf(shownInterval))} onChange={event => setIntervalDraft(values[Number(event.target.value)])}/>
    </div>
    {error && <p className="flyout-error" role="alert">{error}</p>}
    <footer className="flyout-footer">
      <button onClick={() => open("statistics")}><ChartColumn size={15}/>Statistics</button>
      <button onClick={() => open("overview")}><ExternalLink size={15}/>Open MindsWall</button>
    </footer>
  </div>;
}
