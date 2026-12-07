<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import StatusDot from "../components/StatusDot.svelte";
  import { specFromForward } from "../lib/flags";
  import { ago, bytes, endpointWhere, forwardStatus, forwardUrl, labelsOf, sessionName } from "../lib/format";
  import { api } from "../lib/api";
  import { app, copy, errText, openCreate, sessionAction, toast } from "../lib/state.svelte";
  import type { ForwardEndpoint, ForwardSession } from "../lib/types";

  const all = $derived(app.snap?.forward ?? []);
  const rows = $derived(
    all.filter((s) => {
      const q = app.search.trim().toLowerCase();
      if (!q) return true;
      const hay = [s.name, s.identifier, forwardUrl(s.source), forwardUrl(s.destination), ...labelsOf(s)].join(" ").toLowerCase();
      return q.split(/\s+/).every((w) => hay.includes(w));
    }),
  );
  const sel = $derived(all.find((s) => s.identifier === app.selectedForward) ?? null);

  function epText(e: ForwardEndpoint) {
    return e.protocol === "local" ? e.endpoint : `${endpointWhere(e)} → ${e.endpoint}`;
  }
  function icon(p: string) {
    return p === "ssh" ? "server" : p === "docker" ? "box" : "laptop";
  }
  async function copyCommand(s: ForwardSession) {
    try {
      copy((await api.previewCreate(specFromForward(s))).line, "Create command copied");
    } catch (e) {
      toast(errText(e), "error");
    }
  }
</script>

<div class="wrap" class:split={!!sel}>
  <div class="list">
    {#if all.length === 0}
      <div class="empty">
        <div class="emptyicon"><Icon name="forward" size={26} /></div>
        <h3>No forwarding sessions</h3>
        <p>Forwarding keeps a port open here that reaches a service on a server or in a container (or the other way round) — like an SSH tunnel that reconnects by itself.</p>
        <button class="btn primary" onclick={() => openCreate("forward")}><Icon name="plus" /> New forward</button>
      </div>
    {:else}
      <div class="cards">
        {#each rows as s (s.identifier)}
          {@const st = forwardStatus(s)}
          <div class="card" class:on={s.identifier === app.selectedForward} role="button" tabindex="0"
            onclick={() => (app.selectedForward = s.identifier === app.selectedForward ? null : s.identifier)}
            onkeydown={(e) => e.key === "Enter" && (app.selectedForward = s.identifier)}>
            <div class="top">
              <StatusDot tone={st.tone} />
              <b>{sessionName(s)}</b>
              <span class="muted small">{st.label}</span>
              <span class="grow"></span>
              <span class="acts" role="presentation" onclick={(e) => e.stopPropagation()}>
                {#if s.paused}
                  <button class="icon-btn" title="Resume" onclick={() => sessionAction("forward", "resume", [s.identifier], [sessionName(s)])}><Icon name="play" size={15} /></button>
                {:else}
                  <button class="icon-btn" title="Pause" onclick={() => sessionAction("forward", "pause", [s.identifier], [sessionName(s)])}><Icon name="pause" size={15} /></button>
                {/if}
              </span>
            </div>
            <div class="flow">
              <span class="ep"><Icon name={icon(s.source.protocol)} size={13} /> <span class="mono">{epText(s.source)}</span></span>
              <Icon name="arrow" size={14} class="arrow" />
              <span class="ep"><Icon name={icon(s.destination.protocol)} size={13} /> <span class="mono">{epText(s.destination)}</span></span>
            </div>
            {#if s.lastError}<div class="err small">{s.lastError}</div>{/if}
            <div class="nums">
              <span><b>{s.openConnections}</b> open</span>
              <span><b>{s.totalConnections}</b> total</span>
              <span>↑ <b>{bytes(s.totalOutboundData)}</b></span>
              <span>↓ <b>{bytes(s.totalInboundData)}</b></span>
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if sel}
    {@const st = forwardStatus(sel)}
    <aside class="detail">
      <div class="title">
        <StatusDot tone={st.tone} size={11} />
        <h2>{sessionName(sel)}</h2>
        <button class="icon-btn" onclick={() => (app.selectedForward = null)} aria-label="Close"><Icon name="x" /></button>
      </div>
      <div class="muted small" style="margin-left:21px">{st.label}</div>
      {#if sel.lastError}<div class="error"><Icon name="error" size={14} /> {sel.lastError}</div>{/if}
      <div class="actions">
        {#if sel.paused}
          <button class="btn small" onclick={() => sessionAction("forward", "resume", [sel.identifier], [sessionName(sel)])}><Icon name="play" size={13} /> Resume</button>
        {:else}
          <button class="btn small" onclick={() => sessionAction("forward", "pause", [sel.identifier], [sessionName(sel)])}><Icon name="pause" size={13} /> Pause</button>
        {/if}
        <button class="btn small" onclick={() => openCreate("forward", specFromForward(sel), { id: sel.identifier, name: sessionName(sel) })}><Icon name="edit" size={13} /> Edit</button>
        <button class="btn small" onclick={() => { const sp = specFromForward(sel); sp.name = sp.name ? sp.name + "-copy" : ""; openCreate("forward", sp); }}><Icon name="duplicate" size={13} /> Duplicate</button>
        <button class="btn small danger" onclick={() => sessionAction("forward", "terminate", [sel.identifier], [sessionName(sel)])}><Icon name="trash" size={13} /> Terminate</button>
      </div>
      {#each [["Source", sel.source], ["Destination", sel.destination]] as [label, ep]}
        {@const e = ep as ForwardEndpoint}
        <section class="epcard">
          <div class="ephead"><span class="side">{label}</span><span class="where">{endpointWhere(e)}</span><span class="conn" class:off={!e.connected}>{e.connected ? "Connected" : "Not connected"}</span></div>
          <div class="mono path">{e.endpoint}</div>
          <button class="btn small ghost" style="width:fit-content" onclick={() => copy(forwardUrl(e), "URL copied")}><Icon name="copy" size={13} /> Copy URL</button>
        </section>
      {/each}
      <dl class="meta">
        <dt>Connections</dt><dd>{sel.openConnections} open, {sel.totalConnections} since start</dd>
        <dt>Data</dt><dd>{bytes(sel.totalOutboundData)} out, {bytes(sel.totalInboundData)} in</dd>
        <dt>Identifier</dt><dd class="mono">{sel.identifier}</dd>
        <dt>Created</dt><dd>{ago(sel.creationTime)} with Mutagen {sel.creatingVersion}</dd>
        {#if labelsOf(sel).length}<dt>Labels</dt><dd>{labelsOf(sel).join(", ")}</dd>{/if}
      </dl>
      <button class="btn small ghost" style="width:fit-content" onclick={() => copyCommand(sel)}><Icon name="terminal" size={13} /> Copy create command</button>
    </aside>
  {/if}
</div>

<style>
  .wrap { display: grid; grid-template-columns: 1fr; height: 100%; min-height: 0; }
  .wrap.split { grid-template-columns: 1fr minmax(360px, 420px); }
  .list { overflow: auto; padding: 16px 20px 24px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(340px, 1fr)); gap: 12px; }
  .card { border: 1px solid var(--line); border-radius: 12px; padding: 12px 14px; background: var(--panel); display: flex; flex-direction: column; gap: 10px; cursor: default; }
  .card:hover { border-color: var(--line-2); }
  .card.on { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent) inset; }
  .top { display: flex; align-items: center; gap: 8px; }
  .grow { flex: 1; }
  .flow { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .flow :global(.arrow) { color: var(--muted); }
  .ep { display: flex; align-items: center; gap: 6px; background: var(--panel-2); border: 1px solid var(--line); border-radius: 8px; padding: 4px 8px; font-size: 12px; max-width: 100%; }
  .ep .mono { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nums { display: flex; gap: 14px; font-size: 12px; color: var(--muted); }
  .nums b { color: var(--text); }
  .detail { border-left: 1px solid var(--line); background: var(--panel); padding: 14px 16px; overflow: auto; display: flex; flex-direction: column; gap: 12px; }
  .title { display: flex; align-items: center; gap: 10px; }
  h2 { margin: 0; font-size: 17px; flex: 1; }
  .actions { display: flex; gap: 6px; flex-wrap: wrap; }
  .error { background: color-mix(in srgb, var(--err) 10%, transparent); color: var(--err); padding: 8px 10px; border-radius: 8px; font-size: 12.5px; display: flex; gap: 8px; }
  .epcard { border: 1px solid var(--line); border-radius: 12px; padding: 12px; display: flex; flex-direction: column; gap: 8px; background: var(--panel-2); }
  .ephead { display: flex; gap: 10px; align-items: center; font-size: 12.5px; }
  .side { text-transform: uppercase; font-size: 10.5px; letter-spacing: 0.06em; font-weight: 700; color: var(--accent); }
  .where { flex: 1; color: var(--text-2); }
  .conn { font-size: 11.5px; color: var(--ok); }
  .conn.off { color: var(--err); }
  .path { word-break: break-all; font-size: 12.5px; }
  .meta { display: grid; grid-template-columns: 100px 1fr; gap: 6px 12px; margin: 0; font-size: 12.5px; }
  .meta dt { color: var(--muted); }
  .meta dd { margin: 0; word-break: break-all; }
  .empty { text-align: center; padding: 60px 20px; color: var(--muted); display: flex; flex-direction: column; align-items: center; gap: 8px; }
  .empty h3 { color: var(--text); margin: 6px 0 0; }
  .empty p { max-width: 460px; line-height: 1.5; margin: 0 0 8px; }
  .emptyicon { width: 52px; height: 52px; border-radius: 14px; background: var(--accent-soft); color: var(--accent); display: grid; place-items: center; }
  .err { color: var(--err); }
  .small { font-size: 12px; }
</style>
