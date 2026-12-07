<script lang="ts">
  import { api } from "../lib/api";
  import { app, closeJob, copy, toast, errText } from "../lib/state.svelte";
  import { isSecretPrompt } from "../lib/term";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";

  const job = $derived([...app.jobs].reverse().find((j) => j.open));
  let answer = $state("");
  let reveal = $state(false);
  let out: HTMLPreElement | undefined = $state();
  let input: HTMLInputElement | undefined = $state();

  $effect(() => {
    job?.text;
    if (out) out.scrollTop = out.scrollHeight;
  });
  $effect(() => {
    if (job?.prompt && input) input.focus();
  });

  async function send(text: string) {
    if (!job) return;
    try {
      await api.jobInput(job.id, text + "\r");
      answer = "";
      reveal = false;
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  async function stop() {
    if (job) await api.jobKill(job.id).catch(() => {});
  }

  const secret = $derived(job ? isSecretPrompt(job.prompt) : false);
  const yesNo = $derived(job ? /yes\/no/i.test(job.prompt) : false);
</script>

{#if job}
  <Modal title={job.title} width={720} onclose={() => closeJob(job.id)}>
    {#snippet sub()}
      {#if !job.done}<span class="running"><span class="spin"></span> Running…</span>
      {:else if job.ok}<span class="okc"><Icon name="check" size={13} /> Finished</span>
      {:else}<span class="errc"><Icon name="error" size={13} /> Failed{job.code !== null ? ` (exit code ${job.code})` : ""}</span>{/if}
    {/snippet}
    <pre class="out" bind:this={out}>{job.text || " "}</pre>
    {#if !job.done}
      <div class="answer">
        {#if job.prompt}<div class="ask"><Icon name="info" size={14} /> Mutagen is asking: <b>{job.prompt}</b></div>{/if}
        <div class="row">
          {#if yesNo}
            <button class="btn primary" onclick={() => send("yes")}>Yes, trust this host</button>
            <button class="btn" onclick={() => send("no")}>No</button>
          {:else}
            <div class="inputwrap">
              <input bind:this={input} type={secret && !reveal ? "password" : "text"} bind:value={answer} placeholder={job.prompt ? "Type your answer" : "Send input to the command"}
                onkeydown={(e) => e.key === "Enter" && send(answer)} autocomplete="off" spellcheck="false" />
              {#if secret}<button class="icon-btn" title={reveal ? "Hide" : "Show"} onclick={() => (reveal = !reveal)}><Icon name="eye" size={15} /></button>{/if}
            </div>
            <button class="btn primary" onclick={() => send(answer)}>Send</button>
          {/if}
        </div>
      </div>
    {/if}
    {#snippet footer()}
      <button class="btn ghost" onclick={() => copy(job.text, "Output copied")}><Icon name="copy" size={14} /> Copy output</button>
      <span style="flex:1"></span>
      {#if !job.done}
        <button class="btn" onclick={stop}><Icon name="stop" size={14} /> Stop</button>
        <button class="btn" onclick={() => closeJob(job.id)}>Run in background</button>
      {:else}
        <button class="btn primary" onclick={() => closeJob(job.id)}>Close</button>
      {/if}
    {/snippet}
  </Modal>
{/if}

<style>
  .out {
    margin: 0; background: var(--code-bg); color: var(--code-fg); border-radius: 10px; padding: 12px 14px; height: 300px; overflow: auto;
    font: 12.5px/1.5 var(--mono); white-space: pre-wrap; word-break: break-word;
  }
  .answer { margin-top: 12px; display: flex; flex-direction: column; gap: 8px; }
  .ask { color: var(--text-2); font-size: 13px; display: flex; gap: 6px; align-items: center; }
  .row { display: flex; gap: 8px; }
  .inputwrap { flex: 1; display: flex; align-items: center; gap: 4px; border: 1px solid var(--line-2); border-radius: 8px; background: var(--field); padding-right: 4px; }
  .inputwrap input { border: 0; background: none; flex: 1; box-shadow: none; }
  .running, .okc, .errc { display: inline-flex; gap: 6px; align-items: center; }
  .okc { color: var(--ok); }
  .errc { color: var(--err); }
  .spin { width: 10px; height: 10px; border: 2px solid var(--accent); border-right-color: transparent; border-radius: 50%; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(1turn); } }
</style>
