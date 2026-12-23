<script lang="ts">
  import { FileCog, Loader2, RefreshCw, TriangleAlert } from "lucide-svelte";
  import * as engine from "../../api/engine";
  import { pickExecutable } from "../../utils/picker";

  let {
    onready,
    onskip,
  }: { onready: () => void; onskip: () => void } = $props();

  let status = $state<engine.EngineStatus | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);

  $effect(() => {
    void refresh();
  });

  async function refresh() {
    try {
      status = await engine.status();
      if (status.available) onready();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    }
  }

  async function choose() {
    busy = true;
    error = null;
    try {
      const path = await pickExecutable();
      if (!path) return;
      status = await engine.setPath(path);
      if (status.available) onready();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : String(cause);
    } finally {
      busy = false;
    }
  }
</script>

<div class="screen" role="dialog" aria-modal="true" aria-label="Moteur audio introuvable">
  <div class="panel">
    <span class="mark"><TriangleAlert size={26} /></span>
    <span class="eyebrow">Moteur audio</span>
    <h1>mpv est introuvable</h1>
    <p>
      Lightdio utilise mpv pour décoder et lire la musique. Indique le chemin du binaire
      <code>mpv</code> installé sur cet ordinateur, puis réessaie.
    </p>

    {#if status?.configured}
      <p class="path">Réglage actuel : <code>{status.configured}</code></p>
    {/if}
    {#if status?.resolved}
      <p class="path">Binaire détecté : <code>{status.resolved}</code></p>
    {/if}
    {#if error}
      <p class="error" role="alert">{error}</p>
    {/if}

    <div class="actions">
      <button class="btn primary" disabled={busy} onclick={choose}>
        {#if busy}
          <Loader2 size={15} class="spin" /> Vérification…
        {:else}
          <FileCog size={15} /> Choisir mpv…
        {/if}
      </button>
      <button class="btn" disabled={busy} onclick={() => void refresh()}>
        <RefreshCw size={15} /> Réessayer
      </button>
    </div>

    <button class="skip" onclick={onskip}>Continuer sans moteur audio</button>
  </div>
</div>

<style>
  .screen {
    position: fixed;
    inset: 0;
    z-index: 80;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgba(6, 6, 8, 0.82);
    backdrop-filter: blur(8px);
  }

  .panel {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 10px;
    width: min(560px, 100%);
    padding: 28px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--panel);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.55);
  }

  .mark {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: #2a1d14;
    color: #f0b46a;
  }

  .eyebrow {
    color: var(--muted);
    font-size: 11px;
    font-weight: 650;
    letter-spacing: 0.09em;
    text-transform: uppercase;
  }

  h1 {
    margin: 0;
    font-size: 26px;
    letter-spacing: -0.03em;
  }

  p {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.55;
  }

  code {
    color: var(--text);
    font-size: 12px;
  }

  .path {
    overflow-wrap: anywhere;
  }

  .error {
    color: #f5b5b5;
  }

  .actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
    margin-top: 8px;
  }

  .skip {
    margin-top: 6px;
    color: var(--muted);
    font-size: 12px;
    text-decoration: underline;
  }

  .skip:hover {
    color: var(--text);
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
