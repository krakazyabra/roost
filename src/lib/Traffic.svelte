<script module lang="ts">
  import { FINE, KEPT } from "./state.svelte";

  /** How far back a plot can go, and how many parts its grid cuts that into. */
  const RANGES = [
    { label: "5 min", span: FINE, parts: 5 },
    { label: "1 h", span: 3_600_000, parts: 6 },
    { label: "24 h", span: KEPT, parts: 6 },
  ];

  /** Every plot goes equally far back, so that one compares with another. */
  let range = $state.raw(RANGES[0]);
</script>

<script lang="ts">
  import { ago, latency, rate } from "./format";
  import { app, history, traffic } from "./state.svelte";

  let { id }: { id: number } = $props();

  /** The plot in its own units. */
  const WIDTH = 300;
  const HEIGHT = 88;
  /** The least the top of the plot stands for, so that a quiet tunnel draws flat: bytes a second, and milliseconds. */
  const QUIET = 20_000;
  const NEAR = 10;
  /** How many stretches of time a line has a point for. More of them, and every burst is a spike. */
  const POINTS = 60;

  /** Where the pointer is along the plot, from 0 at its left edge to 1 at now. */
  let pointed = $state<number | null>(null);
  const moment = $derived(pointed === null ? app.now : app.now - (1 - pointed) * range.span);

  const samples = $derived(history(id, app.now, range.span));

  /** Bytes a second both ways and the delay, over a stretch of time. */
  function mean(from: number, to: number) {
    let down = 0;
    let up = 0;
    let delay = 0;
    let known = 0;
    for (const sample of samples) {
      const seconds = Math.max(0, Math.min(sample.at, to) - Math.max(sample.from, from)) / 1000;
      down += sample.down * seconds;
      up += sample.up * seconds;
      if (sample.latency !== null) {
        delay += sample.latency * seconds;
        known += seconds;
      }
    }
    const length = (to - from) / 1000;
    return { down: down / length, up: up / length, latency: known ? delay / known : null };
  }

  /**
   * What the lines go through, oldest first. The stretches start on the clock and not at now, so
   * that a point stays where it is as time passes. The last point is now, and what it says is the
   * stretch behind it.
   */
  const points = $derived.by(() => {
    const step = range.span / POINTS;
    const since = app.now - range.span;
    const points = [];
    let start = Math.floor(since / step) * step;
    for (; start + step <= app.now; start += step) {
      const from = Math.max(start, since);
      points.push({ at: (from + start + step) / 2, ...mean(from, start + step) });
    }
    points.push({ at: app.now, ...mean(app.now - step, app.now) });
    return points;
  });

  /** The round number no less than `most`, to write at the top of the plot. */
  function round(most: number) {
    const power = 10 ** Math.floor(Math.log10(most));
    return [1, 2, 5, 10].map((step) => step * power).find((round) => round >= most) ?? most;
  }

  /** What the top of the plot stands for: bytes a second, and milliseconds. */
  const top = $derived(
    round(points.reduce((most, point) => Math.max(most, point.down, point.up), QUIET)),
  );
  const slow = $derived(
    round(points.reduce((most, point) => Math.max(most, point.latency ?? 0), NEAR)),
  );

  /** Where on the plot a moment is, and a share of the plot's height. */
  const spot = (at: number, share: number) => [
    WIDTH * (1 - (app.now - at) / range.span),
    HEIGHT * (1 - share),
  ];

  /**
   * A curve through spots of the plot. Between two of them it stays within their levels, so it
   * draws no peak and no dip that was not there.
   */
  function curve(spots: number[][]) {
    if (spots.length < 2) return "";
    const slope = (i: number) => (spots[i + 1][1] - spots[i][1]) / (spots[i + 1][0] - spots[i][0]);
    const lean = spots.map((_, i) => {
      if (i === 0) return slope(0);
      if (i === spots.length - 1) return slope(i - 1);
      const before = slope(i - 1);
      const after = slope(i);
      // Level at a peak and in a dip. Elsewhere the harmonic mean, which is what keeps the curve in.
      return before * after <= 0 ? 0 : (2 * before * after) / (before + after);
    });
    let line = `M${spots[0][0].toFixed(1)} ${spots[0][1].toFixed(1)}`;
    for (let i = 1; i < spots.length; i++) {
      const [x0, y0] = spots[i - 1];
      const [x1, y1] = spots[i];
      const third = (x1 - x0) / 3;
      const bend = [x0 + third, y0 + lean[i - 1] * third, x1 - third, y1 - lean[i] * third, x1, y1];
      line += `C${bend.map((each) => each.toFixed(1)).join(" ")}`;
    }
    return line;
  }

  const down = $derived(curve(points.map((point) => spot(point.at, point.down / top))));
  const up = $derived(curve(points.map((point) => spot(point.at, point.up / top))));
  /** The delay is a line for every stretch of time it was known through. */
  const delay = $derived.by(() => {
    const runs: number[][][] = [[]];
    for (const point of points) {
      if (point.latency === null) runs.push([]);
      else runs[runs.length - 1].push(spot(point.at, point.latency / slow));
    }
    return runs.map(curve).join("");
  });

  /** What the legend reads out: the point of the lines nearest the pointer, or else now. */
  const read = $derived.by(() => {
    if (pointed === null) return traffic(id, app.now);
    return points.reduce((near, point) =>
      Math.abs(point.at - moment) < Math.abs(near.at - moment) ? point : near,
    );
  });

  function point(event: PointerEvent & { currentTarget: HTMLElement }) {
    const box = event.currentTarget.getBoundingClientRect();
    pointed = Math.min(1, Math.max(0, (event.clientX - box.left) / box.width));
  }
</script>

<div class="traffic">
  <p class="legend">
    <span>
      <span class="key received"></span>Received
      <b class="figures">{rate(read.down)}</b>
    </span>
    <span>
      <span class="key sent"></span>Sent
      <b class="figures">{rate(read.up)}</b>
    </span>
  </p>
  <div
    class="plot"
    role="img"
    aria-label="Traffic and latency over the last {range.label}"
    onpointermove={point}
    onpointerleave={() => (pointed = null)}
  >
    <svg viewBox="0 0 {WIDTH} {HEIGHT}" preserveAspectRatio="none" aria-hidden="true">
      <line class="grid" x1="0" x2={WIDTH} y1={HEIGHT / 2} y2={HEIGHT / 2} vector-effect="non-scaling-stroke" />
      {#each { length: range.parts - 1 }, part (part)}
        {@const x = ((part + 1) * WIDTH) / range.parts}
        <line class="grid" x1={x} x2={x} y1="0" y2={HEIGHT} vector-effect="non-scaling-stroke" />
      {/each}
      <path class="trace delay" d={delay} vector-effect="non-scaling-stroke" />
      <path class="trace received" d={down} vector-effect="non-scaling-stroke" />
      <path class="trace sent" d={up} vector-effect="non-scaling-stroke" />
      {#if pointed !== null}
        <line
          class="cross"
          x1={pointed * WIDTH}
          x2={pointed * WIDTH}
          y1="0"
          y2={HEIGHT}
          vector-effect="non-scaling-stroke"
        />
      {/if}
    </svg>
    <span class="top figures">{rate(top).replace(/\.0+/, "")}</span>
    <span class="slow figures">{slow} ms</span>
  </div>
  <p class="axis">
    <span class="ranges">
      {#each RANGES as each (each.span)}
        <button
          type="button"
          class:chosen={each === range}
          aria-pressed={each === range}
          onclick={() => (range = each)}
        >
          {each.label}
        </button>
      {/each}
    </span>
    <span title="The delay to the peers, the one in the middle of them">
      <span class="key delay"></span>Latency
      <b class="figures">{latency(read.latency) || "–"}</b>
      {#if pointed !== null}
        <span class="figures">{ago(moment / 1000, app.now)}</span>
      {/if}
    </span>
  </p>
</div>

<style>
  .legend {
    display: flex;
    align-items: baseline;
    gap: 20px;
    overflow: hidden;
    color: var(--ink-2);
    white-space: nowrap;
  }

  .key {
    display: inline-block;
    width: 12px;
    height: 3px;
    margin-right: 7px;
    border-radius: 2px;
    vertical-align: middle;
  }

  .key.received {
    background: var(--received);
  }

  .key.sent {
    background: var(--sent);
  }

  .key.delay {
    background: repeating-linear-gradient(90deg, var(--ink-3) 0 3px, transparent 3px 5px);
  }

  /* Wide enough for any rate, so that the legend holds still while the numbers change. */
  b {
    display: inline-block;
    min-width: 66px;
    margin-left: 3px;
    color: var(--ink);
    font-weight: 600;
  }

  .plot {
    position: relative;
    height: 88px;
    margin-top: 12px;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line-strong);
  }

  svg {
    display: block;
    width: 100%;
    height: 100%;
    overflow: visible;
  }

  .grid {
    stroke: var(--line);
  }

  .trace {
    fill: none;
    stroke-width: 1;
    stroke-linecap: round;
  }

  .trace.received {
    stroke: var(--received);
  }

  .trace.sent {
    stroke: var(--sent);
  }

  .trace.delay {
    stroke: var(--ink-3);
    stroke-dasharray: 2 3;
  }

  .cross {
    stroke: var(--ink-3);
  }

  /* What the top rule stands for is written on the rule: a rate at one end, a delay at the other. */
  .top,
  .slow {
    position: absolute;
    top: -8px;
    background: var(--paper);
    color: var(--ink-3);
    font-size: 11px;
    line-height: 14px;
  }

  .top {
    left: 0;
    padding-right: 6px;
  }

  .slow {
    right: 0;
    padding-left: 6px;
  }

  /* Under the plot: how far back it goes, the delay that the dashed line draws, and the moment pointed at. */
  .axis {
    display: flex;
    justify-content: space-between;
    margin-top: 5px;
    color: var(--ink-3);
    font-size: 11px;
    line-height: 14px;
  }

  .axis b {
    min-width: 0;
  }

  .ranges {
    display: flex;
    gap: 10px;
  }

  .ranges button {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
  }

  .ranges button:hover,
  .ranges .chosen {
    color: var(--ink);
  }

  .ranges .chosen {
    font-weight: 600;
  }
</style>
