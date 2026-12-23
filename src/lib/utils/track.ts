import type { TrackSummary } from "../api/library";
import type { Track } from "../api/player";

/** Adapte un morceau de la bibliothèque au contrat attendu par le lecteur. */
export function toPlayerTrack(track: TrackSummary): Track {
  return {
    id: track.id,
    uri: track.uri,
    title: track.title,
    artist: track.artist,
    durationMs: track.durationMs,
    album: track.album,
    albumId: track.albumId,
    artistId: track.artistId,
    coverKey: track.coverKey,
    sourceId: track.sourceId,
    remoteId: track.remoteId,
  };
}
