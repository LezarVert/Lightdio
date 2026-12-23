import { artwork } from "../api/library";

const MAX_CACHE = 400;

/** Object URLs prêtes à afficher, partagées par toutes les pochettes. */
const cache = new Map<string, string>();
/** Requêtes en cours, pour ne pas télécharger deux fois la même image. */
const pending = new Map<string, Promise<string>>();

function remember(key: string, url: string): void {
  cache.set(key, url);
  while (cache.size > MAX_CACHE) {
    const oldest = cache.keys().next().value;
    if (oldest === undefined) break;
    const stale = cache.get(oldest);
    cache.delete(oldest);
    if (stale) URL.revokeObjectURL(stale);
  }
}

export function cachedArtwork(albumId: string, size: number): string | null {
  return cache.get(`${albumId}:${size}`) ?? null;
}

export function loadArtwork(
  albumId: string,
  coverKey: string | null,
  size: number,
): Promise<string> {
  const key = `${albumId}:${size}`;
  const hit = cache.get(key);
  if (hit) return Promise.resolve(hit);

  const inFlight = pending.get(key);
  if (inFlight) return inFlight;

  const request = artwork(albumId, coverKey, size)
    .then((buffer) => {
      const url = URL.createObjectURL(new Blob([buffer], { type: "image/jpeg" }));
      remember(key, url);
      return url;
    })
    .finally(() => {
      pending.delete(key);
    });

  pending.set(key, request);
  return request;
}
