import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Clock, FolderOpen, Images, RefreshCw, Trash2 } from "lucide-react";
import { ConfirmDialog, type Confirmation } from "./ConfirmDialog";
import { monitorLabel, useMonitors, type MonitorName } from "./Monitors";
import { PathCopy } from "./PathCopy";
import { RefreshButton } from "./RefreshButton";
import { useSnackbar } from "./Snackbar";
import { LoadingBlock, Spinner } from "./Spinner";
import { formatBytes } from "./formatBytes";
import { formatDuration } from "./formatDuration";

type Bucket = { label: string; changes: number; runtime_secs: number };
type ImageRow = { path: string; shown: number; secs: number };
type Report = {
  enabled: boolean;
  days: number | null;
  runtime_secs: number;
  window_secs: number;
  changes: number;
  manual: number;
  session_secs: number;
  launches: number;
  first_launch: number;
  longest_session_secs: number;
  unique: number;
  activity: Bucket[];
  most_shown: ImageRow[];
  longest_shown: ImageRow[];
  monitors: { monitor: string; changes: number; secs: number }[];
  combined: number;
  layouts: { layout: string; count: number; average_ms: number }[];
};
type Share = { name: string; count: number };
type Library = {
  images: number;
  folders: number;
  bytes: number;
  formats: Share[];
  resolutions: Share[];
  orientations: Share[];
  largest: { path: string; bytes: number } | null;
  never_shown: number;
  top_folders: { path: string; shown: number }[];
};
type Usage = { folder: string; files: number; bytes: number };

const RANGES: { days: number | null; label: string }[] = [
  { days: 7, label: "7 days" },
  { days: 30, label: "30 days" },
  { days: null, label: "All time" },
];

const number = (value: number) => value.toLocaleString();
const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;
const folderOf = (path: string) => path.replace(/[\\/][^\\/]*$/, "");
const times = (count: number) => `${number(count)} ${count === 1 ? "time" : "times"}`;

/** A bar label: the weekday for a week, the day for a month, the month for all time. */
function bucketLabel(label: string, days: number | null) {
  if (label.length === 7) {
    const [year, month] = label.split("-").map(Number);
    return new Date(year, month - 1, 1).toLocaleDateString(undefined, { month: "short" });
  }
  const [year, month, day] = label.split("-").map(Number);
  const date = new Date(year, month - 1, day);
  return days !== null && days <= 7 ? date.toLocaleDateString(undefined, { weekday: "short" }) : String(day);
}

function Card({ icon: Icon, title, value, detail }: { icon: typeof Clock; title: string; value: string; detail: string }) {
  return <div className="stat-card"><Icon size={16}/><span>{title}</span><strong>{value}</strong><small>{detail}</small></div>;
}

function Activity({ buckets, days }: { buckets: Bucket[]; days: number | null }) {
  const top = Math.max(1, ...buckets.map(bucket => bucket.changes));
  return <div className="stat-chart" role="img" aria-label="Wallpaper changes over time">
    {buckets.map(bucket => <div className="stat-bar" key={bucket.label} title={`${bucket.label}: ${times(bucket.changes)} changed · ${formatDuration(bucket.runtime_secs)} running`}>
      <div className="stat-bar-track"><div style={{ height: `${(bucket.changes / top) * 100}%` }}/></div>
      <small>{bucketLabel(bucket.label, days)}</small>
    </div>)}
  </div>;
}

function Shares({ title, shares, total }: { title: string; shares: Share[]; total: number }) {
  return <div className="stat-shares"><strong>{title}</strong>{shares.map(share => <div className="stat-share" key={share.name}>
    <span>{share.name}</span><div className="stat-meter"><div style={{ width: `${total ? (share.count / total) * 100 : 0}%` }}/></div><small>{number(share.count)} · {total ? Math.round((share.count / total) * 100) : 0}%</small>
  </div>)}</div>;
}

function ImageList({ rows, value, copied }: { rows: ImageRow[]; value: (row: ImageRow) => number; copied: (ok: boolean) => void }) {
  const top = Math.max(1, ...rows.map(value));
  return <>{rows.map(row => <div className="stat-image" key={row.path}>
    <div className="stat-image-name"><strong className="selectable" title={fileName(row.path)}>{fileName(row.path)}</strong><span>{formatDuration(row.secs)}</span></div>
    <div className="stat-meter"><div style={{ width: `${(value(row) / top) * 100}%` }}/></div>
    <div className="stat-image-name"><small>Displayed {times(row.shown)}</small><PathCopy path={folderOf(row.path)} copied={copied}/></div>
  </div>)}</>;
}

/** Statistics: how long MindsWall runs, what it shows, and what the collection holds. */
export function StatisticsPage({ enabled, names, busy, setEnabled }: { enabled: boolean; names: MonitorName[]; busy: boolean; setEnabled: (enabled: boolean) => void }) {
  const { setError, setNotice } = useSnackbar("statistics");
  const [days, setDays] = useState<number | null>(7);
  const [report, setReport] = useState<Report | null>(null);
  const [library, setLibrary] = useState<Library | null>(null);
  const [libraryLoading, setLibraryLoading] = useState(true);
  const [cache, setCache] = useState<number | null>(null);
  const [confirm, setConfirm] = useState<Confirmation | null>(null);
  const { monitors } = useMonitors();
  const copied = (ok: boolean) => ok ? setNotice("Folder path copied.") : setError("Could not copy the folder path.");
  const load = useCallback(async () => {
    try { setReport(await invoke<Report>("statistics", { days })); } catch (e) { setError(String(e)); }
  }, [days, setError]);
  const loadLibrary = useCallback(async () => {
    setLibraryLoading(true);
    try { setLibrary(await invoke<Library>("library_statistics")); } catch (e) { setError(String(e)); } finally { setLibraryLoading(false); }
    invoke<Usage[]>("cache_usage").then(usage => setCache(usage.find(entry => entry.folder === "collages")?.bytes ?? 0)).catch(() => setCache(null));
  }, [setError]);
  useEffect(() => { load(); }, [load]);
  useEffect(() => { loadLibrary(); }, [loadLibrary]);
  async function reset() {
    try { await invoke("reset_statistics"); await load(); await loadLibrary(); setNotice("Statistics reset."); } catch (e) { setError(String(e)); }
  }
  const rangeLabel = days === null ? "all time" : `the last ${days} days`;
  const monitorName = (id: string) => id === "main" ? "Main slideshow" : monitorLabel(id, monitors, names);
  return <>
    {confirm && <ConfirmDialog request={confirm} close={() => setConfirm(null)}/>}
    <div className="section-title"><div><span className="eyebrow">WALLPAPER INSIGHTS</span><h2>Your statistics</h2></div>
      <div className="history-tools"><div className="gallery-views" role="group" aria-label="Statistics period">{RANGES.map(range => <button key={range.label} className="secondary" aria-pressed={days === range.days} onClick={() => setDays(range.days)}>{range.label}</button>)}</div>
        <RefreshButton label="Refresh statistics" onRefresh={async () => { await load(); await loadLibrary(); }}/></div></div>
    {!enabled && <p className="gallery-filter-note"><span>Recording is off; the statistics below are not updated.</span></p>}
    {report === null ? <LoadingBlock label="Loading statistics"/> : <>
      <div className="stat-cards">
        <Card icon={Clock} title="Total runtime" value={formatDuration(report.runtime_secs)} detail={`Window ${formatDuration(report.window_secs)} · tray ${formatDuration(report.runtime_secs - report.window_secs)}, ${rangeLabel}`}/>
        <Card icon={RefreshCw} title="Wallpaper changes" value={number(report.changes)} detail={`Automatic ${number(report.changes - report.manual)} · manual ${number(report.manual)}`}/>
        <Card icon={Images} title="Unique wallpapers" value={number(report.unique)} detail="Images displayed, all time"/>
        <Card icon={FolderOpen} title="Wallpaper library" value={library ? number(library.images) : "…"} detail={library ? `${number(library.folders)} ${library.folders === 1 ? "folder" : "folders"} · ${formatBytes(library.bytes)}` : "Counting…"}/>
      </div>
      <div className="panel stat-panel"><strong>Wallpaper activity</strong><small>Wallpaper changes per {days === null ? "month" : "day"}, {rangeLabel}.</small><Activity buckets={report.activity} days={days}/></div>
      <div className="stat-columns">
        <div className="panel stat-panel"><strong>Most displayed wallpapers</strong>{report.most_shown.length === 0 ? <small>Nothing displayed yet.</small> : <ImageList rows={report.most_shown} value={row => row.shown} copied={copied}/>}</div>
        <div className="panel stat-panel"><strong>Longest displayed wallpapers</strong>{report.longest_shown.length === 0 ? <small>Nothing displayed yet.</small> : <ImageList rows={report.longest_shown} value={row => row.secs} copied={copied}/>}</div>
      </div>
      <div className="stat-columns">
        <div className="panel stat-panel"><strong>Application</strong><dl className="stat-list">
          <div className="stat-list-row"><dt>Current session</dt><dd>{formatDuration(report.session_secs)}</dd></div>
          <div className="stat-list-row"><dt>Longest session</dt><dd>{formatDuration(report.longest_session_secs)}</dd></div>
          <div className="stat-list-row"><dt>Launches</dt><dd>{number(report.launches)}</dd></div>
          <div className="stat-list-row"><dt>Counting since</dt><dd>{report.first_launch ? new Date(report.first_launch * 1000).toLocaleDateString() : "–"}</dd></div>
        </dl></div>
        <div className="panel stat-panel"><strong>Monitors</strong>{report.monitors.length === 0 ? <small>Nothing displayed yet.</small> : <dl className="stat-list">{report.monitors.map(row => <div key={row.monitor} className="stat-list-row"><dt title={row.monitor}>{monitorName(row.monitor)}</dt><dd>{times(row.changes)} · {formatDuration(row.secs)}</dd></div>)}</dl>}<small>Changes and display time, all time.</small></div>
      </div>
      <div className="panel stat-panel"><strong>Library</strong>
        {libraryLoading && library === null ? <LoadingBlock label="Reading your collection"/> : library === null ? <small>Could not read the collection.</small> : <>
          <div className="stat-columns stat-columns--three">
            <Shares title="Format" shares={library.formats} total={library.images}/>
            <Shares title="Resolution" shares={library.resolutions} total={library.images}/>
            <Shares title="Orientation" shares={library.orientations} total={library.images}/>
          </div>
          <dl className="stat-list">
            <div className="stat-list-row"><dt>Never displayed</dt><dd>{number(library.never_shown)} of {number(library.images)}</dd></div>
            <div className="stat-list-row"><dt>Largest image</dt><dd>{library.largest ? <><span className="selectable">{fileName(library.largest.path)}</span> · {formatBytes(library.largest.bytes)}</> : "–"}</dd></div>
            {library.top_folders.map((folder, index) => <div key={folder.path} className="stat-list-row"><dt>{index === 0 ? "Most used folders" : ""}</dt><dd><PathCopy path={folder.path} copied={copied}/> {times(folder.shown)}</dd></div>)}
          </dl>
        </>}
      </div>
      <div className="panel stat-panel"><strong>Combined wallpapers</strong>
        <dl className="stat-list">
          <div className="stat-list-row"><dt>Combined wallpapers made</dt><dd>{number(report.combined)}</dd></div>
          <div className="stat-list-row"><dt>Cache size</dt><dd>{cache === null ? "–" : formatBytes(cache)}</dd></div>
          {report.layouts.map((row, index) => <div key={row.layout} className="stat-list-row"><dt>{index === 0 ? "Layouts" : ""}</dt><dd>{row.layout} · {times(row.count)} · {report.combined ? Math.round((row.count / report.combined) * 100) : 0}% · {number(row.average_ms)} ms on average</dd></div>)}
        </dl>
      </div>
    </>}
    <div className="panel settings-panel stat-settings">
      <div className="setting-row"><div><strong>Record statistics</strong><small>Count running time, wallpapers shown, and combined wallpapers. Statistics stay on this device in stats.json.</small></div>
        <label className="switch"><input type="checkbox" aria-label="Record statistics" checked={enabled} disabled={busy} onChange={e => setEnabled(e.target.checked)}/><span/></label></div>
      <div className="setting-row"><div><strong>Reset statistics</strong><small>Delete every statistic and start counting again from now.</small></div>
        <button className="secondary" disabled={busy} onClick={() => setConfirm({ title: "Reset statistics?", message: "Running time, wallpaper counts, and combined wallpaper statistics are deleted. Your images and settings are not touched.", confirm: "Reset statistics", action: reset })}>{busy ? <Spinner size="small"/> : <Trash2 size={14}/>} Reset</button></div>
    </div>
  </>;
}
