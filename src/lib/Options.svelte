<script lang="ts">
  // The settings each daemon keeps, one column a connection.

  import {
    configure,
    setPreSharedKey,
    settings as stored,
    type Connection,
    type Settings,
  } from "./api";
  import Dialog from "./Dialog.svelte";
  import { said } from "./format";
  import Switch from "./Switch.svelte";

  let { connections }: { connections: Connection[] } = $props();

  /** The settings that are either on or off. */
  type Flag = { [Key in keyof Settings]: Settings[Key] extends boolean ? Key : never }[keyof Settings];

  type Row =
    /** `under` names the setting this one means nothing without. */
    | { label: string; flag: Flag; under?: Flag }
    | { label: string; amount: "mtu" | "sshSignInKept"; least: number; most?: number }
    | { label: string; key: true };

  const GROUPS: [string, Row[]][] = [
    [
      "Connection",
      [
        { label: "Connect on startup", flag: "connectOnStart" },
        { label: "Reconnect when the network changes", flag: "networkMonitor" },
      ],
    ],
    [
      "Network",
      [
        { label: "Use routed networks", flag: "clientRoutes" },
        { label: "Route traffic for other peers", flag: "serverRoutes" },
        { label: "IPv6", flag: "ipv6" },
        { label: "MTU", amount: "mtu", least: 576, most: 8192 },
      ],
    ],
    [
      "Security",
      [
        { label: "Block inbound connections", flag: "blockInbound" },
        { label: "Block access to the local network", flag: "blockLanAccess" },
        { label: "Quantum-resistant encryption", flag: "quantumResistance" },
        { label: "Accept peers without it", flag: "quantumPermissive", under: "quantumResistance" },
        { label: "Pre-shared key", key: true },
      ],
    ],
    [
      "SSH",
      [
        { label: "SSH server", flag: "sshServer" },
        { label: "Root login", flag: "sshRoot", under: "sshServer" },
        { label: "SFTP", flag: "sshSftp", under: "sshServer" },
        { label: "Local port forwarding", flag: "sshLocalForwarding", under: "sshServer" },
        { label: "Remote port forwarding", flag: "sshRemoteForwarding", under: "sshServer" },
        { label: "Require a network sign-in", flag: "sshSignIn", under: "sshServer" },
        { label: "Keep my SSH sign-in, seconds", amount: "sshSignInKept", least: 0 },
      ],
    ],
  ];

  /** What each daemon last said its settings are. */
  let held = $state<Record<number, Settings>>({});
  /** What is on its way to a daemon, and shows in place of its own until it has answered. */
  let wanted = $state<Record<number, Settings>>({});
  let problem = $state("");
  /** The connection a pre-shared key is being typed in for. */
  let keyed = $state<Connection | null>(null);
  let key = $state("");

  const several = $derived(connections.length > 1);
  const running = $derived(
    connections
      .filter((each) => each.phase !== "notRunning")
      .map((each) => each.id)
      .join(),
  );
  const of = (connection: Connection) =>
    connection.phase === "notRunning" ? undefined : (wanted[connection.id] ?? held[connection.id]);

  // The daemons keep the settings, so there are none to show until they answer.
  $effect(() => {
    let wanted = true;
    for (const id of running ? running.split(",").map(Number) : []) {
      stored(id).then(
        (settings) => {
          if (wanted) held[id] = settings;
        },
        (error) => {
          if (wanted) problem = said(error);
        },
      );
    }
    return () => {
      wanted = false;
    };
  });

  /** A daemon is put one thing at a time, and what is asked of it meanwhile goes with the next. */
  async function save(id: number, change: Partial<Settings>) {
    const underway = id in wanted;
    wanted[id] = { ...(wanted[id] ?? held[id]), ...change };
    problem = "";
    if (underway) return;
    try {
      let sent: Settings;
      do {
        sent = wanted[id];
        // An administrator who backs out of the prompt leaves it all as it was.
        if (!(await configure(id, sent))) break;
        // The daemon has the last word on what was saved.
        held[id] = await stored(id);
      } while (wanted[id] !== sent);
    } catch (error) {
      problem = said(error);
    }
    delete wanted[id];
  }

  function count(id: number, row: Extract<Row, { amount: string }>, field: HTMLInputElement) {
    const amount = Number(field.value);
    if (field.value.trim() && Number.isInteger(amount) && amount >= 0) {
      void save(id, { [row.amount]: amount });
    } else {
      field.value = String(held[id][row.amount]);
    }
  }

  async function preShare(id: number, to: string) {
    await setPreSharedKey(id, to);
    held[id] = await stored(id);
    keyed = null;
    key = "";
  }

  async function forget(id: number) {
    try {
      await preShare(id, "");
    } catch (error) {
      // Said where it can be read, which is not under an open dialog.
      keyed = null;
      problem = said(error);
    }
  }
</script>

{#if !several && !of(connections[0])}
  {#if connections[0].phase === "notRunning"}
    <p class="nothing">Daemon not running</p>
  {/if}
{:else}
  <table class:several>
    {#if several}
      <thead>
        <tr>
          <td></td>
          {#each connections as connection (connection.id)}
            <th scope="col" title={connection.name}>
              {connection.name}
              {#if connection.phase === "notRunning"}
                <span class="down">Not running</span>
              {/if}
            </th>
          {/each}
        </tr>
      </thead>
    {/if}
    {#each GROUPS as [title, rows] (title)}
      <tbody>
        <tr>
          <th class="group" scope="rowgroup">{title}</th>
          <td class="group" colspan={connections.length}></td>
        </tr>
        {#each rows as row (row.label)}
          <tr>
            <th scope="row" class:under={"under" in row && row.under}>{row.label}</th>
            {#each connections as connection (connection.id)}
              {@const settings = of(connection)}
              {@const label = several ? `${row.label}, ${connection.name}` : row.label}
              <td>
                {#if !settings}
                  <!-- A daemon that is not running has nothing to set. -->
                {:else if "flag" in row}
                  <Switch
                    {label}
                    checked={settings[row.flag]}
                    disabled={row.under ? !settings[row.under] : false}
                    onchange={(on) => save(connection.id, { [row.flag]: on })}
                  />
                {:else if "amount" in row}
                  <input
                    class="field figures"
                    type="number"
                    aria-label={label}
                    min={row.least}
                    max={row.most}
                    value={settings[row.amount]}
                    onchange={(event) => count(connection.id, row, event.currentTarget)}
                  />
                {:else}
                  <button
                    type="button"
                    class="button"
                    aria-label="{label}, {settings.preSharedKey ? 'replace' : 'set'}"
                    onclick={() => (keyed = connection)}
                  >
                    {settings.preSharedKey ? "Replace…" : "Set…"}
                  </button>
                {/if}
              </td>
            {/each}
          </tr>
        {/each}
      </tbody>
    {/each}
  </table>
  {#if connections.some((each) => each.phase === "connected")}
    <p class="note">Changes apply on the next connect.</p>
  {/if}
{/if}
{#if problem}
  <div class="trouble"><p class="problem copyable">{problem}</p></div>
{/if}

{#if keyed}
  {@const { id, name } = keyed}
  <Dialog
    title="Pre-shared key for {name}"
    action="Save"
    run={() => preShare(id, key)}
    onclose={() => {
      keyed = null;
      key = "";
    }}
  >
    <label>
      Key
      <input
        class="field"
        type="password"
        required
        autocomplete="off"
        spellcheck="false"
        bind:value={key}
      />
    </label>
    {#if held[id]?.preSharedKey}
      <button type="button" class="remove" onclick={() => forget(id)}>Remove the key</button>
    {/if}
  </Dialog>
{/if}

<style>
  /* The table is longer than the window, so what went wrong stays in sight at the foot of it,
     on a band of paper that reaches the edges of the screen. */
  .trouble {
    position: sticky;
    bottom: -28px;
    left: 0;
    z-index: 4;
    margin: 0 -28px -28px;
    padding: 12px 28px 28px;
    background: var(--paper);
  }

  .problem {
    max-width: 460px;
  }

  table {
    width: 100%;
    max-width: 460px;
    border-spacing: 0;
  }

  /* With a column a connection the table is as wide as its columns come to. */
  table.several {
    width: auto;
    max-width: none;
  }

  th,
  td {
    height: 40px;
    padding: 0;
    border-bottom: 1px solid var(--line);
    font-weight: 400;
    text-align: left;
    white-space: nowrap;
  }

  td,
  thead th {
    text-align: right;
  }

  /* The names of the settings stay put while the columns scroll under them. */
  th[scope="row"],
  th.group {
    position: sticky;
    left: 0;
    z-index: 1;
    padding-right: 20px;
    background: var(--paper);
  }

  /* Scrolled far enough, the columns would show again in the margin left of the names. */
  .several th[scope="row"],
  .several th.group,
  thead td {
    box-shadow: -28px 0 var(--paper);
  }

  .several th[scope="row"] {
    width: 280px;
  }

  .several td,
  thead th {
    width: 104px;
    min-width: 104px;
    max-width: 104px;
  }

  thead th,
  thead td {
    position: sticky;
    top: -2px;
    z-index: 2;
    height: auto;
    overflow: hidden;
    /* The names share a line whatever is written under one of them. */
    vertical-align: baseline;
    padding: 4px 0 6px;
    background: var(--paper);
    font-weight: 600;
    text-overflow: ellipsis;
  }

  thead td {
    left: 0;
    z-index: 3;
  }

  .down {
    display: block;
    color: var(--ink-3);
    font-weight: 400;
  }

  .group {
    height: auto;
  }

  th.group {
    padding-top: 24px;
    padding-bottom: 6px;
    font-weight: 600;
  }

  tbody:first-of-type th.group {
    padding-top: 6px;
  }

  .under {
    padding-left: 16px;
  }

  td :global(button),
  td input {
    vertical-align: middle;
  }

  td input {
    width: 78px;
    text-align: right;
  }

  .note {
    margin-top: 12px;
    color: var(--ink-3);
  }

  .remove {
    align-self: flex-start;
    padding: 0;
    border: 0;
    background: none;
    color: var(--bad);
  }

  .remove:hover {
    text-decoration: underline;
  }
</style>
