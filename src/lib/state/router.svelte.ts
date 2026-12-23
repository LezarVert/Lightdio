export type Route =
  | { name: "home" }
  | { name: "albums" }
  | { name: "random" }
  | { name: "album"; id: string }
  | { name: "artists" }
  | { name: "artist"; id: string }
  | { name: "search"; query: string }
  | { name: "playlists" }
  | { name: "playlist"; id: string }
  | { name: "settings" }
  | { name: "source"; id: number }
  | { name: "source-artist"; sourceId: number; id: string }
  | { name: "source-album"; sourceId: number; id: string };

/**
 * Routage minimal : pas de dépendance, pas d'URL (application de bureau).
 */
class Router {
  route = $state<Route>({ name: "home" });
  depth = $state(0);
  ahead = $state(0);

  #past: Route[] = [];
  #future: Route[] = [];

  get canGoBack(): boolean {
    return this.depth > 0;
  }

  get canGoForward(): boolean {
    return this.ahead > 0;
  }

  go(route: Route): void {
    if (same(route, this.route)) return;
    this.#past.push(this.route);
    this.#future = [];
    this.depth = this.#past.length;
    this.ahead = 0;
    this.route = route;
  }

  /** Remplace sans empiler (utilisé pendant la saisie de recherche). */
  replace(route: Route): void {
    this.route = route;
  }

  back(): void {
    const previous = this.#past.pop();
    this.depth = this.#past.length;
    if (!previous) return;

    this.#future.push(this.route);
    this.ahead = this.#future.length;
    this.route = previous;
  }

  forward(): void {
    const next = this.#future.pop();
    this.ahead = this.#future.length;
    if (!next) return;

    this.#past.push(this.route);
    this.depth = this.#past.length;
    this.route = next;
  }
}

function same(a: Route, b: Route): boolean {
  if (a.name !== b.name) return false;
  if (a.name === "album" && b.name === "album") return a.id === b.id;
  if (a.name === "artist" && b.name === "artist") return a.id === b.id;
  if (a.name === "playlist" && b.name === "playlist") return a.id === b.id;
  if (a.name === "search" && b.name === "search") return a.query === b.query;
  if (a.name === "source" && b.name === "source") return a.id === b.id;
  if (a.name === "source-artist" && b.name === "source-artist") {
    return a.id === b.id && a.sourceId === b.sourceId;
  }
  if (a.name === "source-album" && b.name === "source-album") {
    return a.id === b.id && a.sourceId === b.sourceId;
  }
  return true;
}

export const router = new Router();
