// How a peer's link is told apart, the same way on the wire and in the list.

import type { Peer } from "./api";

/** A peer, and the connection it is of where peers of several are listed together. */
export type Listed = Peer & { connection?: string };

export type Link = "direct" | "relayed" | "trying" | "idle";

export const linkText: Record<Link, string> = {
  direct: "Direct",
  relayed: "Relayed",
  trying: "Connecting",
  idle: "Idle",
};

export function linkOf(peer: Peer): Link {
  if (peer.status === "Connected") return peer.relayed ? "relayed" : "direct";
  return peer.status === "Connecting" ? "trying" : "idle";
}

/** Connected peers first, and by name among equals. */
export function inOrder<P extends Peer>(peers: P[]): P[] {
  const rank = (peer: Peer) => (peer.status === "Connected" ? 0 : 1);
  return [...peers].sort((a, b) => rank(a) - rank(b) || a.fqdn.localeCompare(b.fqdn));
}
