<script lang="ts">
  import { app } from "../lib/state.svelte";
  import Modal from "./Modal.svelte";

  let typed = $state("");
  const req = $derived(app.confirm);
  const ready = $derived(!req?.typeToConfirm || typed.trim().toLowerCase() === req.typeToConfirm);

  let okBtn: HTMLButtonElement | undefined = $state();
  // focused a moment after opening, so a keypress still on its way (from whatever opened the dialog) can't press it
  $effect(() => {
    if (req && !req.typeToConfirm && okBtn) {
      const b = okBtn;
      const t = setTimeout(() => b.focus(), 300);
      return () => clearTimeout(t);
    }
  });

  function key(e: KeyboardEvent) {
    // the keypress that opened the dialog (Enter in the command palette) arrives here too; only a later one counts
    if (app.confirm && e.key === "Enter" && ready && performance.now() - app.confirm.opened > 300 && !(e.target instanceof HTMLTextAreaElement)) {
      e.preventDefault();
      done(true);
    }
  }

  function done(ok: boolean) {
    const r = app.confirm;
    app.confirm = null;
    typed = "";
    r?.resolve(ok);
  }
</script>

<svelte:window onkeydown={key} />

{#if req}
  <Modal title={req.title} width={460} onclose={() => done(false)}>
    <p class="body">{req.body}</p>
    {#if req.typeToConfirm}
      <label class="field">
        <span>Type <b>{req.typeToConfirm}</b> to confirm</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={typed} autofocus />
      </label>
    {/if}
    {#snippet footer()}
      <button class="btn" onclick={() => done(false)}>Cancel</button>
      <button class="btn primary" class:danger={req.danger} disabled={!ready} bind:this={okBtn} onclick={() => done(true)}>{req.confirm}</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .body { margin: 0 0 6px; line-height: 1.55; color: var(--text-2); }
  .field { margin-top: 12px; }
</style>
