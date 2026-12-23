<script lang="ts">
  import type { Snippet } from "svelte";
  import { Music2 } from "lucide-svelte";

  let {
    icon = Music2,
    title,
    description,
    children,
  }: {
    icon?: typeof Music2;
    title: string;
    description?: string;
    children?: Snippet;
  } = $props();

  const Icon = $derived(icon);
</script>

<div class="empty">
  <div class="icon"><Icon size={26} /></div>
  <h2>{title}</h2>
  {#if description}
    <p>{description}</p>
  {/if}
  {#if children}
    <div class="actions">{@render children()}</div>
  {/if}
</div>

<style>
  .empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 48px 24px 72px;
    text-align: center;
  }

  .icon {
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    margin-bottom: 8px;
    border-radius: 50%;
    background: var(--panel-raised);
    color: var(--muted);
  }

  h2 {
    margin: 0;
    font-size: 21px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }

  p {
    margin: 0;
    max-width: 420px;
    color: var(--muted);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-top: 14px;
  }
</style>
