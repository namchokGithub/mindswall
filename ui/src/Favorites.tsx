import { useEffect, useId, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronDown, Heart } from "lucide-react";
import { GalleryPreview } from "./GalleryPreview";
import { monitorLabel, useMonitors, type Monitor, type MonitorName } from "./Monitors";
import { PathCopy } from "./PathCopy";
import { useSnackbar } from "./Snackbar";
import { LoadingBlock } from "./Spinner";
import { Thumbnail } from "./Utilities";
import { formatBytes } from "./formatBytes";
import { useFavorites, type Favorite } from "./useFavorites";

type Kind = "all" | "single" | "combined";
type ApplyTarget = { monitor: string | null; label: string; primary?: boolean };

const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
const folderOf = (path: string) => path.replace(/[\\/][^\\/]*$/, "");

/** Applies immediately on a single monitor, or opens a monitor picker when multiple monitors are connected. */
function ApplyButton({ monitors, names, disabled, onApply }: {
  monitors: Monitor[];
  names: MonitorName[];
  disabled: boolean;
  onApply: (monitor: string | null, label: string) => void;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [style, setStyle] = useState<CSSProperties>({});
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLUListElement>(null);

  const targets: ApplyTarget[] = [
    { monitor: null, label: "All monitors" },
    ...monitors.map(monitor => ({ monitor: monitor.id, label: monitorLabel(monitor.id, monitors, names), primary: monitor.primary })),
  ];

  useEffect(() => {
    if (!open) return;
    const onMouseDown = (event: MouseEvent) => {
      const target = event.target as Node;
      if (!button.current?.contains(target) && !menu.current?.contains(target)) setOpen(false);
    };
    const dismiss = () => setOpen(false);
    document.addEventListener("mousedown", onMouseDown);
    window.addEventListener("scroll", dismiss, true);
    window.addEventListener("resize", dismiss);
    return () => {
      document.removeEventListener("mousedown", onMouseDown);
      window.removeEventListener("scroll", dismiss, true);
      window.removeEventListener("resize", dismiss);
    };
  }, [open]);
  useEffect(() => { if (disabled) setOpen(false); }, [disabled]);

  if (monitors.length <= 1) {
    return <button type="button" disabled={disabled} onClick={() => onApply(null, "")}>Set wallpaper</button>;
  }

  function show() {
    if (disabled) return;
    const rect = button.current?.getBoundingClientRect();
    if (rect) {
      const menuHeight = Math.min(264, targets.length * 34 + 8);
      const upward = window.innerHeight - rect.bottom < menuHeight + 8 && rect.top > window.innerHeight - rect.bottom;
      const left = Math.max(8, Math.min(rect.left, window.innerWidth - 200));
      setStyle(upward ? { left, bottom: window.innerHeight - rect.top + 4, top: "auto" } : { left, top: rect.bottom + 4 });
    }
    setActive(0);
    setOpen(true);
  }

  function choose(index: number) {
    const target = targets[index];
    setOpen(false);
    button.current?.focus();
    if (target) onApply(target.monitor, target.label);
  }

  function onKeyDown(event: KeyboardEvent) {
    if (!open) {
      if (["ArrowDown", "ArrowUp"].includes(event.key)) { event.preventDefault(); show(); }
      return;
    }
    const last = targets.length - 1;
    if (event.key === "ArrowDown") { event.preventDefault(); setActive(current => Math.min(last, current + 1)); }
    else if (event.key === "ArrowUp") { event.preventDefault(); setActive(current => Math.max(0, current - 1)); }
    else if (event.key === "Home") { event.preventDefault(); setActive(0); }
    else if (event.key === "End") { event.preventDefault(); setActive(last); }
    else if (event.key === "Enter" || event.key === " ") { event.preventDefault(); choose(active); }
    else if (event.key === "Escape") { event.preventDefault(); setOpen(false); }
    else if (event.key === "Tab") setOpen(false);
  }

  return <>
    <button type="button" ref={button} className="favorite-apply-button" aria-haspopup="menu" aria-expanded={open} aria-controls={`${id}-menu`} disabled={disabled} onClick={() => open ? setOpen(false) : show()} onKeyDown={onKeyDown}>
      Set wallpaper <ChevronDown size={13} aria-hidden="true"/>
    </button>
    {open && <ul ref={menu} id={`${id}-menu`} className="select-menu favorite-apply-menu" role="menu" aria-label="Choose monitor" style={style}>
      {targets.map((target, index) => <li key={target.monitor ?? "all"} role="menuitem" className={index === active ? "active" : undefined} onMouseEnter={() => setActive(index)} onMouseDown={event => event.preventDefault()} onClick={() => choose(index)}>
        <span>{target.label}</span>{target.primary && <small className="favorite-apply-primary">Primary</small>}
      </li>)}
    </ul>}
  </>;
}

/** Favorites: single images and saved combined wallpapers to apply again. */
export function FavoritesPage({ names, busy }: { names: MonitorName[]; busy: boolean }) {
  const { list, changed } = useFavorites();
  const { setError, setNotice } = useSnackbar("favorites");
  const { monitors } = useMonitors();
  const [kind, setKind] = useState<Kind>("all");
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
    <div className="section-title"><div><span className="eyebrow">YOUR FAVORITES</span><h2>Favorite wallpapers {list && <span className="count-pill">{list.entries.length} / {list.limit}</span>}</h2></div></div>
    <div className="gallery-toolbar"><div className="gallery-views" role="group" aria-label="Favorites to show">{([["all", "All"], ["single", "Single images"], ["combined", "Combined"]] as const).map(([value, label]) => <button key={value} className="secondary" aria-pressed={kind === value} onClick={() => setKind(value)}>{label}</button>)}</div>
      {list && list.bytes > 0 && <small className="favorites-size">Saved combined wallpapers: {formatBytes(list.bytes)}</small>}</div>
    {list === null ? <div className="panel empty"><LoadingBlock label="Loading favorites"/></div> : entries.length === 0 ? <div className="panel empty"><div className="empty-icon"><Heart size={25}/></div><h3>{list.entries.length === 0 ? "No favorites yet." : "No favorites of this kind."}</h3><p>Select the heart on Overview, in the Gallery, or in History, use the tray, or set a shortcut in Settings.</p></div> :
      <div className="gallery-grid gallery-grid--large">{entries.map(entry => <article className="gallery-card" key={entry.id}>
        {entry.available ? <button type="button" className="gallery-thumb gallery-preview-button" aria-label={`Preview ${fileName(entry.path)}`} onClick={() => setSelected(entry)}><Thumbnail path={entry.wallpaper} source="favorite_thumbnail"/></button> : <div className="gallery-thumb"><div className="thumbnail-placeholder">Missing</div></div>}
        <div className="gallery-body"><strong className="selectable" title={fileName(entry.path)}>{fileName(entry.path)}{entry.combined?.length ? <span className="combined-badge">+{entry.combined.length}</span> : null}</strong>
          <PathCopy path={folderOf(entry.path)} copied={copied}/>
          <small className="favorite-added">{entry.available ? `Added ${new Date(entry.added * 1000).toLocaleDateString()}` : "The image was moved or deleted."}</small>
          <div className="gallery-actions"><ApplyButton monitors={monitors} names={names} disabled={busy || working || !entry.available} onApply={(monitor, label) => run(() => invoke("apply_favorite", { id: entry.id, monitor }), monitor ? `Wallpaper changed on ${label}.` : "Wallpaper changed.")}/><button type="button" disabled={busy || working} onClick={() => run(() => invoke("remove_favorite", { id: entry.id }), "Removed from favorites.")}>Remove</button></div>
        </div></article>)}</div>}
    <p className="footnote">Up to {list?.limit ?? 500} favorites. A combined wallpaper is saved as one image, so it stays after the cache is cleared. The shortcut and the tray item add or remove the wallpaper on the monitor under the mouse pointer.</p>
  </>;
}

/** A heart that adds a wallpaper to favorites or removes it. */
export function FavoriteButton({ active, disabled, onToggle, label, className = "icon-button" }: { active: boolean; disabled?: boolean; onToggle: () => void; label: string; className?: string }) {
  return <button type="button" className={`${className} favorite-button${active ? " active" : ""}`} disabled={disabled} aria-pressed={active} aria-label={active ? `Remove ${label} from favorites` : `Add ${label} to favorites`} title={active ? "Remove from favorites" : "Add to favorites"} onClick={onToggle}><Heart size={15} fill={active ? "currentColor" : "none"}/></button>;
}
