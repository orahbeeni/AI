<script lang="ts">
  // One UI for both windows: "main" is wifishare, "mutagen" is the Sync manager.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import MutagenApp from "./mutagen/MutagenApp.svelte";
  import WsApp from "./ws/WsApp.svelte";

  const label = getCurrentWindow().label;
</script>

{#if label === "mutagen"}<MutagenApp />{:else}<WsApp />{/if}
