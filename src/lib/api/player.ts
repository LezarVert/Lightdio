import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type PlayerStatus = "idle" | "loading" | "playing" | "paused" | "stopped" | "error";
export type RepeatMode = "off" | "one" | "all";

export interface PlayerState {
  status: PlayerStatus;
  trackId: string | null;
  positionMs: number;
  durationMs: number;
  volume: number;
  repeat: RepeatMode;
  shuffle: boolean;
  error: string | null;
}

export interface Track {
  id: string;
  /** Chemin absolu ou URL HTTP que mpv sait ouvrir. */
  uri: string;
  title: string;
  artist: string | null;
  durationMs: number | null;
  album?: string | null;
  albumId?: string | null;
  artistId?: string | null;
  coverKey?: string | null;
  sourceId?: number | null;
  remoteId?: string | null;
}

export interface PlayerSnapshot extends PlayerState {
  track: Track | null;
  queue: Track[];
  index: number;
}

export interface TrackChange {
  track: Track | null;
  index: number;
  length: number;
}

export interface QueueChange {
  items: Track[];
  index: number;
}

export const getState = () => invoke<PlayerSnapshot>("player_state");

export const loadTracks = (tracks: Track[], startIndex = 0) =>
  invoke<void>("player_load", { tracks, startIndex });

export const appendTracks = (tracks: Track[]) => invoke<void>("player_queue", { tracks });

export const playNextTracks = (tracks: Track[]) => invoke<void>("player_play_next", { tracks });

export const toggle = () => invoke<void>("player_toggle");

export const seek = (positionMs: number) => invoke<void>("player_seek", { positionMs });

export const next = () => invoke<void>("player_next");

export const previous = () => invoke<void>("player_prev");

export const setVolume = (volume: number) => invoke<void>("player_set_volume", { volume });

export const setRepeat = (repeat: RepeatMode) => invoke<void>("player_set_repeat", { repeat });

export const setShuffle = (shuffle: boolean) => invoke<void>("player_set_shuffle", { shuffle });

export const jump = (index: number) => invoke<void>("player_jump", { index });

export const remove = (index: number) => invoke<void>("player_remove", { index });

export const move = (from: number, to: number) => invoke<void>("player_move", { from, to });

export const onState = (handler: (state: PlayerState) => void): Promise<UnlistenFn> =>
  listen<PlayerState>("player://state", (event) => handler(event.payload));

export const onPosition = (handler: (positionMs: number) => void): Promise<UnlistenFn> =>
  listen<{ positionMs: number }>("player://position", (event) => handler(event.payload.positionMs));

export const onTrack = (handler: (change: TrackChange) => void): Promise<UnlistenFn> =>
  listen<TrackChange>("player://track", (event) => handler(event.payload));

export const onQueue = (handler: (change: QueueChange) => void): Promise<UnlistenFn> =>
  listen<QueueChange>("player://queue", (event) => handler(event.payload));
