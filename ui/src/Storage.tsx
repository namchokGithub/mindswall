import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Trash2 } from "lucide-react";
import { ConfirmDialog, type Confirmation } from "./ConfirmDialog";
import { RefreshButton } from "./RefreshButton";
import { useSnackbar } from "./Snackbar";
import { Spinner } from "./Spinner";
import { formatBytes } from "./formatBytes";

type Usage = { folder: string; files: number; bytes: number };

const LABELS: Record<string, string> = {
  thumbnails: "Thumbnails",
  previews: "Previews",
  collages: "Combined wallpapers",
  edits: "Edited images",
  solid: "Solid colors",
};

/** Settings > Storage: how much each cache holds, and a button to clear them. */
export function StorageSettings() {
  const { setError, setNotice } = useSnackbar("settings");
  const [usage, setUsage] = useState<Usage[] | null>(null);
  const [clearing, setClearing] = useState(false);
  const [confirm, setConfirm] = useState<Confirmation | null>(null);
  const load = useCallback(async () => {
    try { setUsage(await invoke<Usage[]>("cache_usage")); } catch (e) { setError(String(e)); }
  }, [setError]);
  useEffect(() => { load(); }, [load]);
  const total = usage?.reduce((sum, entry) => sum + entry.bytes, 0) ?? 0;
  async function clear() {
    setClearing(true);
    try { const freed = await invoke<number>("clear_cache"); setNotice(`Cache cleared. ${formatBytes(freed)} freed.`); await load(); }
    catch (e) { setError(String(e)); }
    finally { setClearing(false); }
  }
  return <>
    {confirm && <ConfirmDialog request={confirm} close={() => setConfirm(null)}/>}
    <div className="section-title utility-heading"><div><span className="eyebrow">STORAGE</span><h2>Cache</h2></div><RefreshButton label="Recount cache" onRefresh={load}/></div>
    <div className="panel settings-panel">
      <div className="setting-row"><div><strong>Cached images{usage && ` · ${formatBytes(total)}`}</strong>
        <small>{usage === null ? "Counting…" : usage.filter(entry => entry.files > 0).map(entry => `${LABELS[entry.folder] ?? entry.folder} ${formatBytes(entry.bytes)}`).join(" · ") || "Nothing cached."}</small>
        <small>Old files are removed automatically: thumbnails and previews not used for 30 days, and the oldest beyond each limit.</small></div>
        <button className="secondary" disabled={clearing || usage === null || total === 0} aria-busy={clearing} onClick={() => setConfirm({ title: "Clear the cache?", message: "Thumbnails, previews, and edited copies are deleted and made again when needed, so the Gallery may load slower at first. The wallpapers shown now and edited images in History are kept. Your original images are not touched.", confirm: "Clear cache", action: clear })}>{clearing ? <Spinner size="small"/> : <Trash2 size={14}/>} Clear cache</button>
      </div>
    </div>
  </>;
}
