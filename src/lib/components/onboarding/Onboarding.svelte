<script lang="ts">
  import {
    AudioLines,
    CheckCircle2,
    Database,
    FolderPlus,
    Loader2,
    Settings,
  } from "lucide-svelte";
  import { library } from "../../state/library.svelte";
  import { pickDirectory } from "../../utils/picker";

  let {
    oncomplete,
  }: { oncomplete: (destination: "home" | "settings") => void } = $props();

  let step = $state<"start" | "scanning" | "done">("start");
  let adding = $state(false);
  let seenScanning = $state(false);
  let scanError = $state<string | null>(null);

  let percent = $derived(
    library.progress && library.progress.total > 0
      ? Math.min(100, Math.round((library.progress.done / library.progress.total) * 100))
      : 0,
  );

  $effect(() => {
    if (library.scanning) {
      seenScanning = true;
    } else if (step === "scanning" && seenScanning && !library.loading) {
      step = library.sources.length > 0 ? "done" : "start";
    }
  });

  async function chooseFolder() {
    adding = true;
    scanError = null;
    try {
      const path = await pickDirectory();
      if (!path) return;

      seenScanning = false;
      step = "scanning";
      await library.addRoot(path);

      if (library.error) {
        scanError = library.error;
        step = "start";
      }
    } finally {
      adding = false;
    }
  }

  function retry() {
    scanError = null;
    void chooseFolder();
  }
</script>

<div class="screen" role="dialog" aria-modal="true" aria-label="Bienvenue dans Lightdio">
  <div class="panel">
    <div class="brand">
      <span class="mark"><AudioLines size={22} strokeWidth={2.5} /></span>
      <div>
        <span class="eyebrow">Bienvenue</span>
        <h1>Lightdio</h1>
      </div>
    </div>

    <p class="lead">
      Votre musique, sur votre ordinateur. Choisissez un dossier pour commencer — Lightdio
      l'indexe et affiche albums, artistes et titres.
    </p>

    {#if step === "done"}
      <div class="done">
        <span class="badge"><CheckCircle2 size={18} /></span>
        <div>
          <h2>Bibliothèque prête</h2>
          <p>
            {library.stats.tracks} titre{library.stats.tracks > 1 ? "s" : ""} ·
            {library.stats.albums} album{library.stats.albums > 1 ? "s" : ""} ·
            {library.stats.artists} artiste{library.stats.artists > 1 ? "s" : ""}
          </p>
        </div>
      </div>

      {#if library.stats.tracks === 0}
        <p class="warning">
          Aucun fichier audio n'a été trouvé dans ce dossier. Vous pourrez en ajouter un
          autre depuis les Réglages.
        </p>
      {/if}

      <p class="hint">
        Les contrôles média du système (MPRIS sous Linux, SMTC sous Windows) sont activés
        automatiquement.
      </p>

      <div class="actions">
        <button class="btn primary big" onclick={() => oncomplete("home")}>
          Commencer
        </button>
        <button class="btn" onclick={() => oncomplete("settings")}>
          <Settings size={15} />
          Ajouter un serveur Navidrome
        </button>
      </div>
    {:else}
      <div class="options">
        <section class="option primary-option">
          <span class="icon"><FolderPlus size={20} /></span>
          <h2>Ma musique sur cet ordinateur</h2>
          <p>Lightdio scanne le dossier choisi. Vous pourrez en ajouter d'autres plus tard.</p>

          {#if step === "scanning"}
            <div class="scan">
              <div class="bar"><span style:width="{percent}%"></span></div>
              <p>
                <Loader2 size={14} class="spin" />
                Scan en cours — {library.progress?.done ?? 0} / {library.progress?.total ?? 0}
              </p>
            </div>
          {:else}
            <button class="btn primary" disabled={adding} onclick={chooseFolder}>
              <FolderPlus size={15} />
              {adding ? "Ouverture…" : "Choisir un dossier"}
            </button>
          {/if}

          {#if scanError}
            <p class="warning">{scanError}</p>
            <button class="btn" onclick={retry}>Réessayer</button>
          {/if}
        </section>

        <section class="option">
          <span class="icon"><Database size={20} /></span>
          <h2>J'ai un serveur Navidrome</h2>
          <p>
            Connectez une instance Navidrome ou Subsonic pour écouter votre bibliothèque
            distante, en plus des fichiers locaux.
          </p>
          <button class="btn" onclick={() => oncomplete("settings")}>
            <Settings size={15} />
            Configurer un serveur
          </button>
        </section>
      </div>

      <div class="footer">
        <button class="skip" onclick={() => oncomplete("home")}>
          Passer pour l'instant
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .screen {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: grid;
    place-items: center;
    padding: 24px;
    overflow-y: auto;
    background:
      radial-gradient(80% 60% at 50% 0%, rgba(61, 220, 151, 0.12), transparent 65%),
      var(--bg);
  }

  .panel {
    width: min(820px, 100%);
    padding: 32px;
    border: 1px solid var(--border);
    border-radius: 16px;
    background: var(--panel);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.55);
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .mark {
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: var(--accent);
    color: var(--accent-contrast);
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
    font-size: 30px;
    font-weight: 750;
    letter-spacing: -0.03em;
  }

  .lead {
    margin: 16px 0 24px;
    max-width: 600px;
    color: var(--muted);
    font-size: 14px;
    line-height: 1.55;
  }

  .options {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(260px, 1fr));
    gap: 14px;
  }

  .option {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    padding: 20px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--bg);
  }

  .option.primary-option {
    border-color: color-mix(in srgb, var(--accent) 35%, var(--border));
  }

  .icon {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: var(--panel-raised);
    color: var(--accent);
  }

  .option h2 {
    margin: 2px 0 0;
    font-size: 15px;
    font-weight: 650;
  }

  .option p {
    margin: 0 0 6px;
    color: var(--muted);
    font-size: 13px;
    line-height: 1.5;
  }

  .option .btn {
    margin-top: auto;
  }

  .scan {
    width: 100%;
    margin-top: 6px;
  }

  .bar {
    height: 5px;
    border-radius: 999px;
    background: #2c2c33;
    overflow: hidden;
  }

  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 160ms linear;
  }

  .scan p {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 8px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .done {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 18px 20px;
    border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--border));
    border-radius: 12px;
    background: color-mix(in srgb, var(--accent) 7%, var(--bg));
  }

  .badge {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
  }

  .done h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 650;
  }

  .done p {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 13px;
  }

  .hint {
    margin: 14px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .warning {
    margin: 12px 0 0;
    color: #f5b5b5;
    font-size: 13px;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    margin-top: 22px;
  }

  .btn.big {
    padding: 10px 20px;
    font-size: 14px;
  }

  .footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 22px;
  }

  .skip {
    color: var(--muted);
    font-size: 12px;
    text-decoration: underline;
    text-underline-offset: 3px;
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

  @media (max-width: 640px) {
    .panel {
      padding: 22px;
    }

    h1 {
      font-size: 24px;
    }
  }
</style>
