<script lang="ts">
  import type { Connection, Server } from "./api";
  import { until, withoutPrefix } from "./format";

  let { connection, now }: { connection: Connection; now: number } = $props();

  interface Row {
    label: string;
    value: string;
    aside?: string;
    path?: boolean;
  }

  const server = (label: string, { url, connected, error }: Server): Row => ({
    label,
    value: url,
    aside: connected ? "Connected" : error || "Not connected",
  });

  const scheme = (uri: string) =>
    uri.startsWith("stun") ? "STUN" : uri.startsWith("turn") ? "TURN" : "Relay";

  const groups = $derived.by(() => {
    const { status } = connection;
    const servers: Row[] = status
      ? [
          server("Management", status.management),
          server("Signal", status.signal),
          ...status.relays.map((relay) => ({
            label: scheme(relay.uri),
            value: relay.uri,
            aside: relay.available ? "Available" : relay.error || "Unavailable",
          })),
        ]
      : [{ label: "Management", value: connection.managementUrl }];
    const device: Row[] = [
      { label: "Address", value: withoutPrefix(status?.address ?? "") },
      { label: "IPv6", value: withoutPrefix(status?.address6 ?? "") },
      { label: "Name", value: status?.fqdn ?? "" },
      { label: "Interface", value: connection.interface },
      { label: "WireGuard port", value: String(connection.wireguardPort) },
    ];
    const session: Row[] = [
      {
        label: "Session expires",
        value: status?.sessionExpiresAt ? until(status.sessionExpiresAt, now) : "",
      },
      { label: "NetBird", value: status?.daemonVersion ?? "" },
    ];
    const files: Row[] = [
      { label: "Socket", value: connection.socket, path: true },
      { label: "Log", value: connection.log, path: true },
    ];
    return [servers, device, session, files]
      .map((rows) => rows.filter((row) => row.value))
      .filter((rows) => rows.length);
  });
</script>

{#each groups as rows (rows[0].label)}
  <dl>
    {#each rows as row (row.label + row.value)}
      <dt>{row.label}</dt>
      <dd>
        <span class="copyable figures" class:path={row.path}>{row.value}</span>
        {#if row.aside}
          <span class="aside">{row.aside}</span>
        {/if}
      </dd>
    {/each}
  </dl>
{/each}

<style>
  dl {
    display: grid;
    grid-template-columns: 132px minmax(0, 1fr);
    align-items: baseline;
    gap: 7px 12px;
    padding: 14px 0;
    border-bottom: 1px solid var(--line);
  }

  dl:first-child {
    padding-top: 2px;
  }

  dl:last-child {
    border-bottom: 0;
  }

  dt {
    color: var(--ink-2);
  }

  dd {
    display: flex;
    flex-wrap: wrap;
    gap: 0 12px;
    overflow-wrap: anywhere;
  }

  .path {
    font-family: ui-monospace, "SF Mono", Menlo, monospace;
    font-size: 12px;
  }

  .aside {
    color: var(--ink-3);
  }
</style>
