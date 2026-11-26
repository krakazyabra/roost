<script lang="ts" module>
  /** What the window shows beside the sidebar: a screen of its own, or a connection by its id. */
  export type View = "dashboard" | "settings" | number;
</script>

<script lang="ts">
  import type { Connection } from "./api";
  import Dot from "./Dot.svelte";
  import { phaseText } from "./format";
  import { app } from "./state.svelte";

  let {
    connections,
    shown,
    onshow,
    onadd,
    onupdate,
  }: {
    connections: Connection[];
    shown: View;
    onshow: (view: View) => void;
    onadd: () => void;
    onupdate: () => void;
  } = $props();
</script>

<nav aria-label="Roost">
  <div class="top" data-tauri-drag-region></div>
  <div class="over">
    <button
      type="button"
      class="row"
      class:chosen={shown === "dashboard"}
      aria-current={shown === "dashboard" ? "page" : undefined}
      onclick={() => onshow("dashboard")}
    >
      <svg class="glyph" width="9" height="9" viewBox="0 0 9 9" aria-hidden="true">
        <path d="M0 0h3.5v3.5H0zM5.5 0H9v3.5H5.5zM0 5.5h3.5V9H0zM5.5 5.5H9V9H5.5z" />
      </svg>
      <span class="name">Dashboard</span>
    </button>
  </div>
  <ul>
    {#each connections as connection (connection.id)}
      <li>
        <button
          type="button"
          class="row"
          class:chosen={connection.id === shown}
          aria-current={connection.id === shown ? "page" : undefined}
          onclick={() => onshow(connection.id)}
        >
          <Dot phase={connection.phase} />
          <span class="name">{connection.name}</span>
          <span class="state">{phaseText[connection.phase]}</span>
        </button>
      </li>
    {/each}
  </ul>
  {#if app.newer}
    <button type="button" class="update" onclick={onupdate}>Update to {app.newer}</button>
  {/if}
  <div class="foot">
    <button type="button" class="add" onclick={onadd}>
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
        <path d="M6 1.5v9M1.5 6h9" />
      </svg>
      Add connection
    </button>
    <button
      type="button"
      class="gear"
      class:chosen={shown === "settings"}
      aria-label="Settings"
      aria-current={shown === "settings" ? "page" : undefined}
      onclick={() => onshow("settings")}
    >
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <circle class="teeth" cx="8" cy="8" r="5.7" />
        <circle class="rim" cx="8" cy="8" r="3.7" />
      </svg>
    </button>
  </div>
</nav>

<style>
  nav {
    display: flex;
    flex: none;
    flex-direction: column;
    width: 230px;
    border-right: 1px solid var(--line);
    background: var(--side);
  }

  /* Room for the window's own buttons, which sit over the page. */
  .top {
    flex: none;
    height: 52px;
  }

  .over {
    flex: none;
    padding: 0 8px 8px;
  }

  .glyph {
    fill: var(--ink-3);
  }

  ul {
    flex: 1;
    padding: 0 8px;
    overflow-y: auto;
  }

  .row {
    display: grid;
    grid-template-columns: 9px minmax(0, 1fr);
    align-items: center;
    column-gap: 10px;
    width: 100%;
    margin-bottom: 2px;
    padding: 7px 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    text-align: left;
  }

  .row:hover {
    background: var(--hover);
  }

  .row.chosen {
    background: var(--chosen);
  }

  .name,
  .state {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    font-weight: 600;
  }

  .state {
    grid-column: 2;
    color: var(--ink-2);
    font-size: 11.5px;
  }

  .update {
    flex: none;
    height: 28px;
    margin: 8px 8px 0;
    border: 0;
    border-radius: 7px;
    background: var(--chosen);
    font-weight: 600;
  }

  .update:hover {
    background: var(--hover);
  }

  .foot {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: space-between;
    padding: 8px;
  }

  .add {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--ink-2);
  }

  .add:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .add path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
  }

  .gear {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--ink-2);
  }

  .gear:hover {
    background: var(--hover);
    color: var(--ink);
  }

  .gear.chosen {
    background: var(--chosen);
    color: var(--ink);
  }

  .gear circle {
    fill: none;
    stroke: currentColor;
  }

  /* Eight teeth: a ring cut into sixteen, every other part left out. */
  .teeth {
    stroke-width: 2.2;
    stroke-dasharray: 2.238;
    stroke-dashoffset: 1.119;
  }

  .rim {
    stroke-width: 1.5;
  }
</style>
