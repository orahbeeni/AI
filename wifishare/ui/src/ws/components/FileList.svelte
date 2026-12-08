<script lang="ts">
  // One pane's rows: click selects, Shift/Ctrl(Cmd) extend, double-click opens a folder.
  import Icon from "../../mutagen/components/Icon.svelte";
  import { bytes } from "../../mutagen/lib/format";
  import type { Item } from "../types";

  let { items, selected = $bindable(), onopen, empty = "This folder is empty." }: {
    items: Item[];
    selected: Set<string>;
    onopen: (name: string) => void;
    empty?: string;
  } = $props();

  let anchor = $state<number | null>(null);

  function click(e: MouseEvent, i: number) {
    const name = items[i].name;
    const n = new Set(selected);
    if (e.shiftKey && anchor !== null) {
      if (!(e.ctrlKey || e.metaKey)) n.clear();
      const [lo, hi] = [Math.min(anchor, i), Math.max(anchor, i)];
      for (const it of items.slice(lo, hi + 1)) n.add(it.name);
    } else if (e.ctrlKey || e.metaKey) {
      if (!n.delete(name)) n.add(name);
      anchor = i;
    } else {
      n.clear();
      n.add(name);
      anchor = i;
    }
    selected = n;
  }
</script>

<div class="list" role="listbox" aria-multiselectable="true">
  {#each items as it, i (it.name)}
    <div class="row" class:sel={selected.has(it.name)} role="option" aria-selected={selected.has(it.name)} tabindex="-1"
      onclick={(e) => click(e, i)} ondblclick={() => it.dir && onopen(it.name)} onkeydown={(e) => e.key === "Enter" && it.dir && onopen(it.name)}>
      <span class="ic" class:dir={it.dir}><Icon name={it.dir ? "folder" : "file"} size={16} /></span>
      <span class="nm">{it.name}</span>
      <span class="sz">{it.dir ? "" : bytes(it.size)}</span>
    </div>
  {:else}
    <p class="empty">{empty}</p>
  {/each}
</div>

<style>
  .list { overflow: auto; flex: 1; min-height: 0; padding: 4px; }
  .row { display: flex; align-items: center; gap: 10px; padding: 0 10px; height: 30px; border-radius: 7px; cursor: default; }
  .row:hover { background: var(--hover); }
  .row.sel { background: var(--accent-soft); }
  .ic { color: var(--muted); display: flex; }
  .ic.dir { color: #d9a032; }
  .nm { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sz { color: var(--muted); font-size: 12px; white-space: nowrap; }
  .empty { color: var(--muted); padding: 10px; margin: 0; }
</style>
