<script module lang="ts">
  // Un seul observateur pour toutes les icônes : chacune n'est demandée qu'en devenant visible.
  const pending = new Map<Element, () => void>();
  let observer: IntersectionObserver | undefined;

  function whenVisible(node: Element, load: () => void): () => void {
    observer ??= new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (!entry.isIntersecting) continue;
        pending.get(entry.target)?.();
        pending.delete(entry.target);
        observer?.unobserve(entry.target);
      }
    });
    pending.set(node, load);
    observer.observe(node);
    return () => {
      pending.delete(node);
      observer?.unobserve(node);
    };
  }
</script>

<script lang="ts">
  import Icon from '../Icon.svelte';
  import type { IconName } from '../icons';

  let {
    name,
    load,
    fallback,
    size = 32,
  }: {
    name: string;
    /** Fournit l'icône (URL `data:`) ; à défaut, `fallback` ou l'initiale du nom. */
    load?: () => Promise<string | null>;
    /** Pictogramme quand Windows ne fournit pas d'icône (ex. globe d'un lien). */
    fallback?: IconName;
    size?: number;
  } = $props();

  let node: HTMLElement | undefined = $state();
  let src: string | null = $state(null);

  $effect(() => {
    src = null;
    const fetch = load;
    if (!node || !fetch) return;
    let alive = true;
    const stop = whenVisible(node, () => {
      void fetch().then((url) => {
        if (alive) src = url;
      });
    });
    return () => {
      alive = false;
      stop();
    };
  });
</script>

<span bind:this={node} class="icon" style:--size="{size}px" aria-hidden="true">
  {#if src}<img {src} alt="" width={size} height={size} />{:else if fallback}<Icon name={fallback} size={Math.round(size * 0.6)} />{:else}{name.slice(0, 1)}{/if}
</span>

<style>
  .icon {
    display: grid;
    place-items: center;
    flex: none;
    inline-size: var(--size);
    block-size: var(--size);
    border-radius: var(--radius-control);
    color: var(--color-fg-secondary);
    font-weight: var(--type-body-strong-weight);
  }
  .icon:not(:has(img)) {
    background: var(--color-bg-subtle-hover);
  }
  img {
    display: block;
  }
</style>
