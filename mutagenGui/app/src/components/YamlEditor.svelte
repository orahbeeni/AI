<script lang="ts">
  // A plain YAML editor: line numbers, Tab inserts two spaces, live validation, Ctrl/Cmd+S saves.
  import { api } from "../lib/api";
  import Icon from "./Icon.svelte";

  let { value = $bindable(""), onsave, height = "420px" }: { value: string; onsave?: () => void; height?: string } = $props();
  let error = $state<string | null>(null);
  let ta: HTMLTextAreaElement | undefined = $state();
  let gutter: HTMLDivElement | undefined = $state();
  const lines = $derived(value.split("\n").length);

  let timer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const v = value;
    clearTimeout(timer);
    timer = setTimeout(async () => (error = await api.checkYaml(v)), 250);
  });

  function key(e: KeyboardEvent) {
    if (e.key === "Tab" && ta) {
      e.preventDefault();
      const { selectionStart: a, selectionEnd: b } = ta;
      value = value.slice(0, a) + "  " + value.slice(b);
      requestAnimationFrame(() => ta && (ta.selectionStart = ta.selectionEnd = a + 2));
    } else if (e.key === "s" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      onsave?.();
    }
  }

  export function insert(text: string) {
    if (!ta) return;
    const a = ta.selectionStart;
    const lineStart = value.lastIndexOf("\n", a - 1) + 1;
    const pos = a === lineStart ? a : value.indexOf("\n", a) === -1 ? value.length : value.indexOf("\n", a) + 1;
    const pre = pos === value.length && value && !value.endsWith("\n") ? "\n" : "";
    value = value.slice(0, pos) + pre + text + (text.endsWith("\n") ? "" : "\n") + value.slice(pos);
    ta.focus();
  }
</script>

<div class="ed" style="height:{height}">
  <div class="gutter" bind:this={gutter} aria-hidden="true">
    {#each { length: lines } as _, i}<div>{i + 1}</div>{/each}
  </div>
  <textarea bind:this={ta} bind:value spellcheck="false" onkeydown={key} onscroll={() => gutter && ta && (gutter.scrollTop = ta.scrollTop)} wrap="off"></textarea>
</div>
<div class="status" class:bad={!!error}>
  {#if error}<Icon name="warn" size={13} /> {error}{:else}<Icon name="check" size={13} /> Valid YAML{/if}
</div>

<style>
  .ed { display: flex; border: 1px solid var(--line-2); border-radius: 10px; overflow: hidden; background: var(--code-bg); }
  .gutter { padding: 10px 8px 10px 10px; text-align: right; color: var(--muted-2); font: 12.5px/1.6 var(--mono); user-select: none; overflow: hidden; min-width: 38px; border-right: 1px solid color-mix(in srgb, var(--code-fg) 12%, transparent); }
  textarea { flex: 1; border: 0 !important; border-radius: 0 !important; resize: none; background: transparent !important; color: var(--code-fg) !important; font: 12.5px/1.6 var(--mono) !important; padding: 10px 12px !important; box-shadow: none !important; tab-size: 2; }
  .status { font-size: 12px; color: var(--ok); display: flex; gap: 6px; align-items: center; margin-top: 6px; }
  .status.bad { color: var(--err); }
</style>
