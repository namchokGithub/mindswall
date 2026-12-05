import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Heart } from "lucide-react";
import { GalleryPreview } from "./GalleryPreview";
import { monitorLabel, useMonitors, type MonitorName } from "./Monitors";
import { PathCopy } from "./PathCopy";
import { Select } from "./Select";
import { useSnackbar } from "./Snackbar";
import { LoadingBlock } from "./Spinner";
import { Thumbnail } from "./Utilities";
import { formatBytes } from "./formatBytes";
import { useFavorites, type Favorite } from "./useFavorites";

type Kind = "all" | "single" | "combined";

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
const folderOf = (path: string) => path.replace(/[\\/][^\\/]*$/, "");

/** Favorites: single images and saved combined wallpapers to apply again. */
export function FavoritesPage({ names, busy }: { names: MonitorName[]; busy: boolean }) {
  const { list, changed } = useFavorites();
  const { setError, setNotice } = useSnackbar("favorites");
  const { monitors } = useMonitors();
  const [kind, setKind] = useState<Kind>("all");
  // "" applies to every monitor.
  const [target, setTarget] = useState("");
  const [working, setWorking] = useState(false);
  const [selected, setSelected] = useState<Favorite | null>(null);
  const copied = (ok: boolean) => ok ? setNotice("Folder path copied.") : setError("Could not copy the folder path.");
  async function run(action: () => Promise<void>, notice: string) {
    setWorking(true);
    try { await action(); setNotice(notice); } catch (e) { setError(String(e)); } finally { setWorking(false); changed(); }
  }
  const entries = list?.entries.filter(entry => kind === "all" || (kind === "combined") === Boolean(entry.combined?.length)) ?? [];
  return <>
    {selected && <GalleryPreview key={selected.id} path={selected.path} combined={selected.combined} close={() => setSelected(null)}/>}
    <div className="section-title"><div><span className="eyebrow">YOUR FAVORITES</span><h2>Favorite wallpapers {list && <span className="count-pill">{list.entries.length} / {list.limit}</span>}</h2></div>
      <div className="history-tools">{monitors.length > 1 && <Select label="Apply to" value={target} onChange={setTarget} options={[{ value: "", label: "All monitors" }, ...monitors.map(monitor => ({ value: monitor.id, label: monitorLabel(monitor.id, monitors, names) }))]}/>}</div></div>
    <div className="gallery-toolbar"><div className="gallery-views" role="group" aria-label="Favorites to show">{([["all", "All"], ["single", "Single images"], ["combined", "Combined"]] as const).map(([value, label]) => <button key={value} className="secondary" aria-pressed={kind === value} onClick={() => setKind(value)}>{label}</button>)}</div>
      {list && list.bytes > 0 && <small className="favorites-size">Saved combined wallpapers: {formatBytes(list.bytes)}</small>}</div>
    {list === null ? <div className="panel empty"><LoadingBlock label="Loading favorites"/></div> : entries.length === 0 ? <div className="panel empty"><div className="empty-icon"><Heart size={25}/></div><h3>{list.entries.length === 0 ? "No favorites yet." : "No favorites of this kind."}</h3><p>Select the heart on Overview, in the Gallery, or in History, use the tray, or set a shortcut in Settings.</p></div> :
      <div className="gallery-grid gallery-grid--large">{entries.map(entry => <article className="gallery-card" key={entry.id}>
        {entry.available ? <button type="button" className="gallery-thumb gallery-preview-button" aria-label={`Preview ${fileName(entry.path)}`} onClick={() => setSelected(entry)}><Thumbnail path={entry.wallpaper} source="favorite_thumbnail"/></button> : <div className="gallery-thumb"><div className="thumbnail-placeholder">Missing</div></div>}
        <div className="gallery-body"><strong className="selectable" title={fileName(entry.path)}>{fileName(entry.path)}{entry.combined?.length ? <span className="combined-badge">+{entry.combined.length}</span> : null}</strong>
          <PathCopy path={folderOf(entry.path)} copied={copied}/>
          <small className="favorite-added">{entry.available ? `Added ${new Date(entry.added * 1000).toLocaleDateString()}` : "The image was moved or deleted."}</small>
          <div className="gallery-actions"><button disabled={busy || working || !entry.available} onClick={() => run(() => invoke("apply_favorite", { id: entry.id, monitor: target || null }), "Wallpaper changed.")}>Set wallpaper</button><button disabled={busy || working} onClick={() => run(() => invoke("remove_favorite", { id: entry.id }), "Removed from favorites.")}>Remove</button></div>
        </div></article>)}</div>}
    <p className="footnote">Up to {list?.limit ?? 500} favorites. A combined wallpaper is saved as one image, so it stays after the cache is cleared. The shortcut and the tray item add or remove the wallpaper on the monitor under the mouse pointer.</p>
  </>;
}

/** A heart that adds a wallpaper to favorites or removes it. */
export function FavoriteButton({ active, disabled, onToggle, label, className = "icon-button" }: { active: boolean; disabled?: boolean; onToggle: () => void; label: string; className?: string }) {
  return <button type="button" className={`${className} favorite-button${active ? " active" : ""}`} disabled={disabled} aria-pressed={active} aria-label={active ? `Remove ${label} from favorites` : `Add ${label} to favorites`} title={active ? "Remove from favorites" : "Add to favorites"} onClick={onToggle}><Heart size={15} fill={active ? "currentColor" : "none"}/></button>;
}
