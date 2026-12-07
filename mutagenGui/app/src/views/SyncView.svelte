<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import StatusDot from "../components/StatusDot.svelte";
  import { bytes, count, endpointWhere, labelsOf, needsAttention, problemCount, sessionName, shortPath, syncStatus, syncUrl, tilde } from "../lib/format";
  import { app, openCreate, sessionAction, type Action } from "../lib/state.svelte";
  import type { SyncSession } from "../lib/types";
  import SyncDetail from "./SyncDetail.svelte";

  let filter = $state<"all" | "active" | "paused" | "attention">("all");
  let label = $state("");
  let picked = $state<Set<string>>(new Set());

  const all = $derived(app.snap?.sync ?? []);
  const labels = $derived([...new Set(all.flatMap(labelsOf))].sort());
  const rows = $derived(
    all.filter((s) => {
      if (filter === "active" && s.paused) return false;
      if (filter === "paused" && !s.paused) return false;
      if (filter === "attention" && !needsAttention(s)) return false;
      if (label && !labelsOf(s).includes(label)) return false;
      const q = app.search.trim().toLowerCase();
      if (q) {
        const hay = [s.name, s.identifier, syncUrl(s.alpha), syncUrl(s.beta), ...labelsOf(s), syncStatus(s).label].join(" ").toLowerCase();
        if (!q.split(/\s+/).every((w) => hay.includes(w))) return false;
      }
      return true;
    }),
  );
  const selected = $derived(all.find((s) => s.identifier === app.selectedSync) ?? null);
  const pickedRows = $derived(rows.filter((r) => picked.has(r.identifier)));

  function toggle(id: string) {
    const n = new Set(picked);
    if (n.has(id)) n.delete(id);
    else n.add(id);
    picked = n;
  }
  function toggleAll() {
    picked = pickedRows.length === rows.length ? new Set() : new Set(rows.map((r) => r.identifier));
  }
  async function bulk(a: Action) {
    await sessionAction("sync", a, pickedRows.map((r) => r.identifier), pickedRows.map(sessionName));
    if (a === "terminate") picked = new Set();
  }

  function icon(p: string) {
    return p === "ssh" ? "server" : p === "docker" ? "box" : "laptop";
  }
  function staging(s: SyncSession) {
    const p = s.alpha.stagingProgress ?? s.beta.stagingProgress;
    if (!p || !p.expectedFiles) return null;
    return { pct: Math.min(100, Math.round((p.receivedFiles / p.expectedFiles) * 100)), text: `${p.receivedFiles}/${p.expectedFiles} files · ${bytes(p.totalReceivedSize)}` };
  }
</script>

<div class="wrap" class:split={!!selected}>
  <div class="list">
    <div class="toolbar">
      <div class="seg">
        {#each [["all", "All"], ["active", "Active"], ["paused", "Paused"], ["attention", "Needs attention"]] as [v, t]}
          <button class:on={filter === v} onclick={() => (filter = v as typeof filter)}>{t}{#if v === "attention" && all.filter(needsAttention).length}<span class="badge">{all.filter(needsAttention).length}</span>{/if}</button>
        {/each}
      </div>
      {#if labels.length}
        <select class="labelsel" bind:value={label} title="Filter by label">
          <option value="">All labels</option>
          {#each labels as l}<option value={l}>{l}</option>{/each}
        </select>
      {/if}
      <span class="grow"></span>
      {#if pickedRows.length}
        <span class="muted small">{pickedRows.length} selected</span>
        <button class="btn small" onclick={() => bulk("flush")} title="Flush"><Icon name="flush" size={13} /> Flush</button>
        <button class="btn small" onclick={() => bulk("pause")}><Icon name="pause" size={13} /> Pause</button>
        <button class="btn small" onclick={() => bulk("resume")}><Icon name="play" size={13} /> Resume</button>
        <button class="btn small" onclick={() => bulk("reset")}><Icon name="reset" size={13} /> Reset</button>
        <button class="btn small danger" onclick={() => bulk("terminate")}><Icon name="trash" size={13} /> Terminate</button>
      {/if}
    </div>

    {#if all.length === 0}
      <div class="empty">
        <div class="emptyicon"><Icon name="sync" size={26} /></div>
        <h3>No sync sessions yet</h3>
        <p>A sync session keeps two folders in step: a local one and one on a server, in a container, or elsewhere on this computer.</p>
        <button class="btn primary" onclick={() => openCreate("sync")}><Icon name="plus" /> New sync session</button>
      </div>
    {:else if rows.length === 0}
      <div class="empty"><p>No session matches.</p></div>
    {:else}
      <div class="table" role="table">
        <div class="tr th" role="row">
          <span class="c-check"><input type="checkbox" checked={pickedRows.length === rows.length && rows.length > 0} indeterminate={pickedRows.length > 0 && pickedRows.length < rows.length} onchange={toggleAll} aria-label="Select all" /></span>
          <span>Session</span>
          <span>Endpoints</span>
          <span>Contents</span>
          <span class="c-act"></span>
        </div>
        {#each rows as s (s.identifier)}
          {@const st = syncStatus(s)}
          {@const prog = staging(s)}
          <div class="tr" class:sel={s.identifier === app.selectedSync} role="row" tabindex="0"
            onclick={() => (app.selectedSync = s.identifier === app.selectedSync ? null : s.identifier)}
            onkeydown={(e) => e.key === "Enter" && (app.selectedSync = s.identifier)}>
            <span class="c-check" role="presentation" onclick={(e) => e.stopPropagation()}>
              <input type="checkbox" checked={picked.has(s.identifier)} onchange={() => toggle(s.identifier)} aria-label="Select" />
            </span>
            <span class="c-name">
              <span class="nm"><StatusDot tone={st.tone} /> <b>{sessionName(s)}</b></span>
              <span class="sub" class:err={st.tone === "error"}>{st.detail ?? st.label}
                {#if s.conflicts?.length}<span class="pill warn">{s.conflicts.length} conflict{s.conflicts.length > 1 ? "s" : ""}</span>{/if}
                {#if problemCount(s)}<span class="pill warn">{problemCount(s)} problem{problemCount(s) > 1 ? "s" : ""}</span>{/if}
              </span>
              {#if labelsOf(s).length}<span class="lbls">{#each labelsOf(s) as l}<span class="lbl">{l}</span>{/each}</span>{/if}
            </span>
            <span class="c-ep">
              <span class="ep" title={tilde(syncUrl(s.alpha))}><Icon name={icon(s.alpha.protocol)} size={13} /> <span class="mono">{s.alpha.protocol === "local" ? shortPath(s.alpha.path, selected ? 34 : 60) : endpointWhere(s.alpha) + ":" + shortPath(s.alpha.path, 30)}</span>{#if !s.alpha.connected && !s.paused}<span class="pill err">offline</span>{/if}</span>
              <span class="ep" title={tilde(syncUrl(s.beta))}><Icon name={icon(s.beta.protocol)} size={13} /> <span class="mono">{s.beta.protocol === "local" ? shortPath(s.beta.path, selected ? 34 : 60) : endpointWhere(s.beta) + ":" + shortPath(s.beta.path, 30)}</span>{#if !s.beta.connected && !s.paused}<span class="pill err">offline</span>{/if}</span>
            </span>
            <span class="c-cnt">
              {#if prog}
                <span class="bar"><span style="width:{prog.pct}%"></span></span>
                <span class="sub">{prog.text}</span>
              {:else}
                <span>{count(s.alpha.files, "file")} · {bytes(s.alpha.totalFileSize)}</span>
                <span class="sub">{count(s.successfulCycles, "cycle")}</span>
              {/if}
            </span>
            <span class="c-act" role="presentation" onclick={(e) => e.stopPropagation()}>
              <button class="icon-btn" title="Flush (sync now)" onclick={() => sessionAction("sync", "flush", [s.identifier], [sessionName(s)])}><Icon name="flush" size={15} /></button>
              {#if s.paused}
                <button class="icon-btn" title="Resume" onclick={() => sessionAction("sync", "resume", [s.identifier], [sessionName(s)])}><Icon name="play" size={15} /></button>
              {:else}
                <button class="icon-btn" title="Pause" onclick={() => sessionAction("sync", "pause", [s.identifier], [sessionName(s)])}><Icon name="pause" size={15} /></button>
              {/if}
            </span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
  {#if selected}
    <SyncDetail s={selected} />
  {/if}
</div>

<style>
  .wrap { display: grid; grid-template-columns: 1fr; height: 100%; min-height: 0; }
  .wrap.split { grid-template-columns: minmax(420px, 1fr) minmax(400px, 480px); }
  .list { overflow: auto; padding: 14px 20px 24px; min-width: 0; }
  .toolbar { display: flex; gap: 8px; align-items: center; margin-bottom: 12px; flex-wrap: wrap; }
  .grow { flex: 1; }
  .seg { display: flex; gap: 2px; background: var(--field); border: 1px solid var(--line); border-radius: 9px; padding: 3px; }
  .seg button { border: 0; background: none; padding: 4px 10px; border-radius: 6px; color: var(--text-2); font-size: 12.5px; display: flex; gap: 6px; align-items: center; }
  .seg button.on { background: var(--panel); color: var(--text); box-shadow: var(--shadow); font-weight: 600; }
  .badge { background: var(--warn); color: white; border-radius: 9px; font-size: 10.5px; padding: 0 6px; font-weight: 700; }
  .labelsel { width: auto; min-width: 150px; }
  .table { border: 1px solid var(--line); border-radius: 12px; background: var(--panel); overflow: hidden; }
  .tr { display: grid; grid-template-columns: 34px minmax(170px, 1.1fr) minmax(200px, 1.6fr) minmax(120px, 0.8fr) 76px; gap: 10px; align-items: center; padding: 10px 12px; border-top: 1px solid var(--line); cursor: default; }
  .split .tr { grid-template-columns: 34px minmax(150px, 1fr) minmax(160px, 1.3fr) 76px; }
  .split .c-cnt, .split .th span:nth-child(4) { display: none; }
  .tr:first-child { border-top: 0; }
  .tr:not(.th):hover { background: var(--hover); }
  .tr.sel { background: var(--accent-soft); }
  .th { font-size: 11.5px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); padding: 8px 12px; background: var(--panel-2); }
  .c-name, .c-ep, .c-cnt { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  .nm { display: flex; align-items: center; gap: 8px; }
  .nm b { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { color: var(--muted); font-size: 12px; display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
  .sub.err { color: var(--err); }
  .ep { display: flex; gap: 6px; align-items: center; font-size: 12.5px; min-width: 0; color: var(--text-2); }
  .ep .mono { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; font-size: 12px; }
  .c-cnt { font-size: 12.5px; }
  .c-act { display: flex; gap: 2px; justify-content: flex-end; }
  .lbls { display: flex; gap: 4px; flex-wrap: wrap; }
  .lbl { font-size: 11px; background: var(--chip); border-radius: 5px; padding: 0 6px; color: var(--text-2); }
  .pill { font-size: 10.5px; border-radius: 9px; padding: 0 7px; font-weight: 650; }
  .pill.warn { background: color-mix(in srgb, var(--warn) 18%, transparent); color: var(--warn); }
  .pill.err { background: color-mix(in srgb, var(--err) 15%, transparent); color: var(--err); }
  .bar { height: 6px; border-radius: 3px; background: var(--chip); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--busy); transition: width 0.4s; }
  .empty { text-align: center; padding: 60px 20px; color: var(--muted); display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .empty h3 { color: var(--text); margin: 6px 0 0; }
  .empty p { max-width: 440px; line-height: 1.5; margin: 0 0 8px; }
  .emptyicon { width: 52px; height: 52px; border-radius: 14px; background: var(--accent-soft); color: var(--accent); display: grid; place-items: center; }
  .small { font-size: 12px; }
</style>
