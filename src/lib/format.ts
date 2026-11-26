import type { Phase } from "./api";

export const phaseText: Record<Phase, string> = {
  notRunning: "Daemon not running",
  signedOut: "Signed out",
  sessionExpired: "Session expired",
  disconnected: "Disconnected",
  failed: "Failed",
  connecting: "Connecting…",
  awaitingSignIn: "Waiting for sign-in in the browser",
  disconnecting: "Disconnecting…",
  connected: "Connected",
};

/** The colour a phase is told in. */
export function toneOf(phase: Phase): "up" | "busy" | "bad" | "plain" {
  if (phase === "connected") return "up";
  if (phase === "failed") return "bad";
  return ["connecting", "awaitingSignIn", "disconnecting"].includes(phase) ? "busy" : "plain";
}

const UNITS = ["B", "kB", "MB", "GB", "TB"];

export function bytes(count: number): string {
  let value = count;
  let unit = 0;
  while (value >= 1000 && unit < UNITS.length - 1) {
    value /= 1000;
    unit += 1;
  }
  const digits = unit === 0 || value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return `${value.toFixed(digits)} ${UNITS[unit]}`;
}

export const rate = (perSecond: number) => `${bytes(perSecond)}/s`;

export function latency(ms: number | null): string {
  if (ms === null) return "";
  return ms < 1 ? "<1 ms" : `${Math.round(ms)} ms`;
}

function span(seconds: number): string {
  if (seconds < 60) return `${Math.floor(seconds)} s`;
  if (seconds < 3600) return `${Math.floor(seconds / 60)} min`;
  if (seconds < 172800) return `${Math.floor(seconds / 3600)} h`;
  return `${Math.floor(seconds / 86400)} days`;
}

/** How long ago `unix` (in seconds) was, as of `now` (in milliseconds). */
export function ago(unix: number | null, now: number): string {
  if (unix === null) return "never";
  const seconds = now / 1000 - unix;
  return seconds < 5 ? "just now" : `${span(seconds)} ago`;
}

export function until(unix: number, now: number): string {
  const seconds = unix - now / 1000;
  return seconds <= 0 ? "expired" : `in ${span(seconds)}`;
}

/** A peer's own name and the zone the network puts it in. */
export function host(fqdn: string): [name: string, zone: string] {
  const dot = fqdn.indexOf(".");
  return dot < 0 ? [fqdn, ""] : [fqdn.slice(0, dot), fqdn.slice(dot)];
}

export const withoutPrefix = (address: string) => address.split("/")[0];

/** What a failed call said, as a sentence to show. */
export const said = (error: unknown) => (error instanceof Error ? error.message : String(error));
