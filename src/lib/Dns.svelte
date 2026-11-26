<script lang="ts">
  import { setDomains, type Connection } from "./api";
  import { said } from "./format";

  let { connection, connections }: { connection: Connection; connections: Connection[] } =
    $props();

  let adding = $state("");
  let problem = $state("");

  const added = $derived(
    connection.domains.filter((domain) => domain.custom).map((domain) => domain.name),
  );
  const nameservers = $derived(connection.status?.nameservers ?? []);

  /** The connection that answers for a domain this one wanted and did not get. */
  function holder(name: string): string | undefined {
    return connections.find(
      (other) =>
        other.id !== connection.id &&
        other.domains.some((domain) => domain.name === name && domain.active),
    )?.name;
  }

  async function keep(names: string[]): Promise<boolean> {
    problem = "";
    try {
      await setDomains(connection.id, names);
      return true;
    } catch (error) {
      problem = said(error);
      return false;
    }
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const name = adding.trim().toLowerCase();
    if (name && (await keep([...added, name]))) adding = "";
  }
</script>

<form onsubmit={add}>
  <input
    class="field"
    placeholder="corp.example"
    aria-label="Domain"
    spellcheck="false"
    autocomplete="off"
    autocapitalize="off"
    bind:value={adding}
  />
  <button type="submit" class="button" disabled={!adding.trim()}>Add domain</button>
</form>
{#if problem}
  <p class="problem copyable">{problem}</p>
{/if}

{#if connection.domains.length}
  <ul>
    {#each connection.domains as domain (domain.name)}
      {@const other = domain.active ? undefined : holder(domain.name)}
      <li>
        <span class="mark" class:active={domain.active}></span>
        <span class="name copyable">{domain.name}</span>
        <span class="note">
          {#if other}
            Answered by {other}
          {:else if !domain.custom}
            From the network
          {/if}
        </span>
        {#if domain.custom}
          <button
            type="button"
            class="remove"
            aria-label="Remove {domain.name}"
            onclick={() => keep(added.filter((name) => name !== domain.name))}
          >
            <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
              <path d="M1.5 1.5l7 7M8.5 1.5l-7 7" />
            </svg>
          </button>
        {/if}
      </li>
    {/each}
  </ul>
{:else}
  <p class="nothing">No domains</p>
{/if}

{#if nameservers.length}
  <h2>Nameservers</h2>
  <ul>
    {#each nameservers as group (group.servers.join())}
      <li>
        <span class="mark" class:active={group.enabled && !group.error}></span>
        <span class="name figures copyable">{group.servers.join(", ")}</span>
        <span class="note">{group.error || group.domains.join(", ") || "All domains"}</span>
      </li>
    {/each}
  </ul>
{/if}

<style>
  form {
    display: flex;
    gap: 8px;
    margin-bottom: 10px;
  }

  form .field {
    width: 260px;
  }

  .problem {
    margin-bottom: 10px;
  }

  li {
    display: grid;
    grid-template-columns: 7px minmax(0, 1fr) auto 22px;
    align-items: center;
    column-gap: 12px;
    height: 36px;
    border-bottom: 1px solid var(--line);
  }

  .mark {
    width: 7px;
    height: 7px;
    border: 1.3px solid var(--ink-3);
    border-radius: 50%;
  }

  .mark.active {
    border-color: var(--up);
    background: var(--up);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    color: var(--ink-2);
  }

  .remove {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border: 0;
    border-radius: 5px;
    background: none;
    color: var(--ink-3);
  }

  .remove:hover {
    background: var(--hover);
    color: var(--bad);
  }

  .remove path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
  }

  h2 {
    margin: 26px 0 4px;
    font-size: 13px;
    font-weight: 600;
  }
</style>
