import * as api from "../api/playlists";
import type { PlaylistDetail, PlaylistSummary } from "../api/playlists";
import type { TrackSummary } from "../api/library";

/** Liste des playlists, partagée par la page Playlists et les menus contextuels. */
class PlaylistStore {
  items = $state<PlaylistSummary[]>([]);
  error = $state<string | null>(null);

  #loaded = false;
  #loading: Promise<void> | null = null;

  async load(force = false): Promise<void> {
    if (this.#loaded && !force) return;
    if (this.#loading) return this.#loading;

    this.#loading = (async () => {
      try {
        this.items = await api.list();
        this.error = null;
      } catch (error) {
        this.error = error instanceof Error ? error.message : String(error);
      } finally {
        this.#loaded = true;
        this.#loading = null;
      }
    })();

    return this.#loading;
  }

  async create(name: string): Promise<PlaylistSummary | null> {
    try {
      const playlist = await api.create(name);
      await this.load(true);
      return playlist;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return null;
    }
  }

  async rename(id: string, name: string): Promise<boolean> {
    try {
      await api.rename(id, name);
      await this.load(true);
      return true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return false;
    }
  }

  async remove(id: string): Promise<boolean> {
    try {
      await api.remove(id);
      await this.load(true);
      return true;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return false;
    }
  }

  async addTracks(id: string, tracks: TrackSummary[]): Promise<PlaylistDetail | null> {
    try {
      const detail = await api.addTracks(id, tracks);
      await this.load(true);
      return detail;
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
      return null;
    }
  }

  dismissError(): void {
    this.error = null;
  }
}

export const playlists = new PlaylistStore();
