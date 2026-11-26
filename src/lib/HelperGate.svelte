<script lang="ts">
  // Roost can do nothing without its helper, so this takes the whole window.

  import { installHelper, type Helper } from "./api";
  import { said } from "./format";

  let { helper }: { helper: Helper } = $props();

  let width = $state(0);
  let busy = $state(false);
  let problem = $state("");

  const copy = $derived(
    helper.state === "outdated"
      ? {
          title: "Update the helper",
          body: "Updating restarts every connection.",
          action: "Update helper",
          working: "Updating…",
        }
      : helper.state === "refused"
        ? {
            title: "The helper is not working",
            body: helper.reason,
            action: "Reinstall helper",
            working: "Reinstalling…",
          }
        : {
            title: "Install the helper",
            body: "It runs the NetBird daemons. Installing it takes your administrator password once.",
            action: "Install helper",
            working: "Installing…",
          },
  );

  async function install() {
    busy = true;
    problem = "";
    try {
      await installHelper();
    } catch (error) {
      problem = said(error);
    }
    busy = false;
  }
</script>

<main data-tauri-drag-region>
  <div class="perch" bind:clientWidth={width} aria-hidden="true">
    {#if width}
      <svg {width} height="96">
        <path class="wire" d="M0 74 Q{width / 2} 94 {width} 74" />
        <g transform="translate({width / 2} 83) scale(0.3)">
          <path d="M-34 -34 L-86 26 L-52 30 L-6 -12 Z" />
          <ellipse cx="0" cy="-64" rx="52" ry="64" transform="rotate(12 0 -64)" />
          <circle cx="26" cy="-132" r="35" />
          <path d="M56 -142 L88 -128 L56 -116 Z" />
        </g>
      </svg>
    {/if}
  </div>
  <h1>{copy.title}</h1>
  <p class="body" class:copyable={helper.state === "refused"}>{copy.body}</p>
  {#if problem}
    <p class="problem copyable">{problem}</p>
  {/if}
  <button type="button" class="button primary" disabled={busy} onclick={install}>
    {busy ? copy.working : copy.action}
  </button>
</main>

<style>
  main {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    height: 100%;
    padding-bottom: 60px;
    text-align: center;
  }

  .perch {
    align-self: stretch;
    height: 96px;
    margin-bottom: 18px;
    pointer-events: none;
  }

  svg {
    display: block;
    fill: var(--ink);
  }

  .wire {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  h1 {
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.01em;
  }

  .body {
    max-width: 330px;
    color: var(--ink-2);
  }

  .problem {
    max-width: 420px;
  }

  .button {
    margin-top: 8px;
  }
</style>
