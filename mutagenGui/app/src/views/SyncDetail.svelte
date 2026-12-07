<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import StatusDot from "../components/StatusDot.svelte";
  import { specFromSync, syncSettingsList } from "../lib/flags";
  import { ago, bytes, count, endpointWhere, joinLocal, labelsOf, sessionName, syncStatus, syncUrl, tilde } from "../lib/format";
  import { api } from "../lib/api";
  import { app, confirm, copy, errText, openCreate, sessionAction, toast } from "../lib/state.svelte";
  import type { Change, Endpoint, SyncSession } from "../lib/types";

  let { s }: { s: SyncSession } = $props();
  const st = $derived(syncStatus(s));
  const name = $derived(sessionName(s));
  let tab = $state<"overview" | "conflicts" | "problems" | "settings">("overview");
  let menu = $state(false);

  const conflicts = $derived(s.conflicts ?? []);
  const problems = $derived(
    (["alpha", "beta"] as const).flatMap((side) => [
      ...(s[side].scanProblems ?? []).map((p) => ({ side, kind: "scan", ...p })),
      ...(s[side].transitionProblems ?? []).map((p) => ({ side, kind: "write", ...p })),
    ]),
  );
  const twoWaySafe = $derived(!s.mode || s.mode === "two-way-safe" || s.mode === "one-way-safe");

  // opening a session with conflicts starts on its Conflicts tab
  let lastId = "";
  $effect(() => {
    if (s.identifier !== lastId) {
      lastId = s.identifier;
      tab = conflicts.length ? "conflicts" : "overview";
      menu = false;
    }
  });

  async function keep(root: string, side: "alpha" | "beta") {
    const other = side === "alpha" ? "beta" : "alpha";
    const ep = s[other];
    const ok = await confirm({
      title: `Keep ${side}'s version of “${root}”?`,
      body: `This deletes “${root}” on ${other} (${endpointWhere(ep)}: ${ep.path}), then syncs, so ${side}'s copy replaces it.${ep.protocol !== "local" ? " The delete runs over " + (ep.protocol === "ssh" ? "SSH" : "docker exec") + "." : ""} It can't be undone.`,
      confirm: `Keep ${side}`,
      danger: true,
    });
    if (!ok) return;
    try {
      toast(await api.resolveConflict(s.identifier, root, side), "ok");
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  function describe(c: Change) {
    const k = (e: Change["old"]) => (e ? (e.kind === "directory" ? "folder" : e.kind === "symlink" ? "link" : e.kind) : "nothing");
    if (!c.old && c.new) return `created ${k(c.new)}`;
    if (c.old && !c.new) return `deleted ${k(c.old)}`;
    if (c.old?.kind !== c.new?.kind) return `${k(c.old)} → ${k(c.new)}`;
    return `modified ${k(c.new)}`;
  }

  function open(ep: Endpoint, rel = "", reveal = false) {
    api.openPath(joinLocal(ep.path, rel), reveal).catch((e) => toast(errText(e), "error"));
  }

  function editRecreate() {
    openCreate("sync", specFromSync(s), { id: s.identifier, name });
  }
  function duplicate() {
    const spec = specFromSync(s);
    spec.name = spec.name ? `${spec.name}-copy` : "";
    openCreate("sync", spec);
  }
  async function copyCommand() {
    try {
      const p = await api.previewCreate(specFromSync(s));
      copy(p.line, "Create command copied");
    } catch (e) {
      toast(errText(e), "error");
    }
  }
</script>

<aside class="detail">
  <header>
    <div class="title">
      <StatusDot tone={st.tone} size={11} />
      <h2>{name}</h2>
      <button class="icon-btn close" onclick={() => (app.selectedSync = null)} aria-label="Close"><Icon name="x" /></button>
    </div>
    <div class="status" class:err={st.tone === "error"}>{st.label}{s.paused ? "" : ` · ${count(s.successfulCycles, "cycle")}`}</div>
    {#if s.lastError}<div class="error"><Icon name="error" size={14} /> {s.lastError}</div>{/if}
    <div class="actions">
      <button class="btn small" onclick={() => sessionAction("sync", "flush", [s.identifier], [name])}><Icon name="flush" size={13} /> Flush</button>
      {#if s.paused}
        <button class="btn small" onclick={() => sessionAction("sync", "resume", [s.identifier], [name])}><Icon name="play" size={13} /> Resume</button>
      {:else}
        <button class="btn small" onclick={() => sessionAction("sync", "pause", [s.identifier], [name])}><Icon name="pause" size={13} /> Pause</button>
      {/if}
      <button class="btn small" onclick={editRecreate}><Icon name="edit" size={13} /> Edit</button>
      <div class="menuwrap">
        <button class="btn small" onclick={() => (menu = !menu)} aria-label="More"><Icon name="more" size={14} /></button>
        {#if menu}
          <div class="menu" role="menu" tabindex="-1" onmouseleave={() => (menu = false)}>
            <button onclick={() => { menu = false; duplicate(); }}><Icon name="duplicate" size={14} /> Duplicate…</button>
            <button onclick={() => { menu = false; copyCommand(); }}><Icon name="terminal" size={14} /> Copy create command</button>
            <button onclick={() => { menu = false; copy(s.identifier, "Identifier copied"); }}><Icon name="copy" size={14} /> Copy identifier</button>
            <button onclick={() => { menu = false; sessionAction("sync", "reset", [s.identifier], [name]); }}><Icon name="reset" size={14} /> Reset history…</button>
            <hr />
            <button class="danger" onclick={() => { menu = false; sessionAction("sync", "terminate", [s.identifier], [name]); }}><Icon name="trash" size={14} /> Terminate…</button>
          </div>
        {/if}
      </div>
    </div>
    <nav class="tabs">
      <button class:on={tab === "overview"} onclick={() => (tab = "overview")}>Overview</button>
      <button class:on={tab === "conflicts"} onclick={() => (tab = "conflicts")}>Conflicts{#if conflicts.length}<span class="badge">{conflicts.length}</span>{/if}</button>
      <button class:on={tab === "problems"} onclick={() => (tab = "problems")}>Problems{#if problems.length}<span class="badge">{problems.length}</span>{/if}</button>
      <button class:on={tab === "settings"} onclick={() => (tab = "settings")}>Settings</button>
    </nav>
  </header>

  <div class="body">
    {#if tab === "overview"}
      {#each [["alpha", s.alpha], ["beta", s.beta]] as [side, ep]}
        {@const e = ep as Endpoint}
        <section class="epcard">
          <div class="ephead">
            <span class="side">{side}</span>
            <span class="where"><Icon name={e.protocol === "ssh" ? "server" : e.protocol === "docker" ? "box" : "laptop"} size={13} /> {endpointWhere(e)}</span>
            <span class="conn" class:off={!e.connected}>{e.connected ? "Connected" : "Not connected"}</span>
          </div>
          <div class="path mono" title={e.path}>{tilde(e.path)}</div>
          <div class="nums">
            <span><b>{(e.files ?? 0).toLocaleString()}</b> files</span>
            <span><b>{(e.directories ?? 0).toLocaleString()}</b> folders</span>
            <span><b>{(e.symbolicLinks ?? 0).toLocaleString()}</b> links</span>
            <span><b>{bytes(e.totalFileSize)}</b></span>
          </div>
          {#if e.stagingProgress}
            {@const p = e.stagingProgress}
            <div class="staging">
              <div class="bar"><span style="width:{p.expectedFiles ? Math.round((p.receivedFiles / p.expectedFiles) * 100) : 0}%"></span></div>
              <span class="muted small">Receiving {p.receivedFiles}/{p.expectedFiles} files · {bytes(p.totalReceivedSize)}{p.path ? ` · ${p.path}` : ""}</span>
            </div>
          {/if}
          <div class="eprow">
            {#if e.protocol === "local"}
              <button class="btn small" onclick={() => open(e)}><Icon name="folder" size={13} /> Open folder</button>
            {/if}
            <button class="btn small ghost" onclick={() => copy(syncUrl(e), "URL copied")}><Icon name="copy" size={13} /> Copy URL</button>
          </div>
        </section>
      {/each}
      <dl class="meta">
        <dt>Identifier</dt><dd class="mono">{s.identifier}</dd>
        <dt>Created</dt><dd>{new Date(s.creationTime).toLocaleString()} ({ago(s.creationTime)}) with Mutagen {s.creatingVersion}</dd>
        {#if labelsOf(s).length}<dt>Labels</dt><dd>{#each labelsOf(s) as l}<span class="lbl">{l}</span>{/each}</dd>{/if}
        {#if s.labels?.["io.mutagen.project"]}<dt>Project</dt><dd class="mono">{s.labels["io.mutagen.project"]}</dd>{/if}
      </dl>
    {:else if tab === "conflicts"}
      {#if conflicts.length === 0}
        <div class="empty"><Icon name="check" size={18} /> No conflicts.</div>
      {:else}
        <p class="note">Both sides changed these since the last sync{twoWaySafe ? ", so Mutagen left them alone" : ""}. Keep one side's version and the other side's copy is deleted and replaced.{s.excludedConflicts ? ` (${s.excludedConflicts} more not shown by Mutagen.)` : ""}</p>
        {#each conflicts as c}
          <div class="conflict">
            <div class="croot mono">{c.root}</div>
            <div class="csides">
              {#each [["alpha", c.alphaChanges], ["beta", c.betaChanges]] as [side, changes]}
                {@const ep = s[side as "alpha" | "beta"]}
                <div class="cside">
                  <span class="side">{side}</span>
                  {#each (changes as Change[]).slice(0, 4) as ch}
                    <div class="chg"><span class="mono">{ch.path || "(root)"}</span> <span class="muted">{describe(ch)}</span></div>
                  {/each}
                  {#if (changes as Change[]).length > 4}<div class="muted small">+{(changes as Change[]).length - 4} more</div>{/if}
                  <div class="eprow">
                    <button class="btn small primary" onclick={() => keep(c.root, side as "alpha" | "beta")}><Icon name="check" size={13} /> Keep {side}</button>
                    {#if ep.protocol === "local"}<button class="btn small ghost" onclick={() => open(ep, c.root, true)} title="Show in folder"><Icon name="folder" size={13} /></button>{/if}
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/each}
      {/if}
    {:else if tab === "problems"}
      {#if problems.length === 0}
        <div class="empty"><Icon name="check" size={18} /> No problems.</div>
      {:else}
        <p class="note">Files Mutagen couldn't read (scan) or couldn't write (apply) on one side. Fix the cause (often permissions or a file in use); Mutagen retries on the next cycle.</p>
        {#each problems as p}
          <div class="prob">
            <span class="side">{p.side} · {p.kind}</span>
            <span class="mono">{p.path || "(root)"}</span>
            <span class="err small">{p.error}</span>
          </div>
        {/each}
      {/if}
    {:else}
      <dl class="meta">
        {#each syncSettingsList(s) as [k, v]}<dt>{k}</dt><dd>{v}</dd>{/each}
        <dt>Ignored</dt>
        <dd>{#if s.ignore?.paths?.length}{#each s.ignore.paths as p}<span class="lbl mono">{p}</span>{/each}{:else}<span class="muted">nothing extra</span>{/if}</dd>
      </dl>
      <p class="note">Settings not listed use Mutagen's defaults or your global configuration. To change them, use <b>Edit</b>, which recreates the session.</p>
    {/if}
  </div>
</aside>

<style>
  .detail { border-left: 1px solid var(--line); background: var(--panel); display: flex; flex-direction: column; min-height: 0; min-width: 0; }
  header { padding: 14px 16px 0; border-bottom: 1px solid var(--line); }
  .title { display: flex; align-items: center; gap: 10px; }
  h2 { margin: 0; font-size: 17px; flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .status { color: var(--muted); font-size: 12.5px; margin: 4px 0 0 21px; }
  .status.err { color: var(--err); }
  .error { margin-top: 10px; background: color-mix(in srgb, var(--err) 10%, transparent); color: var(--err); padding: 8px 10px; border-radius: 8px; font-size: 12.5px; display: flex; gap: 8px; word-break: break-word; }
  .actions { display: flex; gap: 6px; margin: 12px 0; flex-wrap: wrap; }
  .menuwrap { position: relative; }
  .menu { position: absolute; right: 0; top: calc(100% + 4px); background: var(--panel); border: 1px solid var(--line); border-radius: 10px; box-shadow: var(--shadow-lg); padding: 4px; z-index: 20; min-width: 210px; display: flex; flex-direction: column; }
  .menu button { display: flex; gap: 8px; align-items: center; border: 0; background: none; padding: 7px 10px; border-radius: 6px; text-align: left; font-size: 13px; }
  .menu button:hover { background: var(--hover); }
  .menu .danger { color: var(--err); }
  .menu hr { border: 0; border-top: 1px solid var(--line); margin: 4px 0; }
  .tabs { display: flex; gap: 2px; }
  .tabs button { border: 0; background: none; padding: 8px 10px; border-bottom: 2px solid transparent; color: var(--muted); font-weight: 550; display: flex; gap: 6px; align-items: center; border-radius: 0; }
  .tabs button.on { color: var(--text); border-bottom-color: var(--accent); }
  .badge { background: var(--warn); color: white; border-radius: 9px; font-size: 10.5px; padding: 0 6px; font-weight: 700; }
  .body { overflow: auto; padding: 14px 16px 24px; display: flex; flex-direction: column; gap: 12px; }
  .epcard { border: 1px solid var(--line); border-radius: 12px; padding: 12px; display: flex; flex-direction: column; gap: 8px; background: var(--panel-2); }
  .ephead { display: flex; gap: 10px; align-items: center; font-size: 12.5px; }
  .side { text-transform: uppercase; font-size: 10.5px; letter-spacing: 0.06em; font-weight: 700; color: var(--accent); }
  .where { display: flex; gap: 5px; align-items: center; color: var(--text-2); flex: 1; }
  .conn { font-size: 11.5px; color: var(--ok); }
  .conn.off { color: var(--err); }
  .path { font-size: 12.5px; word-break: break-all; }
  .nums { display: flex; gap: 14px; font-size: 12px; color: var(--muted); flex-wrap: wrap; }
  .nums b { color: var(--text); font-weight: 650; }
  .eprow { display: flex; gap: 6px; flex-wrap: wrap; }
  .staging { display: flex; flex-direction: column; gap: 4px; }
  .bar { height: 6px; border-radius: 3px; background: var(--chip); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--busy); transition: width 0.4s; }
  .meta { display: grid; grid-template-columns: 110px 1fr; gap: 6px 12px; margin: 0; font-size: 12.5px; }
  .meta dt { color: var(--muted); }
  .meta dd { margin: 0; word-break: break-word; display: flex; flex-wrap: wrap; gap: 4px; }
  .lbl { font-size: 11.5px; background: var(--chip); border-radius: 5px; padding: 0 6px; }
  .note { color: var(--text-2); font-size: 12.5px; line-height: 1.5; margin: 0; }
  .empty { color: var(--muted); display: flex; gap: 8px; align-items: center; padding: 20px 4px; }
  .conflict { border: 1px solid color-mix(in srgb, var(--warn) 35%, var(--line)); border-radius: 12px; overflow: hidden; }
  .croot { padding: 8px 12px; background: color-mix(in srgb, var(--warn) 10%, var(--panel)); font-weight: 600; font-size: 12.5px; word-break: break-all; }
  .csides { display: grid; grid-template-columns: 1fr 1fr; }
  .cside { padding: 10px 12px; display: flex; flex-direction: column; gap: 6px; font-size: 12px; }
  .cside + .cside { border-left: 1px solid var(--line); }
  .chg { word-break: break-all; }
  .prob { display: flex; flex-direction: column; gap: 3px; padding: 8px 10px; border: 1px solid var(--line); border-radius: 8px; font-size: 12.5px; word-break: break-all; }
  .err { color: var(--err); }
  .small { font-size: 12px; }
</style>
