<script lang="ts">
  // Which of this computer's folders the other computer can browse (and maybe add to).
  import Icon from "../../mutagen/components/Icon.svelte";
  import Modal from "../../mutagen/components/Modal.svelte";
  import { ws } from "../api";
  import { act, st } from "../state.svelte";
  import type { ShareCfg } from "../types";

  let { dir, onclose }: { dir: string; onclose: () => void } = $props();

  const shares = $derived(st.config?.files.shares ?? []);
  const base = (p: string) => p.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || p;
  let name = $state("");
  let write = $state(false);
  $effect.pre(() => {
    if (!name) name = base(dir);
  });
  const taken = $derived(shares.some((s) => s.name === name.trim()));
  const already = $derived(shares.some((s) => s.path === dir));

  async function save(next: ShareCfg[]) {
    const c = await act(() => ws.setShares(next));
    if (c) st.config = c;
  }
</script>

<Modal title="Folders I share" width={540} {onclose}>
  {#snippet sub()}The other computer can browse these and copy files out of them. It can only add files where you allow it, and it never overwrites or deletes anything.{/snippet}
  <div class="list">
    {#each shares as s, i (s.name)}
      <div class="sh">
        <span class="ic"><Icon name="folder" size={18} /></span>
        <div class="w-grow">
          <b>{s.name}</b>
          <div class="mono path">{s.path}</div>
          <label class="w-check"><input type="checkbox" checked={s.write}
            onchange={(e) => save(shares.map((x, j) => (j === i ? { ...x, write: e.currentTarget.checked } : x)))} /> Let the other computer add files and folders</label>
        </div>
        <button class="btn small ghost danger" onclick={() => save(shares.filter((_, j) => j !== i))}>Stop sharing</button>
      </div>
    {:else}
      <p class="w-empty">Nothing is shared yet.</p>
    {/each}
  </div>

  <div class="add">
    {#if already}
      <p class="w-sub">The folder open on the left (<span class="mono">{dir}</span>) is already shared.</p>
    {:else}
      <b>Share the folder open on the left</b>
      <div class="mono path">{dir}</div>
      <div class="w-row">
        <input bind:value={name} placeholder="Name the other computer sees" />
        <button class="btn primary" disabled={!name.trim() || taken} onclick={() => save([...shares, { name: name.trim(), path: dir, write }])}>
          <Icon name="share" size={14} /> Share this folder
        </button>
      </div>
      <label class="w-check"><input type="checkbox" bind:checked={write} /> Let the other computer add files</label>
      {#if taken}<p class="warn">Another shared folder already has that name.</p>{/if}
    {/if}
  </div>
  {#snippet footer()}<button class="btn" onclick={onclose}>Close</button>{/snippet}
</Modal>

<style>
  .list { display: flex; flex-direction: column; gap: 8px; margin: 6px 0 14px; }
  .sh { display: flex; gap: 12px; align-items: flex-start; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--panel-2); }
  .ic { color: #d9a032; margin-top: 1px; }
  .path { font-size: 11.5px; color: var(--muted); margin: 2px 0 4px; word-break: break-all; }
  .w-check { font-size: 12.5px; color: var(--text-2); align-items: center; }
  .add { border-top: 1px solid var(--line); padding-top: 12px; display: flex; flex-direction: column; gap: 6px; }
  .warn { color: var(--warn); margin: 0; font-size: 12.5px; }
</style>
