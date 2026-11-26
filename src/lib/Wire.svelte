<script lang="ts">
  // The wire under a connection's name, with its peers perched on it: a filled
  // dot is connected directly, a green ring through a relay, a grey ring is idle.

  import type { Peer } from "./api";
  import { host } from "./format";
  import { linkOf, linkText } from "./peers";

  let { peers }: { peers: Peer[] } = $props();

  const HEIGHT = 30;
  const REST = 19;
  const SAG = 5;
  /** Where the first peer sits: in line with the text above and below. */
  const EDGE = 28;
  const APART = 15;

  let width = $state(0);

  const perched = $derived.by(() => {
    const step = Math.min(APART, (width - 2 * EDGE) / Math.max(1, peers.length));
    const size = Math.max(1.2, Math.min(4, step * 0.36));
    return peers.map((peer, index) => {
      const x = EDGE + size + step * index;
      const along = width ? x / width : 0;
      const link = linkOf(peer);
      return {
        key: peer.publicKey,
        x,
        y: REST + 4 * SAG * along * (1 - along) - size - 1,
        r: link === "direct" ? size : size - 0.65,
        link,
        says: `${host(peer.fqdn)[0]}: ${linkText[link].toLowerCase()}`,
      };
    });
  });
</script>

<div class="wire" bind:clientWidth={width} aria-hidden="true">
  {#if width}
    <svg {width} height={HEIGHT}>
      <path d="M0 {REST} Q{width / 2} {REST + 2 * SAG} {width} {REST}" />
      {#each perched as bird (bird.key)}
        <circle class={bird.link} cx={bird.x} cy={bird.y} r={bird.r}>
          <title>{bird.says}</title>
        </circle>
      {/each}
    </svg>
  {/if}
</div>

<style>
  .wire {
    flex: none;
    height: 30px;
  }

  svg {
    display: block;
  }

  path {
    fill: none;
    stroke: var(--line-strong);
    stroke-width: 1.5;
  }

  circle {
    fill: none;
    stroke-width: 1.3;
  }

  .direct {
    fill: var(--up);
  }

  .relayed {
    stroke: var(--up);
  }

  .trying {
    stroke: var(--busy);
  }

  .idle {
    stroke: var(--ink-3);
  }
</style>
