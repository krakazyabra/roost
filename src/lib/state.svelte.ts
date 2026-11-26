// The one copy of what the Rust side last reported, the clock the views share,
// and what went through each connection over the last day.

import { newer, version, watch, type Overview, type Peer } from "./api";

export const app = $state<{
  overview: Overview | null;
  now: number;
  version: string;
  /** The version of a newer Roost, once one is found. */
  newer: string | null;
}>({
  overview: null,
  now: Date.now(),
  version: "",
  newer: null,
});

/** What went through a connection over a stretch of time, in bytes a second. */
export interface Sample {
  from: number;
  at: number;
  down: number;
  up: number;
  /** The delay to the connection's peers, in milliseconds. Nothing while no peer told of one. */
  latency: number | null;
}

/** How far back every sample is kept as it came. Further back, a minute is the least there is. */
export const FINE = 300_000;
/** How far back traffic is kept at all. */
export const KEPT = 86_400_000;

const MINUTE = 60_000;

/** A minute of the clock: the bytes that went through in it, and the delay summed over the seconds it was known for. */
interface Minute {
  from: number;
  down: number;
  up: number;
  delay: number;
  known: number;
}

/** Overviews come only when something changed, so a rate older than this means no traffic. */
const STALE = 7000;

/** A connection's peers as they stood at `at`, by public key. */
interface Count {
  at: number;
  peers: Map<string, Peer>;
}

const counted = new Map<number, Count>();
const samples = new Map<number, Sample[]>();
const minutes = new Map<number, Minute[]>();

/** The delay to a connection's peers: the one in the middle, which a far peer or two do not move. */
function delay(peers: Iterable<Peer>): number | null {
  const known = [...peers].flatMap((peer) => peer.latencyMs ?? []).sort((a, b) => a - b);
  return known.length ? known[known.length >> 1] : null;
}

function keep(id: number, sample: Sample) {
  const fine = (samples.get(id) ?? []).filter((each) => each.at > sample.at - FINE);
  fine.push(sample);
  samples.set(id, fine);
  const coarse = (minutes.get(id) ?? []).filter((each) => each.from > sample.at - KEPT - MINUTE);
  // Each minute the sample runs through takes its part of it.
  for (let from = Math.max(sample.from, sample.at - KEPT); from < sample.at; ) {
    const start = Math.floor(from / MINUTE) * MINUTE;
    const to = Math.min(sample.at, start + MINUTE);
    let minute = coarse[coarse.length - 1];
    if (minute?.from !== start) {
      minute = { from: start, down: 0, up: 0, delay: 0, known: 0 };
      coarse.push(minute);
    }
    const seconds = (to - from) / 1000;
    minute.down += sample.down * seconds;
    minute.up += sample.up * seconds;
    if (sample.latency !== null) {
      minute.delay += sample.latency * seconds;
      minute.known += seconds;
    }
    from = to;
  }
  minutes.set(id, coarse);
}

function show(overview: Overview) {
  const at = Date.now();
  for (const { id, status } of overview.connections) {
    const peers = status?.peers ?? [];
    const last = counted.get(id);
    // Too soon to tell a rate apart from noise: wait for the next overview.
    if (last && at - last.at < 500) continue;
    counted.set(id, { at, peers: new Map(peers.map((peer) => [peer.publicKey, peer])) });
    if (!last) continue;
    // A peer is counted from when it is first seen: what it carried before went through earlier,
    // and one whose counters started over has carried nothing that can be told.
    let received = 0;
    let sent = 0;
    for (const peer of peers) {
      const before = last.peers.get(peer.publicKey);
      if (!before) continue;
      received += Math.max(0, peer.received - before.received);
      sent += Math.max(0, peer.sent - before.sent);
    }
    // After a silence the bytes are recent ones: nothing went through during it.
    const from = Math.max(last.at, at - STALE);
    const seconds = (at - from) / 1000;
    // No overview came in between, so the delay stayed what the last one told of.
    const latency = delay(last.peers.values());
    if (from > last.at) keep(id, { from: last.at, at: from, down: 0, up: 0, latency });
    keep(id, { from, at, down: received / seconds, up: sent / seconds, latency });
  }
  // A new connection may take the id of one that was removed, and not its traffic.
  for (const id of counted.keys()) {
    if (overview.connections.some((each) => each.id === id)) continue;
    counted.delete(id);
    samples.delete(id);
    minutes.delete(id);
  }
  app.overview = overview;
  app.now = at;
}

/** What goes through a connection now: bytes a second both ways, and the delay to its peers. */
export function traffic(
  id: number,
  now: number,
): { down: number; up: number; latency: number | null } {
  const latency = delay(counted.get(id)?.peers.values() ?? []);
  const all = samples.get(id) ?? [];
  const last = all[all.length - 1];
  if (!last || now - last.at > STALE) return { down: 0, up: 0, latency };
  return { down: last.down, up: last.up, latency };
}

/** A connection's traffic over the last `span`, oldest first. */
export function history(id: number, now: number, span: number): Sample[] {
  const last = counted.get(id);
  if (!last) return [];
  const kept =
    span > FINE
      ? (minutes.get(id) ?? []).map((minute) => {
          // The minute that is still running goes as far as what was last heard.
          const at = Math.min(minute.from + MINUTE, last.at);
          const seconds = (at - minute.from) / 1000;
          return {
            from: minute.from,
            at,
            down: minute.down / seconds,
            up: minute.up / seconds,
            latency: minute.known ? minute.delay / minute.known : null,
          };
        })
      : [...(samples.get(id) ?? [])];
  // Nothing has changed since the last overview: no traffic, and the delay it told of.
  if (now > last.at) {
    kept.push({ from: last.at, at: now, down: 0, up: 0, latency: delay(last.peers.values()) });
  }
  return kept.filter((sample) => sample.at > now - span);
}

/** How often Roost looks for a newer version of itself. */
const LOOK = 6 * 3_600_000;

async function look() {
  try {
    app.newer = await newer();
  } catch {
    // Offline, most likely. The next look tells.
  }
}

export function start() {
  // The version is asked for after the first overview, which is when a stand-in is in place.
  void watch(show).then(async () => {
    app.version = await version();
    void look();
    setInterval(look, LOOK);
  });
  setInterval(() => (app.now = Date.now()), 1000);
}
