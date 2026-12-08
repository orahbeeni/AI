<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import Icon from "../../mutagen/components/Icon.svelte";
  import { copy } from "../../mutagen/lib/state.svelte";
  import { ws } from "../api";

  let lines = $state<string[]>([]);
  let box: HTMLDivElement | undefined = $state();
  let follow = true;

  async function load() {
    const next = await ws.log();
    if (next.length === lines.length && next[next.length - 1] === lines[lines.length - 1]) return;
    lines = next;
    await tick();
    if (follow && box) box.scrollTop = box.scrollHeight;
  }
  load();
  const timer = setInterval(load, 1000);
  onDestroy(() => clearInterval(timer));

  function scrolled() {
    if (box) follow = box.scrollTop + box.clientHeight >= box.scrollHeight - 30;
  }
</script>

<div class="log">
  <div class="bar">
    <span class="w-sub">{lines.length} lines · newest at the bottom</span>
    <span class="w-grow"></span>
    <button class="btn small" onclick={() => copy(lines.join("\n"), "Log copied")}><Icon name="copy" size={13} /> Copy all</button>
  </div>
  <div class="out" bind:this={box} onscroll={scrolled}>
    {#each lines as l}<div class:warn={l.includes(" WARN ")} class:err={l.includes(" ERROR ")}>{l}</div>{/each}
  </div>
</div>

<style>
  .log { display: flex; flex-direction: column; height: 100%; padding: 14px 20px 18px; gap: 10px; min-height: 0; }
  .bar { display: flex; align-items: center; gap: 10px; }
  .out { flex: 1; overflow: auto; background: var(--code-bg); color: var(--code-fg); border-radius: 12px; padding: 12px 14px; font: 12px/1.55 var(--mono); user-select: text; -webkit-user-select: text; white-space: pre-wrap; word-break: break-word; }
  .warn { color: #fbbf24; }
  .err { color: #f87171; }
</style>
