import * as api from "../api/player";
import type { PlayerState, PlayerStatus, RepeatMode, Track } from "../api/player";

/** État du lecteur partagé par l'interface. */
class PlayerStore {
  status = $state<PlayerStatus>("idle");
  trackId = $state<string | null>(null);
  positionMs = $state(0);
  durationMs = $state(0);
  volume = $state(70);
  repeat = $state<RepeatMode>("off");
  shuffle = $state(false);
  error = $state<string | null>(null);
  track = $state<Track | null>(null);

  queue = $state<Track[]>([]);
  index = $state(0);
  queueOpen = $state(false);

  #started = false;
  #unlisten: Array<() => void> = [];
  #previousVolume = 70;

  get playing(): boolean {
    return this.status === "playing";
  }

  get hasTrack(): boolean {
    return this.track !== null;
  }

  get progress(): number {
    if (this.durationMs <= 0) return 0;
    return Math.min(this.positionMs / this.durationMs, 1);
  }

  async init(): Promise<void> {
    if (this.#started) return;
    this.#started = true;

    const [initial, offState, offPosition, offTrack, offQueue] = await Promise.all([
      api.getState(),
      api.onState((state) => this.applyState(state)),
      api.onPosition((positionMs) => (this.positionMs = positionMs)),
      api.onTrack((change) => {
        this.track = change.track;
        if (change.track === null) this.durationMs = 0;
      }),
      api.onQueue((change) => {
        this.queue = change.items;
        this.index = change.index;
        this.track = change.items[change.index] ?? null;
      }),
    ]);

    this.track = initial.track;
    this.queue = initial.queue;
    this.index = initial.index;
    this.applyState(initial);
    this.#unlisten.push(offState, offPosition, offTrack, offQueue);
  }

  dispose(): void {
    for (const unlisten of this.#unlisten) unlisten();
    this.#unlisten = [];
    this.#started = false;
  }

  async playQueue(tracks: Track[], startIndex = 0): Promise<void> {
    await api.loadTracks(tracks, startIndex);
  }

  async addToQueue(tracks: Track[]): Promise<void> {
    await this.run(() => api.appendTracks(tracks));
  }

  async playNext(tracks: Track[]): Promise<void> {
    await this.run(() => api.playNextTracks(tracks));
  }

  async toggle(): Promise<void> {
    await this.run(() => api.toggle());
  }

  async next(): Promise<void> {
    await this.run(() => api.next());
  }

  async previous(): Promise<void> {
    await this.run(() => api.previous());
  }

  async seek(positionMs: number): Promise<void> {
    await this.run(() => api.seek(positionMs));
  }

  async setVolume(volume: number): Promise<void> {
    const next = Math.min(100, Math.max(0, Math.round(volume)));
    if (next > 0) this.#previousVolume = next;
    this.volume = next;
    await this.run(() => api.setVolume(next));
  }

  async toggleMute(): Promise<void> {
    await this.setVolume(this.volume > 0 ? 0 : this.#previousVolume || 70);
  }

  async setRepeat(repeat: RepeatMode): Promise<void> {
    this.repeat = repeat;
    await this.run(() => api.setRepeat(repeat));
  }

  async cycleRepeat(): Promise<void> {
    const next: RepeatMode = this.repeat === "off" ? "all" : this.repeat === "all" ? "one" : "off";
    await this.setRepeat(next);
  }

  async setShuffle(shuffle: boolean): Promise<void> {
    this.shuffle = shuffle;
    await this.run(() => api.setShuffle(shuffle));
  }

  async toggleShuffle(): Promise<void> {
    await this.setShuffle(!this.shuffle);
  }

  async jump(index: number): Promise<void> {
    await this.run(() => api.jump(index));
  }

  async removeFromQueue(index: number): Promise<void> {
    await this.run(() => api.remove(index));
  }

  async moveInQueue(from: number, to: number): Promise<void> {
    await this.run(() => api.move(from, to));
  }

  toggleQueue(): void {
    this.queueOpen = !this.queueOpen;
  }

  dismissError(): void {
    this.error = null;
  }

  private applyState(state: PlayerState): void {
    this.status = state.status;
    this.trackId = state.trackId;
    this.positionMs = state.positionMs;
    this.durationMs = state.durationMs;
    this.volume = state.volume;
    this.repeat = state.repeat;
    this.shuffle = state.shuffle;
    this.error = state.error;
  }

  private async run(action: () => Promise<void>): Promise<void> {
    try {
      await action();
    } catch (error) {
      this.error = error instanceof Error ? error.message : String(error);
    }
  }
}

export const player = new PlayerStore();
