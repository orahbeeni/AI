<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import { api } from "../lib/api";
  import { time } from "../lib/format";
  import { app, copy, runJob } from "../lib/state.svelte";
  import { splitArgs } from "../lib/term";

  let line = $state("");
  let open = $state<Set<number>>(new Set());
  let history: string[] = [];
  let hpos = -1;

  async function run() {
    let args = splitArgs(line.trim());
    if (args[0] === "mutagen") args = args.slice(1);
    if (!args.length) return;
    history.unshift(line.trim());
    hpos = -1;
    line = "";
    await runJob(args, `mutagen ${args.join(" ")}`, { show: true });
  }

  function key(e: KeyboardEvent) {
    if (e.key === "Enter") run();
    else if (e.key === "ArrowUp" && history.length) {
      hpos = Math.min(history.length - 1, hpos + 1);
      line = history[hpos];
      e.preventDefault();
    } else if (e.key === "ArrowDown") {
      hpos = Math.max(-1, hpos - 1);
      line = hpos >= 0 ? history[hpos] : "";
      e.preventDefault();
    }
  }

  function toggle(id: number) {
    const n = new Set(open);
    if (n.has(id)) n.delete(id);
    else n.add(id);
    open = n;
  }

  const examples = ["sync list -l", "sync monitor", "forward list -l", "version", "daemon start", "sync flush --all"];
</script>

<div class="page">
  <section class="console">
    <div class="prompt">
      <span class="dollar mono">mutagen</span>
      <input class="mono" bind:value={line} onkeydown={key} placeholder="sync list --long" spellcheck="false" autocomplete="off" />
      <button class="btn primary small" onclick={run} disabled={!line.trim()}><Icon name="play" size={13} /> Run</button>
    </div>
    <div class="ex">
      <span class="muted small">Any Mutagen command — the output opens in a console (stop long-running ones like <span class="mono">monitor</span> there).</span>
      {#each examples as x}<button class="tag mono" onclick={() => (line = x)}>{x}</button>{/each}
    </div>
  </section>

  <div class="head">
    <h3>Activity</h3>
    <span class="muted small">Everything the app ran, newest first (this session only)</span>
    <span class="grow"></span>
    {#if app.activity.length}<button class="btn small ghost" onclick={async () => { await api.clearActivity(); app.activity = app.activity.filter((e) => e.ok === null); }}>Clear</button>{/if}
  </div>

  <div class="log">
    {#each app.activity as e (e.id)}
      <div class="entry" class:fail={e.ok === false}>
        <button class="row" onclick={() => toggle(e.id)}>
          <span class="st">{#if e.ok === null}<span class="spin"></span>{:else}<Icon name={e.ok ? "check" : "error"} size={14} />{/if}</span>
          <span class="t">{e.title}</span>
          <span class="muted small">{time(e.time)}</span>
          <Icon name={open.has(e.id) ? "down" : "right"} size={14} />
        </button>
        {#if open.has(e.id)}
          <div class="more">
            {#if e.command}
              <div class="cmd"><code>{e.command}</code><button class="icon-btn" title="Copy" onclick={() => copy(e.command, "Command copied")}><Icon name="copy" size={13} /></button></div>
            {/if}
            {#if e.output}<pre>{e.output}</pre>{:else if e.ok !== null}<div class="muted small">No output.</div>{/if}
          </div>
        {/if}
      </div>
    {:else}
      <div class="empty">Nothing has run yet.</div>
    {/each}
  </div>
</div>

<style>
  .page { padding: 18px 24px 30px; display: flex; flex-direction: column; gap: 14px; max-width: 1100px; }
  .console { background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding: 12px; display: flex; flex-direction: column; gap: 8px; }
  .prompt { display: flex; gap: 8px; align-items: center; background: var(--code-bg); border-radius: 9px; padding: 4px 4px 4px 12px; }
  .dollar { color: var(--accent-2); font-weight: 600; font-size: 13px; }
  .prompt input { flex: 1; background: none !important; border: 0 !important; color: var(--code-fg) !important; box-shadow: none !important; }
  .ex { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .tag { font-size: 11.5px; border: 1px solid var(--line); background: var(--panel-2); border-radius: 6px; padding: 2px 7px; }
  .tag:hover { border-color: var(--accent); }
  .head { display: flex; gap: 10px; align-items: baseline; }
  .head h3 { margin: 0; font-size: 14px; }
  .grow { flex: 1; }
  .log { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); overflow: hidden; }
  .entry + .entry { border-top: 1px solid var(--line); }
  .row { display: flex; gap: 10px; align-items: center; width: 100%; border: 0; background: none; padding: 9px 12px; text-align: left; border-radius: 0; }
  .row:hover { background: var(--hover); }
  .st { color: var(--ok); display: flex; width: 16px; }
  .fail .st { color: var(--err); }
  .t { flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .more { padding: 0 12px 12px 38px; display: flex; flex-direction: column; gap: 8px; }
  .cmd { display: flex; align-items: center; gap: 8px; background: var(--panel-2); border: 1px solid var(--line); border-radius: 8px; padding: 6px 10px; }
  .cmd code { flex: 1; font: 12px var(--mono); word-break: break-all; }
  pre { margin: 0; background: var(--code-bg); color: var(--code-fg); padding: 10px 12px; border-radius: 8px; font: 12px/1.5 var(--mono); max-height: 300px; overflow: auto; white-space: pre-wrap; word-break: break-word; }
  .empty { padding: 30px; text-align: center; color: var(--muted); }
  .small { font-size: 12px; }
  .spin { width: 10px; height: 10px; border: 2px solid var(--accent); border-right-color: transparent; border-radius: 50%; animation: spin 0.8s linear infinite; display: inline-block; }
  @keyframes spin { to { transform: rotate(1turn); } }
</style>
