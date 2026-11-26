<script lang="ts">
  import type { Phase } from "./api";

  let { phase }: { phase: Phase } = $props();

  const look = $derived(
    phase === "connected"
      ? "up"
      : phase === "failed"
        ? "bad"
        : phase === "connecting" || phase === "awaitingSignIn" || phase === "disconnecting"
          ? "busy"
          : "down",
  );
</script>

<span class="dot {look}" aria-hidden="true"></span>

<style>
  .dot {
    flex: none;
    width: 9px;
    height: 9px;
    border: 1.5px solid var(--ink-3);
    border-radius: 50%;
  }

  .up {
    border-color: var(--up);
    background: var(--up);
  }

  .bad {
    border-color: var(--bad);
    background: var(--bad);
  }

  .busy {
    border-color: var(--busy);
    animation: wait 0.9s ease-in-out infinite alternate;
  }

  @keyframes wait {
    to {
      opacity: 0.25;
    }
  }
</style>
