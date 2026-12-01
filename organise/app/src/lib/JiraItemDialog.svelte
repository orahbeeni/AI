<script lang="ts">
  // New item from a Jira ticket: paste the ticket's link (or type its number) and give it a name.
  // The item, "<TICKET> <name>", goes at the end of the list (or sub-list) the dialog was opened from.
  import { app, jiraFromInput } from "./state.svelte";

  const jira = $derived(app.doc.settings.jira);

  let ticketInput = $state("");
  let name = $state("");
  let ticketEl: HTMLInputElement | undefined = $state();
  let nameEl: HTMLInputElement | undefined = $state();

  const t = $derived(jiraFromInput(ticketInput, jira));
  const known = $derived(!!t && !!jira?.prefixes.some((p) => p.trim().toUpperCase() === t.prefix));
  const title = $derived(t ? `${t.key} ${name.trim()}`.trim() : "");
  const into = $derived(app.jiraDialog ? app.find(app.jiraDialog)?.node : undefined);

  $effect(() => {
    queueMicrotask(() => ticketEl?.focus());
  });

  function pasted() {
    // after pasting a link, carry on with the name
    queueMicrotask(() => t && nameEl?.focus());
  }

  function create(e: SubmitEvent) {
    e.preventDefault();
    if (!t) return ticketEl?.focus();
    const parent = app.jiraDialog;
    app.jiraDialog = null;
    const it = parent ? app.append(parent, title) : null;
    if (it) app.focus = { id: it.id, caret: "end" };
  }
</script>

<div class="scrim" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && (app.jiraDialog = null)}>
  <form class="dialog" onsubmit={create}>
    <h3>New item from a Jira ticket</h3>
    {#if into}<p class="into">Adds to {into.text || "Untitled"}</p>{/if}

    <label>
      <span class="lbl">Jira link or ticket number</span>
      <input
        bind:this={ticketEl}
        bind:value={ticketInput}
        onpaste={pasted}
        placeholder={jira?.url ? `${jira.url}${jira.prefixes[0] ?? "ECOMD"}-123` : "ECOMD-123"}
        spellcheck="false"
      />
      <span class="hint" class:bad={!!ticketInput.trim() && !t}>
        {#if !ticketInput.trim()}
          Paste the ticket's link, or type its number.
        {:else if !t}
          No ticket number found in that.
        {:else if !known}
          Ticket {t.key}. {t.prefix} isn't one of your prefixes in Settings › Jira, so it won't get a link.
        {:else}
          Ticket {t.key}
        {/if}
      </span>
    </label>

    <label>
      <span class="lbl">Name</span>
      <input bind:this={nameEl} bind:value={name} placeholder="e.g. Core Web Vitals" />
    </label>


    {#if title}<div class="preview">Item: <strong>{title}</strong></div>{/if}

    <div class="buttons">
      <button type="button" class="btn ghost" onclick={() => (app.jiraDialog = null)}>Cancel</button>
      <button type="submit" class="btn primary" disabled={!t}>Add item</button>
    </div>
  </form>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 50;
    background: rgba(15, 23, 42, 0.25);
    display: grid;
    place-items: start center;
    padding-top: 14vh;
  }
  .dialog {
    width: 440px;
    max-width: calc(100vw - 32px);
    background: var(--bg);
    border-radius: 14px;
    box-shadow: var(--shadow);
    padding: 20px 20px 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h3 {
    margin: 0;
    font-size: 16px;
  }
  .into {
    margin: -8px 0 0;
    font-size: 12.5px;
    color: var(--text3);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .lbl {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text2);
  }
  input {
    height: 36px;
    border-radius: 8px;
    border: 1px solid var(--line-strong);
    background: var(--bg);
    color: var(--text);
    padding: 0 11px;
    outline: none;
    font: inherit;
    font-size: 13.5px;
  }
  input:focus {
    border-color: var(--accent);
  }
  .hint {
    font-size: 12px;
    color: var(--text3);
  }
  .hint.bad {
    color: var(--amber);
  }
  .preview {
    font-size: 13px;
    color: var(--text2);
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .btn:disabled {
    opacity: 0.5;
    pointer-events: none;
  }
</style>
