<script lang="ts">
  import { addConnection } from "./api";
  import Dialog from "./Dialog.svelte";

  let { onadded, onclose }: { onadded: (id: number) => void; onclose: () => void } = $props();

  let name = $state("");
  let managementUrl = $state("");
</script>

<Dialog
  title="Add connection"
  action="Add"
  working="Adding…"
  run={async () => onadded(await addConnection(name, managementUrl))}
  {onclose}
>
  <label>
    Name
    <input class="field" bind:value={name} required maxlength="64" spellcheck="false" autocomplete="off" />
  </label>
  <label>
    Management URL
    <input
      class="field"
      bind:value={managementUrl}
      required
      placeholder="https://netbird.example.com"
      spellcheck="false"
      autocomplete="off"
      autocapitalize="off"
    />
  </label>
</Dialog>
