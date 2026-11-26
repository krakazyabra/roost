<script lang="ts">
  let {
    checked,
    label,
    disabled = false,
    large = false,
    tone = "accent",
    onchange,
  }: {
    checked: boolean;
    label: string;
    disabled?: boolean;
    large?: boolean;
    /** What it is coloured as when on: a setting, or a tunnel that is up or on its way. */
    tone?: "accent" | "up" | "busy";
    onchange: (checked: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  class={tone}
  class:on={checked}
  class:large
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span></span>
</button>

<style>
  button {
    flex: none;
    width: 34px;
    height: 20px;
    padding: 2px;
    border: 0;
    border-radius: 13px;
    background: var(--line-strong);
    transition: background 0.15s;
  }

  span {
    display: block;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgba(28, 25, 56, 0.3);
    transition: transform 0.15s;
  }

  .on {
    background: var(--accent);
  }

  .on.up {
    background: var(--up);
  }

  .on.busy {
    background: var(--busy);
  }

  .on span {
    transform: translateX(14px);
  }

  .large {
    width: 44px;
    height: 26px;
  }

  .large span {
    width: 22px;
    height: 22px;
  }

  .large.on span {
    transform: translateX(18px);
  }

  button:disabled {
    opacity: 0.5;
  }
</style>
