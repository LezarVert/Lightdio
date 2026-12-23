<script lang="ts">
  let {
    width = "100%",
    height = "16px",
    radius = "6px",
  }: { width?: string; height?: string; radius?: string } = $props();
</script>

<div class="skeleton" style:width style:height style:border-radius={radius} aria-hidden="true"></div>

<style>
  .skeleton {
    background: linear-gradient(90deg, #1a1a1e 25%, #232329 50%, #1a1a1e 75%);
    background-size: 200% 100%;
    animation: shimmer 1.4s ease-in-out infinite;
  }

  @keyframes shimmer {
    from {
      background-position: 200% 0;
    }
    to {
      background-position: -200% 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .skeleton {
      animation: none;
    }
  }
</style>
