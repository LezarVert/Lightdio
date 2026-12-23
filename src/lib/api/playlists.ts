import { invoke } from "@tauri-apps/api/core";
import type { TrackSummary } from "./library";

export interface PlaylistSummary {
  id: string;
  name: string;
  trackCount: number;
  durationMs: number;
  updatedAt: number;
}

export interface PlaylistDetail {
  playlist: PlaylistSummary;
  tracks: TrackSummary[];
}

export const list = () => invoke<PlaylistSummary[]>("playlist_list");

export const create = (name: string) => invoke<PlaylistSummary>("playlist_create", { name });

export const rename = (id: string, name: string) =>
  invoke<void>("playlist_rename", { id, name });

export const remove = (id: string) => invoke<void>("playlist_delete", { id });

export const detail = (id: string) => invoke<PlaylistDetail>("playlist_detail", { id });

export const addTracks = (id: string, tracks: TrackSummary[]) =>
  invoke<PlaylistDetail>("playlist_add_tracks", { id, tracks });

export const removeTrack = (id: string, index: number) =>
  invoke<PlaylistDetail>("playlist_remove", { id, index });

export const moveTrack = (id: string, from: number, to: number) =>
  invoke<PlaylistDetail>("playlist_move", { id, from, to });
