import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Favorite = { id: string; path: string; combined?: string[]; file?: string; added: number; wallpaper: string; available: boolean };
export type FavoritesList = { entries: Favorite[]; limit: number; bytes: number };

/** Sent within the page after any change, so every list reloads. */
const CHANGED = "mindswall-favorites-changed";

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** Whether `favorite` is the wallpaper made of `path` and `combined`. */
export function isSameWallpaper(favorite: Favorite, path: string, combined: string[] = []) {
  const others = favorite.combined ?? [];
  return same(favorite.path, path) && others.length === combined.length && others.every((image, index) => same(image, combined[index]));
}

/** The favorites, reloaded after changes here, from the tray, or from the shortcut. */
export function useFavorites() {
  const [list, setList] = useState<FavoritesList | null>(null);
  const refresh = useCallback(async () => {
    try { setList(await invoke<FavoritesList>("favorites")); } catch { setList(current => current ?? { entries: [], limit: 500, bytes: 0 }); }
  }, []);
  useEffect(() => {
    refresh();
    const reload = () => { refresh(); };
    window.addEventListener(CHANGED, reload);
    let active = true; let dispose: (() => void) | undefined;
    listen("favorites-changed", reload).then(unlisten => { if (active) dispose = unlisten; else unlisten(); }).catch(() => {});
    return () => { active = false; window.removeEventListener(CHANGED, reload); dispose?.(); };
  }, [refresh]);
  const isFavorite = useCallback((path: string, combined: string[] = []) => list?.entries.some(favorite => isSameWallpaper(favorite, path, combined)) ?? false, [list]);
  /** Add the wallpaper or remove it; returns whether it is a favorite now. */
  const toggle = useCallback(async (path: string, combined: string[] = [], monitor?: string) => {
    const favorite = await invoke<boolean>("toggle_favorite", { path, combined, monitor: monitor ?? null });
    window.dispatchEvent(new Event(CHANGED));
    return favorite;
  }, []);
  const changed = useCallback(() => window.dispatchEvent(new Event(CHANGED)), []);
  return { list, isFavorite, toggle, changed };
}
