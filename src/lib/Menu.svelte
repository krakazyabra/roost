<script lang="ts">
  interface Item {
    label: string;
    danger?: boolean;
    pick: () => void;
  }

  let { label, items, upward = false }: { label: string; items: Item[]; upward?: boolean } =
    $props();

  let open = $state(false);
  let root: HTMLDivElement;

  function elsewhere(event: MouseEvent) {
    if (open && !root.contains(event.target as Node)) open = false;
  }

  function escape(event: KeyboardEvent) {
    if (event.key === "Escape") open = false;
  }
</script>

<svelte:window onmousedown={elsewhere} onkeydown={escape} onblur={() => (open = false)} />

<div class="menu" bind:this={root}>
  <button
    type="button"
    class="opener"
    class:open
    aria-label={label}
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="3" cy="8" r="1.4" />
      <circle cx="8" cy="8" r="1.4" />
      <circle cx="13" cy="8" r="1.4" />
    </svg>
  </button>
  {#if open}
    <div class="items" class:upward role="menu">
      {#each items as item (item.label)}
        <button
          type="button"
          role="menuitem"
          class:danger={item.danger}
          onclick={() => {
            open = false;
            item.pick();
          }}
        >
          {item.label}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .menu {
    position: relative;
  }

  .opener {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 7px;
    background: none;
    fill: var(--ink-2);
  }

  .opener:hover,
  .opener.open {
    background: var(--hover);
  }

  .items {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    z-index: 5;
    min-width: 190px;
    padding: 4px;
    border-radius: 9px;
    background: var(--raised);
    box-shadow: var(--shadow);
  }

  .items.upward {
    top: auto;
    bottom: calc(100% + 4px);
  }

  .items button {
    display: block;
    width: 100%;
    padding: 5px 9px;
    border: 0;
    border-radius: 5px;
    background: none;
    text-align: left;
    white-space: nowrap;
  }

  .items button:hover,
  .items button:focus-visible {
    background: var(--chosen);
    outline: none;
  }

  .danger {
    color: var(--bad);
  }
</style>
