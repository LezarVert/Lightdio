import type { AlbumSummary, ArtistSummary } from "../api/library";
import { router, type Route } from "../state/router.svelte";

/** Route vers le détail d'un album, local ou distant. */
export function albumRoute(album: AlbumSummary): Route {
  if (album.remote && album.sourceId !== null) {
    return { name: "source-album", sourceId: album.sourceId, id: album.id };
  }
  return { name: "album", id: album.id };
}

/** Route vers le détail d'un artiste, local ou distant. */
export function artistRoute(artist: ArtistSummary): Route {
  if (artist.remote && artist.sourceId !== null) {
    return { name: "source-artist", sourceId: artist.sourceId, id: artist.id };
  }
  return { name: "artist", id: artist.id };
}

export function openAlbum(album: AlbumSummary): void {
  router.go(albumRoute(album));
}

export function openArtist(artist: ArtistSummary): void {
  router.go(artistRoute(artist));
}
