<script lang="ts">
  import type { Tone } from "../lib/format";
  let { tone, pulse = false, size = 9 }: { tone: Tone; pulse?: boolean; size?: number } = $props();
</script>

<span class="dot {tone}" class:pulse={pulse || tone === "busy"} style="--s:{size}px"></span>

<style>
  .dot { width: var(--s); height: var(--s); border-radius: 50%; display: inline-block; flex: none; background: var(--c); position: relative; }
  .ok { --c: var(--ok); }
  .busy { --c: var(--busy); }
  .warn { --c: var(--warn); }
  .error { --c: var(--err); }
  .paused, .off { --c: var(--muted-2); }
  .pulse::after {
    content: ""; position: absolute; inset: 0; border-radius: 50%; background: var(--c);
    animation: ping 1.4s cubic-bezier(0, 0, 0.2, 1) infinite;
  }
  @keyframes ping { 75%, 100% { transform: scale(2.2); opacity: 0; } }
</style>
