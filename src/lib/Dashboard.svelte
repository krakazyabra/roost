<script lang="ts">
  // Every connection at once: what state each is in, what goes through it, and whom it reaches.

  import { connect, disconnect, type Connection, type Peer, type Relay } from "./api";
  import { bytes, phaseText, rate, said, toneOf, withoutPrefix } from "./format";
  import Peers from "./Peers.svelte";
  import { inOrder, type Listed } from "./peers";
  import { app, traffic } from "./state.svelte";
  import Switch from "./Switch.svelte";
  import Traffic from "./Traffic.svelte";

  let { connections, onopen }: { connections: Connection[]; onopen: (id: number) => void } =
    $props();

  /** What a connection said when it would not be switched. */
  let refusals = $state<Record<number, string>>({});

  const up = $derived(connections.filter((each) => each.phase === "connected" && each.status));
  const flow = $derived(
    up.reduce(
      (sum, each) => {
        const now = traffic(each.id, app.now);
        return { down: sum.down + now.down, up: sum.up + now.up };
      },
      { down: 0, up: 0 },
    ),
  );
  const peers = $derived<Listed[]>(
    inOrder(
      up.flatMap((each) =>
        (each.status?.peers ?? []).map((peer) => ({
          ...peer,
          connection: up.length > 1 ? each.name : undefined,
        })),
      ),
    ),
  );

  /** A tunnel that is up or on its way there has its switch on. */
  const wanted = (connection: Connection) =>
    ["connected", "connecting", "awaitingSignIn"].includes(connection.phase);

  async function turn(id: number, on: boolean) {
    delete refusals[id];
    try {
      await (on ? connect(id) : disconnect(id));
    } catch (error) {
      refusals[id] = said(error);
    }
  }

  const total = (all: Peer[], pick: (peer: Peer) => number) =>
    all.reduce((sum, peer) => sum + pick(peer), 0);

  function reach(relays: Relay[]): "on" | "some" | "off" {
    const available = relays.filter((relay) => relay.available).length;
    return available === relays.length ? "on" : available ? "some" : "off";
  }
</script>

{#snippet server(label: string, state: "on" | "some" | "off", error: string)}
  <span title={error || undefined}><span class="mark {state}"></span>{label}</span>
{/snippet}

<main class="screen">
  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>Dashboard</h1>
    <p class="facts" data-tauri-drag-region>
      <span class="figures">{up.length} of {connections.length} connected</span>
      {#if up.length}
        <span class="figures">↓ {rate(flow.down)}</span>
        <span class="figures">↑ {rate(flow.up)}</span>
      {/if}
      {#if app.version}
        <span class="version figures copyable">Roost {app.version}</span>
      {/if}
    </p>
  </header>
  <div class="content">
    <ul>
      {#each connections as connection (connection.id)}
        {@const status = connection.phase === "connected" ? connection.status : null}
        {@const problem = connection.error ?? refusals[connection.id]}
        <li>
          <div class="toggle">
            <Switch
              large
              label={connection.name}
              checked={wanted(connection)}
              tone={status ? "up" : "busy"}
              disabled={connection.phase === "disconnecting" || connection.phase === "notRunning"}
              onchange={(on) => turn(connection.id, on)}
            />
          </div>
          <div class="about">
            <button type="button" class="name" onclick={() => onopen(connection.id)}>
              {connection.name}
            </button>
            <p>
              <span class={toneOf(connection.phase)}>{phaseText[connection.phase]}</span>
              {#if status}
                <span class="copyable figures">{withoutPrefix(status.address)}</span>
              {/if}
            </p>
            {#if status}
              {@const reached = status.peers.filter((peer) => peer.status === "Connected").length}
              {@const routed = status.networks.filter((network) => network.selected).length}
              <p class="host copyable">{status.fqdn}</p>
              <p class="figures">
                <span>{reached} of {status.peers.length} peers</span>
                {#if status.networks.length}
                  <span>{routed} of {status.networks.length} networks</span>
                {/if}
              </p>
              <p class="figures">
                <span>{bytes(total(status.peers, (peer) => peer.received))} received</span>
                <span>{bytes(total(status.peers, (peer) => peer.sent))} sent</span>
              </p>
              <p>
                {@render server(
                  "Management",
                  status.management.connected ? "on" : "off",
                  status.management.error,
                )}
                {@render server("Signal", status.signal.connected ? "on" : "off", status.signal.error)}
                {#if status.relays.length}
                  {@const available = status.relays.filter((relay) => relay.available).length}
                  {@render server(
                    `Relays ${available} of ${status.relays.length}`,
                    reach(status.relays),
                    status.relays.find((relay) => relay.error)?.error ?? "",
                  )}
                {/if}
              </p>
            {/if}
          </div>
          {#if status}
            <div class="flow">
              <Traffic id={connection.id} />
            </div>
          {/if}
          {#if problem}
            <p class="problem copyable">{problem}</p>
          {/if}
        </li>
      {/each}
    </ul>
    {#if peers.length}
      <h2>Peers</h2>
      <Peers {peers} now={app.now} />
    {/if}
  </div>
</main>

<style>
  .version {
    margin-left: auto;
    color: var(--ink-3);
  }

  li {
    display: grid;
    grid-template-columns: 44px 272px minmax(0, 1fr);
    align-items: start;
    column-gap: 16px;
    padding: 16px 0;
  }

  li + li {
    border-top: 1px solid var(--line);
  }

  /* The switch is taller than the name it stands beside. */
  .toggle {
    margin-top: -2px;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .name {
    align-self: flex-start;
    max-width: 100%;
    padding: 0;
    overflow: hidden;
    border: 0;
    background: none;
    font-size: 15px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name:hover {
    color: var(--accent);
  }

  .about p {
    display: flex;
    gap: 12px;
    overflow: hidden;
    color: var(--ink-2);
    white-space: nowrap;
  }

  .about .host {
    display: block;
    color: var(--ink-3);
    text-overflow: ellipsis;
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

  /* The same marks as a peer has: filled for reached, a ring for not. */
  .mark {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 6px;
    border: 1.3px solid var(--bad);
    border-radius: 50%;
  }

  .mark.on {
    border-color: var(--up);
    background: var(--up);
  }

  .mark.some {
    border-color: var(--busy);
  }

  .problem {
    grid-column: 2 / -1;
    margin-top: 10px;
  }

  h2 {
    margin: 22px 0 12px;
    font-size: 15px;
    font-weight: 600;
  }

  /* In a narrow window the traffic goes under what it is the traffic of. */
  @media (max-width: 920px) {
    li {
      grid-template-columns: 44px minmax(0, 1fr);
    }

    .flow {
      grid-column: 2;
      margin-top: 12px;
    }

    .problem {
      grid-column: 2;
    }
  }
</style>
