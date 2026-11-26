<script lang="ts">
  import { ago, bytes, host, latency } from "./format";
  import { linkOf, linkText, type Listed } from "./peers";

  let { peers, now }: { peers: Listed[]; now: number } = $props();

  /** Fewer than this fit on a screen, and finding one takes no search. */
  const MANY = 9;

  const SHOWN = { all: "All", connected: "Connected", rest: "Not connected" };
  type Shown = keyof typeof SHOWN;
  const WHICH = Object.keys(SHOWN) as Shown[];

  let query = $state("");
  let showing = $state<Shown>("all");
  let opened = $state<string | null>(null);

  const narrowing = $derived(peers.length >= MANY);
  /** Peers of several connections are listed with the connection each is of. */
  const several = $derived(peers.some((peer) => peer.connection));
  const reached = $derived(peers.filter((peer) => peer.status === "Connected").length);
  const counts = $derived<Record<Shown, number>>({
    all: peers.length,
    connected: reached,
    rest: peers.length - reached,
  });

  const found = $derived.by(() => {
    if (!narrowing) return peers;
    const wanted = query.trim().toLowerCase();
    return peers.filter((peer) => {
      if (showing !== "all" && (peer.status === "Connected") !== (showing === "connected")) {
        return false;
      }
      return (
        !wanted ||
        peer.fqdn.toLowerCase().includes(wanted) ||
        peer.address.includes(wanted) ||
        peer.connection?.toLowerCase().includes(wanted)
      );
    });
  });

  /** The same peer may be in two networks, and is then listed for each. */
  const key = (peer: Listed) => `${peer.connection ?? ""}/${peer.publicKey}`;

  const endpoint = (address: string, kind: string) => (kind ? `${address} (${kind})` : address);
</script>

{#if !peers.length}
  <p class="nothing">No peers</p>
{:else}
  {#if narrowing}
    <div class="tools">
      <input
        class="field search"
        type="search"
        placeholder="Find a peer"
        aria-label="Find a peer"
        spellcheck="false"
        bind:value={query}
      />
      <div class="shown" role="group" aria-label="Show">
        {#each WHICH as which (which)}
          <button
            type="button"
            aria-pressed={showing === which}
            onclick={() => (showing = which)}
          >
            {SHOWN[which]} <span class="figures">{counts[which]}</span>
          </button>
        {/each}
      </div>
    </div>
  {/if}
  <div class="list" class:several>
    <div class="head" aria-hidden="true">
      <span></span>
      <span>Peer</span>
      {#if several}
        <span>Connection</span>
      {/if}
      <span>Address</span>
      <span class="link">Link</span>
      <span class="number">Latency</span>
      <span class="number traffic">Received</span>
      <span class="number traffic">Sent</span>
    </div>
    <ul>
      {#each found as peer (key(peer))}
        {@const [name, zone] = host(peer.fqdn)}
        {@const link = linkOf(peer)}
        {@const open = opened === key(peer)}
        <li>
          <button
            type="button"
            class="row"
            aria-expanded={open}
            onclick={() => (opened = open ? null : key(peer))}
          >
            <span class="mark {link}"></span>
            <span class="who"><span class="name">{name}</span><span class="zone">{zone}</span></span>
            {#if several}
              <span class="of">{peer.connection}</span>
            {/if}
            <span class="figures">{peer.address}</span>
            <span class="link">{linkText[link]}</span>
            <span class="number figures">{latency(peer.latencyMs)}</span>
            <span class="number traffic figures">{peer.received ? bytes(peer.received) : ""}</span>
            <span class="number traffic figures">{peer.sent ? bytes(peer.sent) : ""}</span>
          </button>
          {#if open}
            <dl class="copyable">
              <dt>Public key</dt>
              <dd class="code">{peer.publicKey}</dd>
              {#if peer.localEndpoint}
                <dt>Local endpoint</dt>
                <dd class="figures">{endpoint(peer.localEndpoint, peer.localCandidate)}</dd>
              {/if}
              {#if peer.remoteEndpoint}
                <dt>Remote endpoint</dt>
                <dd class="figures">{endpoint(peer.remoteEndpoint, peer.remoteCandidate)}</dd>
              {/if}
              {#if peer.relay}
                <dt>Relay</dt>
                <dd>{peer.relay}</dd>
              {/if}
              <dt>Last handshake</dt>
              <dd>{ago(peer.lastHandshake, now)}</dd>
              {#if peer.statusSince}
                <dt>Status changed</dt>
                <dd>{ago(peer.statusSince, now)}</dd>
              {/if}
              {#if peer.address6}
                <dt>IPv6</dt>
                <dd class="figures">{peer.address6}</dd>
              {/if}
              {#if peer.networks.length}
                <dt>Routes</dt>
                <dd class="figures">{peer.networks.join(", ")}</dd>
              {/if}
              {#if peer.quantumResistant}
                <dt>Encryption</dt>
                <dd>Quantum-resistant</dd>
              {/if}
            </dl>
          {/if}
        </li>
      {:else}
        <li class="nothing">No peer matches</li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 14px;
  }

  .search {
    flex: 0 1 240px;
    min-width: 120px;
  }

  .shown {
    display: flex;
    flex: none;
    gap: 2px;
  }

  .shown button {
    height: 26px;
    padding: 0 10px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--ink-2);
    white-space: nowrap;
  }

  .shown button:hover {
    color: var(--ink);
  }

  .shown button[aria-pressed="true"] {
    background: var(--chosen);
    color: var(--ink);
    font-weight: 600;
  }

  .shown span {
    color: var(--ink-3);
    font-weight: 400;
  }

  /* Rows reach past the text on both sides, so that it stays in line with the page. */
  .list {
    margin: 0 -10px;
  }

  .head,
  .row {
    display: grid;
    grid-template-columns: 7px minmax(0, 1fr) 108px 78px 60px 76px 76px;
    align-items: center;
    column-gap: 12px;
    padding: 0 10px;
  }

  .head {
    padding-bottom: 6px;
    color: var(--ink-3);
    font-size: 11.5px;
  }

  .row {
    width: 100%;
    height: 32px;
    border: 0;
    border-radius: 7px;
    background: none;
    text-align: left;
  }

  .row:hover,
  .row[aria-expanded="true"] {
    background: var(--hover);
  }

  .mark {
    width: 7px;
    height: 7px;
    border: 1.3px solid var(--ink-3);
    border-radius: 50%;
  }

  .mark.direct {
    border-color: var(--up);
    background: var(--up);
  }

  .mark.relayed {
    border-color: var(--up);
  }

  .mark.trying {
    border-color: var(--busy);
  }

  .who {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    font-weight: 500;
  }

  .zone {
    color: var(--ink-3);
  }

  .link,
  .of {
    color: var(--ink-2);
  }

  .of {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Beside its connection a peer is told by name and address; the mark says how it is linked. */
  .several .head,
  .several .row {
    grid-template-columns: 7px minmax(0, 1fr) 96px 108px 60px 76px 76px;
  }

  .several .link {
    display: none;
  }

  .number {
    text-align: right;
  }

  /* In a narrow window the mark alone says how a peer is linked. */
  @media (max-width: 880px) {
    .head,
    .row {
      grid-template-columns: 7px minmax(0, 1fr) 108px 60px 76px 76px;
    }

    .link {
      display: none;
    }

    .several .head,
    .several .row {
      grid-template-columns: 7px minmax(0, 1fr) 96px 108px 60px;
    }

    .several .traffic {
      display: none;
    }
  }

  dl {
    display: grid;
    grid-template-columns: 124px minmax(0, 1fr);
    gap: 4px 12px;
    padding: 8px 10px 14px 29px;
    font-size: 12px;
  }

  dt {
    color: var(--ink-2);
  }

  dd {
    overflow-wrap: anywhere;
  }

  .code {
    font-family: ui-monospace, "SF Mono", Menlo, monospace;
    font-size: 11.5px;
  }
</style>
