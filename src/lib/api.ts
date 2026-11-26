// What the window asks of the Rust side, and the shape of what comes back.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Phase =
  | "notRunning"
  | "signedOut"
  | "sessionExpired"
  | "disconnected"
  | "failed"
  | "connecting"
  | "awaitingSignIn"
  | "disconnecting"
  | "connected";

export interface Peer {
  fqdn: string;
  address: string;
  address6: string;
  publicKey: string;
  status: string;
  statusSince: number | null;
  relayed: boolean;
  relay: string;
  localCandidate: string;
  localEndpoint: string;
  remoteCandidate: string;
  remoteEndpoint: string;
  lastHandshake: number | null;
  received: number;
  sent: number;
  latencyMs: number | null;
  quantumResistant: boolean;
  networks: string[];
}

export interface Server {
  url: string;
  connected: boolean;
  error: string;
}

export interface Relay {
  uri: string;
  available: boolean;
  error: string;
  transport: string;
}

export interface Nameservers {
  servers: string[];
  domains: string[];
  enabled: boolean;
  error: string;
}

export interface Network {
  id: string;
  range: string;
  domains: string[];
  selected: boolean;
}

export interface Snapshot {
  state: string;
  daemonVersion: string;
  sessionExpiresAt: number | null;
  management: Server;
  signal: Server;
  address: string;
  address6: string;
  fqdn: string;
  peers: Peer[];
  relays: Relay[];
  nameservers: Nameservers[];
  networks: Network[];
}

export interface Domain {
  name: string;
  custom: boolean;
  active: boolean;
}

export interface Connection {
  id: number;
  name: string;
  managementUrl: string;
  socket: string;
  interface: string;
  wireguardPort: number;
  log: string;
  domains: Domain[];
  status: Snapshot | null;
  phase: Phase;
  error: string | null;
}

export type Helper =
  | { state: "ready" | "outdated" | "absent" }
  | { state: "refused"; reason: string };

export interface Overview {
  helper: Helper;
  connections: Connection[];
}

export interface Settings {
  connectOnStart: boolean;
  networkMonitor: boolean;
  clientRoutes: boolean;
  serverRoutes: boolean;
  ipv6: boolean;
  mtu: number;
  blockInbound: boolean;
  blockLanAccess: boolean;
  quantumResistance: boolean;
  quantumPermissive: boolean;
  /** Whether one is set. The key itself never comes back. */
  preSharedKey: boolean;
  sshServer: boolean;
  sshRoot: boolean;
  sshSftp: boolean;
  sshLocalForwarding: boolean;
  sshRemoteForwarding: boolean;
  sshSignIn: boolean;
  sshSignInKept: number;
}

export type Call = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
export type Follow = (show: (overview: Overview) => void) => void;

let call: Call = invoke;
let follow: Follow = (show) => {
  void listen<Overview>("overview", (event) => show(event.payload));
};

/** Hands every overview to `show`, starting with the current one. */
export async function watch(show: (overview: Overview) => void): Promise<void> {
  // Outside the app there is no Rust side; in development a stand-in answers.
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    ({ call, follow } = await import("./mock"));
  }
  follow(show);
  show(await call<Overview>("overview"));
}

export const version = () => call<string>("version");
/** The version of a newer Roost, when one is out. */
export const newer = () => call<string | null>("newer");
/** Installs it and opens it in place of this one, so it comes back only when it could not. */
export const update = () => call<void>("update");
export const opensAtLogin = () => call<boolean>("opens_at_login");
export const openAtLogin = (on: boolean) => call<void>("open_at_login", { on });
export const installHelper = () => call<void>("install_helper");
export const uninstallHelper = () => call<void>("uninstall_helper");
export const addConnection = (name: string, managementUrl: string) =>
  call<number>("add_connection", { name, managementUrl });
export const removeConnection = (id: number) => call<void>("remove_connection", { id });
export const setDomains = (id: number, domains: string[]) =>
  call<void>("set_domains", { id, domains });
export const connect = (id: number, setupKey?: string) =>
  call<void>("connect", { id, setupKey });
export const disconnect = (id: number) => call<void>("disconnect", { id });
export const signOut = (id: number) => call<void>("sign_out", { id });
export const route = (id: number, network: string, selected: boolean) =>
  call<void>("route", { id, network, selected });
export const settings = (id: number) => call<Settings>("settings", { id });
/** False when the change takes an administrator and the user backed out of the prompt. */
export const configure = (id: number, settings: Settings) =>
  call<boolean>("configure", { id, settings });
/** An empty key takes the stored one away. */
export const setPreSharedKey = (id: number, key: string) =>
  call<void>("set_pre_shared_key", { id, key });
