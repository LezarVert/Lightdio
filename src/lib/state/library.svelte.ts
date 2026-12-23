import * as api from "../api/library";
import * as sourcesApi from "../api/sources";
import type {
  AlbumSort,
  AlbumSummary,
  ArtistSummary,
  LibraryStats,
  ScanProgress,
  SourceSummary,
} from "../api/library";
import type { CatalogSummary, PingResult, SourceInput } from "../api/sources";

class LibraryStore {
  albums = $state<AlbumSummary[]>([]);
  recent = $state<AlbumSummary[]>([]);
  artists = $state<ArtistSummary[]>([]);
  sources = $state<SourceSummary[]>([]);
  stats = $state<LibraryStats>({ albums: 0, artists: 0, tracks: 0 });

  sort = $state<AlbumSort>("title");
  loading = $state(true);
  scanning = $state(false);
  progress = $state<ScanProgress | null>(null);
  error = $state<string | null>(null);

  #started = false;

  get isEmpty(): boolean {
    return this.stats.tracks === 0;
  }

  async init(): Promise<void> {
    if (this.#started) return;
    this.#started = true;

    await this.reload();

    await api.onScan((progress) => {
      this.scanning = progress.phase !== "done";
      this.progress = progress;
    });

    await api.onChanged(() => {
      this.scanning = false;
      this.progress = null;
      void this.reload();
    });

    await api.onScanError((message) => {
      this.scanning = false;
      this.progress = null;
      this.error = message;
    });
  }

  async reload(): Promise<void> {
    this.loading = true;
    try {
      const [albums, recent, artists, stats, sources] = await Promise.all([
        api.albums(this.sort),
        api.albums("recent", 0, 12),
        api.artists(),
        api.stats(),
        api.sources(),
      ]);

      this.albums = albums;
      this.recent = recent;
      this.artists = artists;
      this.stats = stats;
      this.sources = sources;
      this.error = null;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    } finally {
      this.loading = false;
    }
  }

  async setSort(sort: AlbumSort): Promise<void> {
    if (this.sort === sort) return;
    this.sort = sort;
    try {
      this.albums = await api.albums(sort);
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  /** Ajoute un dossier à la bibliothèque et lance le scan. */
  async addRoot(path: string): Promise<void> {
    try {
      this.sources = await api.addRoot(path);
      this.scanning = true;
      this.progress = { phase: "scan", done: 0, total: 0, current: "" };
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  async rescan(): Promise<void> {
    try {
      await api.scan();
      this.scanning = true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  /** Ajoute un serveur Navidrome / Subsonic après validation côté backend. */
  async addSource(input: SourceInput): Promise<boolean> {
    try {
      await sourcesApi.add(input);
      await this.reload();
      this.error = null;
      return true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return false;
    }
  }

  /** Recharge le catalogue d'un serveur puis rafraîchit toutes les vues. */
  async syncSource(id: number): Promise<CatalogSummary | null> {
    try {
      const result = await sourcesApi.sync(id);
      await this.reload();
      return result;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return null;
    }
  }

  async testSource(id: number): Promise<PingResult> {
    try {
      return await sourcesApi.test(id);
    } catch (error) {
      return {
        ok: false,
        message: error instanceof Error ? error.message : String(error),
      };
    }
  }

  async removeSource(id: number): Promise<void> {
    try {
      await sourcesApi.remove(id);
      await this.reload();
      this.error = null;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }

  dismissError(): void {
    this.error = null;
  }
}

export const library = new LibraryStore();
