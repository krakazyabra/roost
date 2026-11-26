<script lang="ts">
  import { openAtLogin, opensAtLogin, uninstallHelper, type Connection } from "./api";
  import Dialog from "./Dialog.svelte";
  import { said } from "./format";
  import Options from "./Options.svelte";
  import Switch from "./Switch.svelte";

  let { connections }: { connections: Connection[] } = $props();

  let uninstalling = $state(false);
  /** Whether Roost opens at login. Nothing until the Rust side has said. */
  let atLogin = $state<boolean | null>(null);
  let problem = $state("");

  void opensAtLogin().then((opens) => (atLogin = opens));

  async function open(on: boolean) {
    problem = "";
    try {
      await openAtLogin(on);
      atLogin = on;
    } catch (error) {
      problem = said(error);
    }
  }
</script>

<main class="screen">
  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>Settings</h1>
  </header>
  <div class="content">
    {#if connections.length}
      <Options {connections} />
    {/if}
    <h2 class:first={!connections.length}>Roost</h2>
    <p class="row">
      <span>Open at login <small>in the menu bar, window closed</small></span>
      <Switch
        label="Open at login"
        checked={atLogin ?? false}
        disabled={atLogin === null}
        onchange={open}
      />
    </p>
    {#if problem}
      <p class="problem copyable">{problem}</p>
    {/if}
    <button type="button" class="button" onclick={() => (uninstalling = true)}>
      Uninstall helper…
    </button>
  </div>
</main>

{#if uninstalling}
  <Dialog
    title="Uninstall the helper?"
    action="Uninstall"
    working="Uninstalling…"
    danger
    run={async () => {
      await uninstallHelper();
      uninstalling = false;
    }}
    onclose={() => (uninstalling = false)}
  >
    <p>Every connection is removed, along with its keys and sign-in.</p>
  </Dialog>
{/if}

<style>
  h2 {
    padding: 28px 0 10px;
    font-size: inherit;
    font-weight: 600;
  }

  h2.first {
    padding-top: 6px;
  }

  /* A row of the table of options above, and as wide. */
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    max-width: 460px;
    height: 40px;
    margin-bottom: 16px;
    border-bottom: 1px solid var(--line);
  }

  small {
    margin-left: 6px;
    color: var(--ink-3);
    font-size: inherit;
  }

  .problem {
    max-width: 460px;
    margin-bottom: 16px;
  }
</style>
