<script lang="ts">
  // Liste déroulante native (accessible, clavier et lecteur d'écran fournis par WebView2),
  // habillée en ComboBox Fluent.
  import Icon from '../Icon.svelte';

  let {
    value,
    label,
    options,
    onchange,
  }: {
    value: string;
    /** Nom accessible (la liste n'a pas de libellé visible). */
    label: string;
    options: { value: string; label: string }[];
    onchange: (value: string) => void;
  } = $props();
</script>

<span class="select">
  <select aria-label={label} title={label} {value} onchange={(e) => onchange(e.currentTarget.value)}>
    {#each options as option (option.value)}
      <option value={option.value}>{option.label}</option>
    {/each}
  </select>
  <Icon name="chevronDown" size={16} />
</span>

<style>
  /* Liste et chevron superposés dans la même case de grille. */
  .select {
    display: inline-grid;
    align-items: center;
    min-inline-size: 0;
  }
  .select > :global(*) {
    grid-area: 1 / 1;
  }
  .select > :global(.icon) {
    justify-self: end;
    margin-inline-end: var(--space-2);
    color: var(--color-fg-secondary);
    pointer-events: none;
  }
  select {
    appearance: none;
    min-block-size: var(--size-control-height);
    max-inline-size: 22ch;
    padding: 0 calc(var(--space-2) + 16px + var(--space-2)) 0 var(--space-3);
    font: inherit;
    color: var(--color-fg-primary);
    background: var(--color-bg-control);
    border: 1px solid var(--color-stroke-control);
    border-block-end-color: var(--color-stroke-control-strong);
    border-radius: var(--radius-control);
    text-overflow: ellipsis;
  }
  select:hover {
    background: var(--color-bg-control-hover);
  }
  option {
    background: var(--color-bg-layer-alt);
    color: var(--color-fg-primary);
  }
  @media (forced-colors: active) {
    select {
      border-color: ButtonText;
    }
  }
</style>
