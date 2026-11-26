<script lang="ts">
  import { route, type Network } from "./api";
  import { said } from "./format";
  import Switch from "./Switch.svelte";

  let { id, networks }: { id: number; networks: Network[] } = $props();

  /** What the user just asked for, shown until the daemon reports the same. */
  let asked = $state<Record<string, boolean>>({});
  let problem = $state("");

  $effect(() => {
    for (const network of networks) {
      if (asked[network.id] === network.selected) delete asked[network.id];
    }
  });

  async function choose(network: string, selected: boolean) {
    asked[network] = selected;
    problem = "";
    try {
      await route(id, network, selected);
    } catch (error) {
      delete asked[network];
      problem = said(error);
    }
  }
</script>

{#if !networks.length}
  <p class="nothing">No routed networks</p>
{:else}
  {#if problem}
    <p class="problem copyable">{problem}</p>
  {/if}
  <ul>
    {#each networks as network (network.id)}
      <li>
        <span class="name">{network.id}</span>
        <span class="where figures copyable">{network.range || network.domains.join(", ")}</span>
        <Switch
          label="Use {network.id}"
          checked={asked[network.id] ?? network.selected}
          onchange={(selected) => choose(network.id, selected)}
        />
      </li>
    {/each}
  </ul>
{/if}

<style>
  .problem {
    margin-bottom: 10px;
  }

  li {
    display: grid;
    grid-template-columns: minmax(0, 220px) minmax(0, 1fr) auto;
    align-items: center;
    column-gap: 16px;
    height: 40px;
    border-bottom: 1px solid var(--line);
  }

  .name {
    overflow: hidden;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .where {
    overflow: hidden;
    color: var(--ink-2);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
