<script lang="ts">
  import { onMount } from "svelte";
  import {
    AudioLines,
    CircleCheck,
    CircleX,
    CloudOff,
    Database,
    FolderPlus,
    HardDrive,
    Loader2,
    RefreshCw,
    Scan,
    Trash2,
    X,
  } from "lucide-svelte";
  import * as cache from "../lib/api/cache";
  import * as engine from "../lib/api/engine";
  import * as sourcesApi from "../lib/api/sources";
  import { library } from "../lib/state/library.svelte";
  import { formatBytes } from "../lib/utils/format";
  import { pickDirectory, pickExecutable } from "../lib/utils/picker";

  let label = $state("");
  let url = $state("");
  let username = $state("");
  let password = $state("");
  let submitting = $state(false);
  let checking = $state(false);
  let testResult = $state<{ ok: boolean; message: string } | null>(null);
  let testing = $state<number | null>(null);
  let syncing = $state<number | null>(null);
  let results = $state<Record<number, { ok: boolean; message: string }>>({});
  let adding = $state(false);
  let cacheStats = $state<cache.CacheStats | null>(null);
  let clearing = $state(false);
  let engineStatus = $state<engine.EngineStatus | null>(null);
  let engineBusy = $state(false);
  let engineError = $state<string | null>(null);

  let servers = $derived(library.sources.filter((source) => source.kind === "subsonic"));
  let folders = $derived(library.sources.filter((source) => source.kind === "local"));

  onMount(() => {
    void refreshCache();
    void refreshEngine();
  });

  async function refreshEngine() {
    try {
      engineStatus = await engine.status();
      engineError = null;
    } catch (cause) {
      engineError = cause instanceof Error ? cause.message : String(cause);
    }
  }

  async function chooseEngine() {
    engineBusy = true;
    engineError = null;
    try {
      const path = await pickExecutable();
      if (!path) return;
      engineStatus = await engine.setPath(path);
    } catch (cause) {
      engineError = cause instanceof Error ? cause.message : String(cause);
    } finally {
      engineBusy = false;
    }
  }

  async function resetEngine() {
    engineBusy = true;
    engineError = null;
    try {
      engineStatus = await engine.setPath(null);
    } catch (cause) {
      engineError = cause instanceof Error ? cause.message : String(cause);
    } finally {
      engineBusy = false;
    }
  }

  async function refreshCache() {
    try {
      cacheStats = await cache.stats();
    } catch {
      cacheStats = null;
    }
  }

  async function clearCache() {
    if (!window.confirm("Vider le cache hors-ligne ? Les morceaux seront retéléchargés à l'écoute."))
      return;

    clearing = true;
    try {
      await cache.clear();
      await refreshCache();
    } finally {
      clearing = false;
    }
  }

  async function checkInput() {
    if (checking) return;

    if (!url.trim() || !username.trim() || !password) {
      testResult = {
        ok: false,
        message: "Renseignez l'URL, l'utilisateur et le mot de passe.",
      };
      return;
    }

    checking = true;
    testResult = null;
    try {
      testResult = await sourcesApi.check({ label, url, username, password });
    } catch (error) {
      testResult = {
        ok: false,
        message: error instanceof Error ? error.message : String(error),
      };
    } finally {
      checking = false;
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (submitting || !testResult?.ok) return;

    submitting = true;
    try {
      const added = await library.addSource({ label, url, username, password });
      if (added) {
        label = "";
        url = "";
        username = "";
        password = "";
        testResult = null;
        results = {};
      }
    } finally {
      submitting = false;
    }
  }

  function resetCheck() {
    testResult = null;
  }

  async function testServer(id: number) {
    testing = id;
    try {
      results[id] = await library.testSource(id);
    } finally {
      testing = null;
    }
  }

  async function syncServer(id: number) {
    syncing = id;
    try {
      const summary = await library.syncSource(id);
      results[id] = summary
        ? {
            ok: true,
            message: `${summary.albums} album${summary.albums > 1 ? "s" : ""} · ${summary.artists} artiste${summary.artists > 1 ? "s" : ""}`,
          }
        : {
            ok: false,
            message: library.error ?? "Synchronisation impossible",
          };
    } finally {
      syncing = null;
    }
  }

  async function removeServer(id: number, name: string) {
    if (!window.confirm(`Supprimer le serveur « ${name} » ?`)) return;
    await library.removeSource(id);
    const remaining = { ...results };
    delete remaining[id];
    results = remaining;
  }

  async function addFolder() {
    adding = true;
    try {
      const path = await pickDirectory();
      if (path) await library.addRoot(path);
    } finally {
      adding = false;
    }
  }
</script>

<div class="page">
  <header class="page-header">
    <div>
      <h1>Réglages</h1>
      <p>Sources de musique et connexions.</p>
    </div>
  </header>

  <div class="page-scroll">
    <section class="card">
      <h2><Database size={17} /> Serveurs Navidrome / Subsonic</h2>
      <p class="hint">
        Ajoutez une instance pour parcourir et écouter votre bibliothèque distante. La
        connexion est vérifiée avant l'enregistrement.
      </p>

      {#if servers.length > 0}
        <ul class="servers">
          {#each servers as server (server.id)}
            {@const result = results[server.id]}
            <li class="server">
              <div class="server-info">
                <span class="server-label">{server.label}</span>
                <span class="server-url">{server.baseUrl}</span>
                <span class="server-user">{server.username}</span>
              </div>

              {#if result}
                <span class="status" class:ok={result.ok} class:ko={!result.ok}>
                  {#if result.ok}
                    <CircleCheck size={14} />
                  {:else}
                    <CircleX size={14} />
                  {/if}
                  {result.message}
                </span>
              {/if}

              <div class="server-actions">
                <button
                  class="btn"
                  aria-label="Synchroniser {server.label}"
                  disabled={syncing !== null || testing !== null}
                  onclick={() => syncServer(server.id)}
                >
                  {#if syncing === server.id}
                    <Loader2 size={14} class="spin" /> Sync…
                  {:else}
                    <RefreshCw size={14} /> Synchroniser
                  {/if}
                </button>
                <button
                  class="btn"
                  aria-label="Tester {server.label}"
                  disabled={testing !== null || syncing !== null}
                  onclick={() => testServer(server.id)}
                >
                  {#if testing === server.id}
                    <Loader2 size={14} class="spin" /> Test…
                  {:else}
                    Tester
                  {/if}
                </button>
                <button
                  class="icon"
                  aria-label="Supprimer {server.label}"
                  onclick={() => removeServer(server.id, server.label)}
                >
                  <X size={15} />
                </button>
              </div>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="empty">Aucun serveur configuré.</p>
      {/if}

      <form onsubmit={submit} oninput={resetCheck}>
        <div class="fields">
          <label>
            <span>Nom</span>
            <input bind:value={label} placeholder="Mon Navidrome" autocomplete="off" />
          </label>
          <label class="wide">
            <span>URL</span>
            <input
              bind:value={url}
              placeholder="https://navidrome.example/music"
              autocomplete="off"
              required
            />
          </label>
          <label>
            <span>Utilisateur</span>
            <input bind:value={username} autocomplete="username" required />
          </label>
          <label>
            <span>Mot de passe</span>
            <input
              bind:value={password}
              type="password"
              autocomplete="current-password"
              required
            />
          </label>
        </div>

        {#if testResult}
          <p class="status check-status" class:ok={testResult.ok} class:ko={!testResult.ok}>
            {#if testResult.ok}
              <CircleCheck size={14} />
            {:else}
              <CircleX size={14} />
            {/if}
            {testResult.message}
          </p>
        {/if}

        <div class="form-actions">
          <button class="btn" type="button" disabled={checking || submitting} onclick={checkInput}>
            {#if checking}
              <Loader2 size={14} class="spin" /> Test…
            {:else}
              Tester la connexion
            {/if}
          </button>
          <button class="btn primary" type="submit" disabled={submitting || !testResult?.ok}>
            {#if submitting}
              <Loader2 size={14} class="spin" /> Synchronisation…
            {:else}
              Ajouter le serveur
            {/if}
          </button>
          <span class="hint">Le mot de passe est stocké dans le trousseau du système.</span>
        </div>
      </form>
    </section>

    <section class="card">
      <h2><HardDrive size={17} /> Bibliothèque locale</h2>
      <p class="hint">Dossiers indexés sur cet ordinateur.</p>

      {#if folders.length > 0}
        <ul class="servers">
          {#each folders as folder (folder.id)}
            <li class="server">
              <div class="server-info">
                <span class="server-label">{folder.label}</span>
                <span class="server-url">{folder.rootPath}</span>
              </div>
            </li>
          {/each}
        </ul>
        <div class="form-actions">
          <button class="btn" onclick={() => library.rescan()} disabled={library.scanning}>
            <Scan size={15} />
            {library.scanning ? "Scan en cours…" : "Rescanner"}
          </button>
        </div>
      {:else}
        <p class="empty">Aucun dossier indexé.</p>
      {/if}

      <div class="form-actions">
        <button class="btn" onclick={addFolder} disabled={adding}>
          <FolderPlus size={15} />
          {adding ? "Sélection…" : "Ajouter un dossier"}
        </button>
      </div>
    </section>

    <section class="card">
      <h2><AudioLines size={17} /> Moteur audio</h2>
      <p class="hint">
        mpv décode les fichiers locaux et les flux distants. Lightdio le cherche à côté
        de l'application, puis dans le PATH.
      </p>

      {#if engineStatus}
        <div class="engine-line">
          <span class="status" class:ok={engineStatus.available} class:ko={!engineStatus.available}>
            {#if engineStatus.available}
              <CircleCheck size={14} /> Disponible
            {:else}
              <CircleX size={14} /> Introuvable
            {/if}
          </span>
          <span class="engine-path">
            {engineStatus.resolved ?? engineStatus.configured ?? "Aucun binaire détecté"}
          </span>
        </div>
      {/if}

      {#if engineError}
        <p class="status ko check-status">{engineError}</p>
      {/if}

      <div class="form-actions">
        <button class="btn primary" disabled={engineBusy} onclick={chooseEngine}>
          {#if engineBusy}
            <Loader2 size={14} class="spin" /> Vérification…
          {:else}
            <AudioLines size={15} /> Choisir mpv…
          {/if}
        </button>
        {#if engineStatus?.configured}
          <button class="btn" disabled={engineBusy} onclick={resetEngine}>
            Détection automatique
          </button>
        {/if}
        <button class="btn" disabled={engineBusy} onclick={() => void refreshEngine()}>
          Vérifier
        </button>
      </div>
    </section>

    <section class="card">
      <h2><CloudOff size={17} /> Cache hors-ligne</h2>
      <p class="hint">
        Les morceaux distants écoutés sont conservés sur cet appareil pour rester
        disponibles sans réseau.
      </p>

      {#if cacheStats}
        <p class="cache-line">
          {cacheStats.tracks} morceau{cacheStats.tracks > 1 ? "x" : ""} ·
          {formatBytes(cacheStats.bytes)}
        </p>
      {:else}
        <p class="cache-line">Cache indisponible.</p>
      {/if}

      <div class="form-actions">
        <button
          class="btn"
          disabled={clearing || !cacheStats || cacheStats.tracks === 0}
          onclick={clearCache}
        >
          {#if clearing}
            <Loader2 size={14} class="spin" /> Suppression…
          {:else}
            <Trash2 size={15} /> Vider le cache
          {/if}
        </button>
      </div>
    </section>
  </div>
</div>

<style>
  .page-scroll {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }

  .card {
    padding: 20px;
    border-radius: var(--radius);
    border: 1px solid var(--border);
    background: var(--panel);
  }

  h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    font-size: 16px;
    font-weight: 650;
  }

  .hint {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .empty {
    margin: 14px 0 0;
    color: var(--muted);
    font-size: 13px;
  }

  .cache-line {
    margin: 12px 0 0;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }

  .engine-line {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 12px;
    font-size: 13px;
  }

  .engine-path {
    min-width: 0;
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .servers {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 14px 0 0;
    padding: 0;
    list-style: none;
  }

  .server {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--panel-raised);
  }

  .server-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    flex: 1;
  }

  .server-label {
    font-weight: 600;
  }

  .server-url,
  .server-user {
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--muted);
  }

  .status.ok {
    color: var(--accent);
  }

  .status.ko {
    color: #f5b5b5;
  }

  .check-status {
    margin: 12px 0 0;
  }

  .server-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    color: var(--muted);
  }

  .icon:hover {
    color: var(--text);
    background: var(--hover);
  }

  form {
    margin-top: 18px;
    padding-top: 18px;
    border-top: 1px solid var(--border);
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .fields .wide {
    grid-column: 1 / -1;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12px;
    color: var(--muted);
  }

  input {
    height: 34px;
    padding: 0 10px;
    border-radius: 7px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    font: inherit;
    outline: none;
  }

  input:focus {
    border-color: var(--accent);
  }

  .form-actions {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 14px;
  }

  .form-actions .hint {
    margin: 0;
  }

  :global(.spin) {
    animation: spin 900ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
