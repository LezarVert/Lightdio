import { invoke } from "@tauri-apps/api/core";
import type {
  AlbumDetail,
  AlbumSummary,
  ArtistSummary,
  SourceSummary,
} from "./library";

export interface SourceInput {
  label: string;
  url: string;
  username: string;
  password: string;
}

export interface PingResult {
  ok: boolean;
  message: string;
}

export interface ArtistAlbums {
  artist: ArtistSummary;
  albums: AlbumSummary[];
}

export interface CatalogSummary {
  albums: number;
  artists: number;
}

export const list = () => invoke<SourceSummary[]>("source_list");

export const add = (input: SourceInput) => invoke<SourceSummary[]>("source_add", { input });

export const test = (id: number) => invoke<PingResult>("source_test", { id });

/** Vérifie les identifiants saisis sans enregistrer le serveur. */
export const check = (input: SourceInput) => invoke<PingResult>("source_check", { input });

export const remove = (id: number) => invoke<SourceSummary[]>("source_remove", { id });

/** Recharge les albums et artistes distants dans le catalogue local. */
export const sync = (id: number) => invoke<CatalogSummary>("source_sync", { id });

export const artists = (id: number) =>
  invoke<ArtistSummary[]>("source_artists", { id });

export const artist = (id: number, artistId: string) =>
  invoke<ArtistAlbums>("source_artist", { id, artistId });

export const album = (id: number, albumId: string) =>
  invoke<AlbumDetail>("source_album", { id, albumId });
