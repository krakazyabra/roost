<script lang="ts">
  import AddConnection from "./lib/AddConnection.svelte";
  import ConnectionPage from "./lib/ConnectionPage.svelte";
  import { update } from "./lib/api";
  import Dashboard from "./lib/Dashboard.svelte";
  import Dialog from "./lib/Dialog.svelte";
  import HelperGate from "./lib/HelperGate.svelte";
  import Settings from "./lib/Settings.svelte";
  import Sidebar, { type View } from "./lib/Sidebar.svelte";
  import { app, start } from "./lib/state.svelte";

  start();

  let view = $state<View>("dashboard");
  let adding = $state(false);
  let updating = $state(false);

  const ready = $derived(app.overview?.helper.state === "ready");
  const connections = $derived(app.overview?.connections ?? []);
  /** The connection on show. Once it is removed, the dashboard is shown in its place. */
  const shown = $derived(connections.find((each) => each.id === view));

  function keys(event: KeyboardEvent) {
    if (!ready || !event.metaKey) return;
    if (event.key === "n") adding = true;
    else if (event.key === ",") view = "settings";
    else return;
    event.preventDefault();
  }
</script>

<svelte:window onkeydown={keys} />

{#if app.overview && !ready}
  <HelperGate helper={app.overview.helper} />
{:else if app.overview}
  <div class="window">
    <Sidebar
      {connections}
      shown={shown?.id ?? (view === "settings" ? view : "dashboard")}
      onshow={(next) => (view = next)}
      onadd={() => (adding = true)}
      onupdate={() => (updating = true)}
    />
    {#if view === "settings"}
      <Settings {connections} />
    {:else if shown}
      <!-- The helper hands the id of a removed connection out again, so the view lets go of it. -->
      <ConnectionPage connection={shown} {connections} onremoved={() => (view = "dashboard")} />
    {:else if connections.length}
      <Dashboard {connections} onopen={(id) => (view = id)} />
    {:else}
      <main data-tauri-drag-region>
        <p>No connections</p>
        <button type="button" class="button primary" onclick={() => (adding = true)}>
          Add connection
        </button>
      </main>
    {/if}
  </div>
  {#if adding}
    <AddConnection
      onclose={() => (adding = false)}
      onadded={(id) => {
        view = id;
        adding = false;
      }}
    />
  {/if}
  {#if updating}
    <Dialog
      title="Update to Roost {app.newer}?"
      action="Update"
      working="Updating…"
      run={async () => {
        await update();
        updating = false;
      }}
      onclose={() => (updating = false)}
    >
      <p>
        Roost restarts, and every connection is down until it is back. The new version then asks
        to install its helper, with an administrator password.
      </p>
    </Dialog>
  {/if}
{/if}

<style>
  .window {
    display: flex;
    height: 100%;
  }

  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    color: var(--ink-2);
  }
</style>
