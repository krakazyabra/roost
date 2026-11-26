// A stand-in for the Rust side, for working on the window in a browser.
// Only development builds load it; `?scene=empty` and `?scene=gate` start it in other states.

import type { Call, Connection, Follow, Overview, Peer, Settings, Snapshot } from "./api";

const scene = new URLSearchParams(location.search).get("scene") ?? "fleet";
const now = () => Math.floor(Date.now() / 1000);
const pause = (ms: number) => new Promise((done) => setTimeout(done, ms));

const HOSTS = [
  "build-01", "build-02", "db-primary", "db-replica", "gateway", "grafana", "runner-a", "runner-b",
  "runner-c", "vault", "registry", "bastion", "laptop-anna", "laptop-oleg", "nas", "printer", "ci-cache",
];

function peer(name: string, index: number): Peer {
  const up = index % 5 !== 3;
  const relayed = up && index % 4 === 2;
  const key = Array.from({ length: 32 }, (_, i) => (index * 31 + i * 7) % 256);
  return {
    fqdn: `${name}.office.internal`,
    address: `100.72.${index + 3}.${((index * 37) % 250) + 2}`,
    address6: "",
    publicKey: btoa(String.fromCharCode(...key)),
    status: up ? "Connected" : index % 2 ? "Idle" : "Connecting",
    statusSince: now() - 400 * (index + 1),
    relayed,
    relay: relayed ? "rels://relay.example.com:443" : "",
    localCandidate: up ? (relayed ? "relay" : "host") : "",
    localEndpoint: up ? `192.168.1.24:${51820 + index}` : "",
    remoteCandidate: up ? (relayed ? "relay" : index % 2 ? "srflx" : "host") : "",
    remoteEndpoint: up ? `203.0.113.${index + 10}:${40000 + index * 13}` : "",
    lastHandshake: up ? now() - ((index * 17) % 120) : null,
    received: up ? 1_200_000 * (index + 1) * (index + 2) : 0,
    sent: up ? 340_000 * (index + 1) : 0,
    latencyMs: up ? (relayed ? 48 + index : 3 + index * 1.7) : null,
    quantumResistant: false,
    networks: index === 4 ? ["10.20.0.0/16", "10.30.0.0/16"] : [],
  };
}

function tunnel(name: string, connected: boolean): Snapshot {
  return {
    state: connected ? "Connected" : "Idle",
    daemonVersion: "0.83.2",
    sessionExpiresAt: connected ? now() + 6 * 86400 : null,
    management: { url: `https://netbird.${name}.example:443`, connected, error: "" },
    signal: { url: `https://netbird.${name}.example:443`, connected, error: "" },
    address: connected ? "100.72.14.7/16" : "",
    address6: "",
    fqdn: connected ? `macbook.${name}.internal` : "",
    peers: connected ? HOSTS.map(peer) : [],
    relays: connected
      ? [
          { uri: "rels://relay.example.com:443", available: true, error: "", transport: "quic" },
          { uri: "stun:stun.example.com:3478", available: true, error: "", transport: "" },
        ]
      : [],
    nameservers: connected
      ? [{ servers: ["10.20.0.2:53"], domains: ["corp.example"], enabled: true, error: "" }]
      : [],
    networks: connected
      ? [
          { id: "datacenter", range: "10.20.0.0/16", domains: [], selected: true },
          { id: "storage", range: "10.30.0.0/16", domains: [], selected: true },
          { id: "wiki", range: "", domains: ["wiki.corp.example"], selected: false },
        ]
      : [],
  };
}

function connection(id: number, name: string, managementUrl: string): Connection {
  return {
    id,
    name,
    managementUrl,
    socket: `/var/run/roost-${id}.sock`,
    interface: `utun${110 + id}`,
    wireguardPort: 51830 + id,
    log: `/var/log/roost/${id}.log`,
    domains: [],
    status: tunnel(name, false),
    phase: "signedOut",
    error: null,
  };
}

function fleet(): Connection[] {
  const office = connection(1, "office", "https://netbird.office.example");
  office.status = tunnel("office", true);
  office.phase = "connected";
  office.domains = [
    { name: "corp.example", custom: false, active: true },
    { name: "office.internal", custom: false, active: true },
    { name: "legacy.example", custom: true, active: true },
  ];
  const lab = connection(2, "lab", "https://netbird.lab.example");
  lab.phase = "disconnected";
  const staging = connection(3, "staging", "https://vpn.staging.example");
  staging.phase = "failed";
  staging.error = "dial tcp: lookup vpn.staging.example: no such host";
  return [office, lab, staging];
}

const overview: Overview = {
  helper: { state: scene === "gate" ? "absent" : "ready" },
  connections: scene === "fleet" ? fleet() : [],
};

const stored = new Map<number, Settings>();
const options = (id: number): Settings =>
  stored.get(id) ?? {
    connectOnStart: true,
    networkMonitor: true,
    clientRoutes: true,
    serverRoutes: true,
    ipv6: true,
    mtu: 1280,
    blockInbound: false,
    blockLanAccess: false,
    quantumResistance: false,
    quantumPermissive: false,
    preSharedKey: false,
    sshServer: false,
    sshRoot: false,
    sshSftp: false,
    sshLocalForwarding: false,
    sshRemoteForwarding: false,
    sshSignIn: true,
    sshSignInKept: 0,
  };

let atLogin = false;

let show: (overview: Overview) => void = () => {};
const copy = () => JSON.parse(JSON.stringify(overview)) as Overview;
const publish = () => show(copy());

export const follow: Follow = (listener) => {
  show = listener;
  setInterval(() => {
    for (const { status, phase } of overview.connections) {
      if (phase !== "connected" || !status) continue;
      for (const [index, peer] of status.peers.entries()) {
        if (peer.latencyMs !== null) peer.latencyMs = Math.max(1, peer.latencyMs + Math.random() - 0.5);
        if (peer.status !== "Connected" || index % 3) continue;
        peer.received += Math.round(Math.random() * 900_000);
        peer.sent += Math.round(Math.random() * 120_000);
      }
    }
    publish();
  }, 2000);
};

function settle(target: Connection, connected: boolean) {
  target.status = tunnel(target.name, connected);
  target.phase = connected ? "connected" : "disconnected";
  target.domains = target.domains
    .filter((domain) => domain.custom || connected)
    .map((domain) => ({ ...domain, active: connected }));
  if (connected && !target.domains.some((domain) => !domain.custom)) {
    target.domains.unshift({ name: `${target.name}.internal`, custom: false, active: true });
  }
  publish();
}

export const call: Call = async <T>(command: string, args: Record<string, unknown> = {}) => {
  await pause(120);
  const id = args.id as number;
  const target = overview.connections.find((each) => each.id === id);
  if (!target && "id" in args) throw "That connection no longer exists";
  switch (command) {
    case "overview":
      return copy() as T;
    case "version":
      return "0.0.0" as T;
    case "newer":
      return "0.0.1" as T;
    case "update":
      await pause(1500);
      break;
    case "opens_at_login":
      return atLogin as T;
    case "open_at_login":
      atLogin = args.on as boolean;
      break;
    case "install_helper":
      await pause(600);
      overview.helper = { state: "ready" };
      break;
    case "uninstall_helper":
      overview.helper = { state: "absent" };
      overview.connections = [];
      break;
    case "add_connection": {
      const name = String(args.name).trim();
      if (!name) throw "A connection needs a name of up to 64 characters";
      await pause(900);
      const next = Math.max(0, ...overview.connections.map((each) => each.id)) + 1;
      overview.connections.push(connection(next, name, String(args.managementUrl)));
      publish();
      return next as T;
    }
    case "remove_connection":
      overview.connections = overview.connections.filter((each) => each.id !== id);
      break;
    case "set_domains": {
      const names = args.domains as string[];
      const bad = names.find((name) => !/^[a-z0-9.-]+\.[a-z]+$/.test(name));
      if (bad) throw `${bad} is not a domain name`;
      target!.domains = [
        ...target!.domains.filter((domain) => !domain.custom),
        ...names.map((name) => ({ name, custom: true, active: target!.phase === "connected" })),
      ];
      break;
    }
    case "connect":
      target!.error = null;
      target!.phase = target!.phase === "signedOut" ? "awaitingSignIn" : "connecting";
      setTimeout(() => target!.phase !== "disconnected" && settle(target!, true), 1800);
      break;
    case "disconnect":
      target!.phase = "disconnecting";
      setTimeout(() => settle(target!, false), 500);
      break;
    case "sign_out":
      settle(target!, false);
      target!.phase = "signedOut";
      break;
    case "route":
      for (const network of target!.status?.networks ?? []) {
        if (network.id === args.network) network.selected = args.selected as boolean;
      }
      break;
    case "settings":
      return options(id) as T;
    case "configure": {
      const settings = args.settings as Settings;
      if (settings.mtu < 576 || settings.mtu > 8192) throw "The MTU goes from 576 to 8192";
      stored.set(id, { ...settings, preSharedKey: options(id).preSharedKey });
      return true as T;
    }
    case "set_pre_shared_key":
      stored.set(id, { ...options(id), preSharedKey: Boolean(String(args.key).trim()) });
      break;
  }
  publish();
  return undefined as T;
};
