import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface AlbumSummary {
  id: string;
  title: string;
  artist: string | null;
  artistId: string | null;
  year: number | null;
  coverKey: string | null;
  trackCount: number;
  durationMs: number;
  /** Source distante, `null` pour un album local. */
  sourceId: number | null;
  remote: boolean;
}

export interface ArtistSummary {
  id: string;
  name: string;
  albumCount: number;
  trackCount: number;
  /** Source distante, `null` pour un artiste local. */
  sourceId: number | null;
  remote: boolean;
}

export interface TrackSummary {
  id: string;
  title: string;
  artist: string | null;
  album: string | null;
  albumId: string | null;
  artistId: string | null;
  coverKey: string | null;
  disc: number;
  position: number;
  durationMs: number;
  /** Chemin absolu (ou copie locale du cache), lisible directement par mpv. */
  uri: string;
  /** Source distante d'origine, `null` pour la bibliothèque locale. */
  sourceId: number | null;
  /** Identifiant du morceau chez le serveur distant. */
  remoteId: string | null;
  /** Le morceau vient d'un serveur distant. */
  remote: boolean;
  /** Le morceau est disponible dans le cache hors-ligne. */
  cached: boolean;
}

export interface AlbumDetail {
  album: AlbumSummary;
  tracks: TrackSummary[];
}

export interface LibraryStats {
  albums: number;
  artists: number;
  tracks: number;
}

export interface GenreSummary {
  name: string;
  trackCount: number;
  albumCount: number;
}

export interface SourceSummary {
  id: number;
  kind: string;
  label: string;
  rootPath: string | null;
  baseUrl: string | null;
  username: string | null;
}

export interface ScanProgress {
  phase: string;
  done: number;
  total: number;
  current: string;
}

export type AlbumSort = "title" | "artist" | "recent";

export const sources = () => invoke<SourceSummary[]>("source_list");

export const addRoot = (path: string) => invoke<SourceSummary[]>("library_add_root", { path });

export const scan = (sourceId?: number) => invoke<void>("library_scan", { sourceId: sourceId ?? null });

export const albums = (sort: AlbumSort, offset = 0, limit = 10_000) =>
  invoke<AlbumSummary[]>("library_albums", { sort, offset, limit });

export const album = (id: string) => invoke<AlbumDetail | null>("library_album", { id });

export const artistAlbums = (artistId: string) =>
  invoke<AlbumSummary[]>("library_artist_albums", { artistId });

export const artists = () => invoke<ArtistSummary[]>("library_artists");

export const sourceArtists = (sourceId: number) =>
  invoke<ArtistSummary[]>("library_source_artists", { sourceId });

export const search = (query: string, limit = 100) =>
  invoke<TrackSummary[]>("library_search", { query, limit });

export const stats = () => invoke<LibraryStats>("library_stats");

export const recent = (limit = 12) => invoke<TrackSummary[]>("library_recent", { limit });

/** Albums tirés au hasard, local + distant, éventuellement filtrés par genre. */
export const randomAlbums = (limit = 24, genre: string | null = null) =>
  invoke<AlbumSummary[]>("library_random_albums", { limit, genre });

/** Morceaux tirés au hasard, local + distant, éventuellement filtrés par genre. */
export const randomTracks = (limit = 50, genre: string | null = null) =>
  invoke<TrackSummary[]>("library_random_tracks", { limit, genre });

/** Genres connus, du plus représenté au moins représenté. */
export const genres = () => invoke<GenreSummary[]>("library_genres");

/** Réponse binaire brute : `ArrayBuffer` côté JS. */
export const artwork = (albumId: string, coverKey: string | null, size: number) =>
  invoke<ArrayBuffer>("library_artwork", { albumId, coverKey, size });

export const onScan = (handler: (progress: ScanProgress) => void): Promise<UnlistenFn> =>
  listen<ScanProgress>("library://scan", (event) => handler(event.payload));

export const onChanged = (handler: () => void): Promise<UnlistenFn> =>
  listen("library://changed", () => handler());

export const onScanError = (handler: (message: string) => void): Promise<UnlistenFn> =>
  listen<string>("library://scan-error", (event) => handler(event.payload));
