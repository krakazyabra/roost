<script lang="ts">
  import { connect, disconnect, removeConnection, signOut, type Connection } from "./api";
  import Details from "./Details.svelte";
  import Dialog from "./Dialog.svelte";
  import Dns from "./Dns.svelte";
  import { phaseText, rate, said, withoutPrefix } from "./format";
  import Menu from "./Menu.svelte";
  import Networks from "./Networks.svelte";
  import Options from "./Options.svelte";
  import Peers from "./Peers.svelte";
  import { inOrder } from "./peers";
  import { app, traffic } from "./state.svelte";
  import Wire from "./Wire.svelte";

  let {
    connection,
    connections,
    onremoved,
  }: { connection: Connection; connections: Connection[]; onremoved: () => void } = $props();

  const TABS = {
    peers: "Peers",
    networks: "Networks",
    dns: "DNS",
    settings: "Settings",
    details: "Details",
  };

  let tab = $state<keyof typeof TABS>("peers");
  let asking = $state<"key" | "remove" | null>(null);
  let setupKey = $state("");
  /** A request the app turned down, kept with the connection it was about. */
  let refusal = $state<{ id: number; said: string } | null>(null);

  const connected = $derived(connection.phase === "connected");
  const peers = $derived(connected ? inOrder(connection.status?.peers ?? []) : []);
  const reached = $derived(peers.filter((peer) => peer.status === "Connected").length);
  const flow = $derived(traffic(connection.id, app.now));
  const problem = $derived(
    connection.error ?? (refusal?.id === connection.id ? refusal.said : null),
  );

  /** Whether a connect could start from here. */
  const idle = $derived(
    ["signedOut", "sessionExpired", "disconnected", "failed"].includes(connection.phase),
  );

  const tone = $derived(
    connected
      ? "up"
      : connection.phase === "failed"
        ? "bad"
        : ["connecting", "awaitingSignIn", "disconnecting"].includes(connection.phase)
          ? "busy"
          : "",
  );

  async function attempt(request: (id: number) => Promise<unknown>) {
    const { id } = connection;
    refusal = null;
    try {
      await request(id);
    } catch (error) {
      refusal = { id, said: said(error) };
    }
  }

  const more = $derived([
    ...(idle ? [{ label: "Connect with setup key…", pick: () => (asking = "key") }] : []),
    ...(connected || (idle && connection.phase !== "signedOut")
      ? [{ label: "Sign out", pick: () => attempt(signOut) }]
      : []),
    { label: "Remove connection…", danger: true, pick: () => (asking = "remove") },
  ]);

  function close() {
    asking = null;
    setupKey = "";
  }
</script>

<main>
  <header data-tauri-drag-region>
    <div class="title" data-tauri-drag-region>
      <h1 data-tauri-drag-region>{connection.name}</h1>
      <p class="facts" data-tauri-drag-region>
        <span class={tone}>{phaseText[connection.phase]}</span>
        {#if connected && connection.status}
          <span class="copyable figures">{withoutPrefix(connection.status.address)}</span>
          <span class="count figures">{reached} of {peers.length} peers</span>
          <span class="figures">↓ {rate(flow.down)}</span>
          <span class="figures">↑ {rate(flow.up)}</span>
        {/if}
      </p>
    </div>
    {#if connected}
      <button type="button" class="button" onclick={() => attempt(disconnect)}>Disconnect</button>
    {:else if connection.phase === "connecting" || connection.phase === "awaitingSignIn"}
      <button type="button" class="button" onclick={() => attempt(disconnect)}>Cancel</button>
    {:else if connection.phase === "disconnecting"}
      <button type="button" class="button" disabled>Disconnecting…</button>
    {:else}
      <button
        type="button"
        class="button primary"
        disabled={!idle}
        onclick={() => attempt((id) => connect(id))}
      >
        {connection.phase === "signedOut" || connection.phase === "sessionExpired"
          ? "Sign in"
          : "Connect"}
      </button>
    {/if}
    <Menu label="More" items={more} />
  </header>

  {#if problem}
    <p class="problem copyable">{problem}</p>
  {/if}

  <Wire {peers} />

  <div class="tabs" role="tablist">
    {#each Object.entries(TABS) as [key, label] (key)}
      <button
        type="button"
        role="tab"
        aria-selected={tab === key}
        onclick={() => (tab = key as keyof typeof TABS)}
      >
        {label}
      </button>
    {/each}
  </div>

  <div class="content" role="tabpanel">
    {#key connection.id}
      {#if tab === "peers"}
        <Peers {peers} now={app.now} />
      {:else if tab === "networks"}
        <Networks id={connection.id} networks={connected ? (connection.status?.networks ?? []) : []} />
      {:else if tab === "dns"}
        <Dns {connection} {connections} />
      {:else if tab === "settings"}
        <Options connections={[connection]} />
      {:else}
        <Details {connection} now={app.now} />
      {/if}
    {/key}
  </div>
</main>

{#if asking === "key"}
  <Dialog
    title="Connect with setup key"
    action="Connect"
    run={async () => {
      await connect(connection.id, setupKey);
      close();
    }}
    onclose={close}
  >
    <label>
      Setup key
      <input
        class="field"
        type="password"
        required
        autocomplete="off"
        spellcheck="false"
        bind:value={setupKey}
      />
    </label>
  </Dialog>
{:else if asking === "remove"}
  <Dialog
    title="Remove {connection.name}?"
    action="Remove"
    working="Removing…"
    danger
    run={async () => {
      await removeConnection(connection.id);
      close();
      onremoved();
    }}
    onclose={close}
  >
    <p>Its keys, sign-in and logs are deleted.</p>
  </Dialog>
{/if}

<style>
  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  header {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
    padding: 24px 20px 8px 28px;
  }

  .title {
    flex: 1;
    min-width: 0;
  }

  h1 {
    overflow: hidden;
    font-size: 22px;
    font-weight: 600;
    letter-spacing: -0.01em;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .facts {
    display: flex;
    gap: 16px;
    margin-top: 2px;
    overflow: hidden;
    color: var(--ink-2);
    white-space: nowrap;
  }

  /* The wire below shows the same, and a narrow window has no room for both. */
  @media (max-width: 880px) {
    .count {
      display: none;
    }
  }

  .up {
    color: var(--up);
  }

  .busy {
    color: var(--busy);
  }

  .bad {
    color: var(--bad);
  }

  .problem {
    flex: none;
    margin: 4px 28px 0;
  }

  .tabs {
    display: flex;
    flex: none;
    gap: 2px;
    padding: 6px 18px 12px;
  }

  .tabs button {
    height: 26px;
    padding: 0 10px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--ink-2);
  }

  .tabs button:hover {
    color: var(--ink);
  }

  .tabs button[aria-selected="true"] {
    background: var(--chosen);
    color: var(--ink);
    font-weight: 600;
  }

  .content {
    flex: 1;
    padding: 2px 28px 28px;
    overflow-y: auto;
  }
</style>
