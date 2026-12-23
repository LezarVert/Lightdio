import * as libraryApi from "../api/library";
import * as sourcesApi from "../api/sources";
import type { AlbumSummary } from "../api/library";
import { player } from "../state/player.svelte";
import { toPlayerTrack } from "./track";

/** Charge les titres d'un album local ou distant et le lance depuis le début. */
export async function playAlbum(album: AlbumSummary): Promise<void> {
  try {
    const detail =
      album.remote && album.sourceId !== null
        ? await sourcesApi.album(album.sourceId, album.id)
        : await libraryApi.album(album.id);

    if (!detail || detail.tracks.length === 0) return;
    await player.playQueue(detail.tracks.map(toPlayerTrack), 0);
  } catch (error) {
    player.error = error instanceof Error ? error.message : String(error);
  }
}
