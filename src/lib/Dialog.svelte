<script lang="ts">
  import type { Snippet } from "svelte";

  import { said } from "./format";

  let {
    title,
    action,
    working = action,
    danger = false,
    run,
    onclose,
    children,
  }: {
    title: string;
    /** What the confirming button says and does; the dialog stays open if it fails. */
    action: string;
    /** What that button says while it works, when the wait is long enough to read. */
    working?: string;
    danger?: boolean;
    run: () => Promise<unknown>;
    onclose: () => void;
    children?: Snippet;
  } = $props();

  let panel: HTMLFormElement;
  let busy = $state(false);
  let problem = $state("");

  $effect(() => panel.querySelector<HTMLElement>("input, button")?.focus());

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    problem = "";
    try {
      await run();
    } catch (error) {
      problem = said(error);
    }
    busy = false;
  }

  function keys(event: KeyboardEvent) {
    if (event.key === "Escape") return onclose();
    if (event.key !== "Tab") return;
    // Focus stays inside while the dialog is up.
    const stops = [...panel.querySelectorAll<HTMLElement>("input, button:not(:disabled)")];
    const edge = event.shiftKey ? stops[0] : stops[stops.length - 1];
    if (document.activeElement === edge) {
      event.preventDefault();
      (event.shiftKey ? stops[stops.length - 1] : stops[0]).focus();
    }
  }
</script>

<svelte:window onkeydown={keys} />

<div
  class="veil"
  role="presentation"
  onmousedown={(event) => event.target === event.currentTarget && onclose()}
>
  <form class="panel" aria-label={title} bind:this={panel} onsubmit={submit}>
    <h2>{title}</h2>
    {@render children?.()}
    {#if problem}
      <p class="problem copyable">{problem}</p>
    {/if}
    <div class="buttons">
      <button type="button" class="button" onclick={onclose}>Cancel</button>
      <button type="submit" class="button {danger ? 'danger' : 'primary'}" disabled={busy}>
        {busy ? working : action}
      </button>
    </div>
  </form>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: grid;
    place-items: center;
    background: var(--veil);
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: 14px;
    width: 380px;
    padding: 22px;
    border-radius: 13px;
    background: var(--paper);
    box-shadow: var(--shadow);
  }

  h2 {
    font-size: 15px;
    font-weight: 600;
  }

  .panel :global(label) {
    display: flex;
    flex-direction: column;
    gap: 5px;
    color: var(--ink-2);
  }

  .panel :global(.field) {
    color: var(--ink);
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
</style>
