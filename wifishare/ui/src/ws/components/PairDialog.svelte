<script lang="ts">
  // A pairing code to compare: on the server (someone asks to pair) or on the computer that asked.
  import Icon from "../../mutagen/components/Icon.svelte";
  import { ws } from "../api";
  import { st } from "../state.svelte";

  const p = $derived(st.status?.pairPrompts[0] ?? null);

  function answer(accept: boolean) {
    if (p) ws.answerPair(p.id, accept);
  }
</script>

{#if p}
  <div class="backdrop">
    <div class="modal" role="dialog" aria-modal="true" aria-label="Pairing">
      <div class="ic"><Icon name="link" size={22} /></div>
      <h2>{p.incoming ? `Pair with ${p.peer}?` : "Check the code"}</h2>
      <p>
        {#if p.incoming && p.os === "Android"}The phone <b>{p.peer}</b> ({p.addr}) wants to send files here, see the folders you share, and let you browse it.
        {:else if p.incoming}<b>{p.peer}</b> ({p.os}, {p.addr}) wants to use this computer's keyboard, mouse and clipboard.
        {:else}Pairing with <b>{p.peer}</b> at {p.addr}.{/if}
      </p>
      <div class="code">{p.code}</div>
      <p class="muted">{p.incoming ? "Allow it only if the other device shows exactly the same code." : "The server shows a code too. If it is the same, confirm here and approve it there."}</p>
      <div class="acts">
        <button class="btn" onclick={() => answer(false)}>{p.incoming ? "Reject" : "Cancel"}</button>
        <button class="btn primary" onclick={() => answer(true)}>{p.incoming ? "Allow" : "The codes match"}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(10 12 20 / 0.5); display: grid; place-items: center; z-index: 70; backdrop-filter: blur(2px); }
  .modal { width: min(420px, calc(100vw - 40px)); background: var(--panel); border: 1px solid var(--line); border-radius: 16px; box-shadow: var(--shadow-lg); padding: 22px 24px 18px; text-align: center; }
  .ic { width: 44px; height: 44px; border-radius: 12px; background: var(--accent-soft); color: var(--accent); display: grid; place-items: center; margin: 0 auto 10px; }
  h2 { margin: 0 0 6px; font-size: 17px; }
  p { margin: 0 0 10px; color: var(--text-2); line-height: 1.5; }
  .muted { color: var(--muted); font-size: 12.5px; }
  .code { font: 700 38px/1.2 var(--mono); letter-spacing: 0.12em; margin: 8px 0 12px; padding: 10px; border-radius: 12px; background: var(--panel-2); border: 1px solid var(--line); }
  .acts { display: flex; gap: 8px; justify-content: flex-end; margin-top: 6px; }
</style>
