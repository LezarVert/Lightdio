import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { TrackSummary } from "./library";

export interface CacheStats {
  tracks: number;
  bytes: number;
}

export interface CachedTrack {
  sourceId: number;
  trackId: string;
}

export const stats = () => invoke<CacheStats>("cache_stats");

export const clear = () => invoke<void>("cache_clear");

/** Morceaux distants déjà écoutés, lisibles sans réseau. */
export const offline = (limit = 100) =>
  invoke<TrackSummary[]>("library_offline", { limit });

export const onCached = (handler: (track: CachedTrack) => void): Promise<UnlistenFn> =>
  listen<CachedTrack>("cache://cached", (event) => handler(event.payload));
