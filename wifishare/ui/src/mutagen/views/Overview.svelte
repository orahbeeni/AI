<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import StatusDot from "../components/StatusDot.svelte";
  import { ago, count, endpointWhere, forwardStatus, needsAttention, problemCount, sessionName, syncStatus, time } from "../lib/format";
  import { app, daemonAction, go, openCreate, sessionAction } from "../lib/state.svelte";

  const snap = $derived(app.snap);
  const d = $derived(snap?.daemon.state ?? "loading");
  const sync = $derived(snap?.sync ?? []);
  const fwd = $derived(snap?.forward ?? []);
  const conflicts = $derived(sync.reduce((n, s) => n + (s.conflicts?.length ?? 0), 0));
  const problems = $derived(sync.reduce((n, s) => n + problemCount(s), 0));
  const paused = $derived(sync.filter((s) => s.paused).length + fwd.filter((s) => s.paused).length);
  const healthy = $derived(sync.filter((s) => syncStatus(s).tone === "ok").length + fwd.filter((s) => forwardStatus(s).tone === "ok").length);
  const attention = $derived([
    ...sync.filter(needsAttention).map((s) => ({ kind: "sync" as const, s, st: syncStatus(s), why: why(s) })),
    ...fwd.filter((s) => ["error", "warn"].includes(forwardStatus(s).tone)).map((s) => ({ kind: "forward" as const, s, st: forwardStatus(s), why: s.lastError ?? forwardStatus(s).label })),
  ]);

  function why(s: (typeof sync)[number]) {
    const bits: string[] = [];
    if (s.lastError) bits.push(s.lastError);
    if (s.conflicts?.length) bits.push(`${s.conflicts.length} conflict${s.conflicts.length > 1 ? "s" : ""}`);
    const p = problemCount(s);
    if (p) bits.push(`${p} problem${p > 1 ? "s" : ""}`);
    if (!bits.length) bits.push(syncStatus(s).label);
    return bits.join(" · ");
  }

  function openSession(kind: "sync" | "forward", id: string) {
    if (kind === "sync") app.selectedSync = id;
    else app.selectedForward = id;
    go(kind);
  }
</script>

<div class="page">
  {#if d === "missing"}
    <div class="hero">
      <div class="heroicon"><Icon name="download" size={28} /></div>
      <div>
        <h2>Mutagen isn't installed yet</h2>
        <p>wifishare syncs folders with Mutagen, a separate command-line tool. Install it here in one click — the app downloads the official release from GitHub, checks it, and keeps it up to date.</p>
        <button class="btn primary big" onclick={() => go("setup")}><Icon name="download" /> Install Mutagen</button>
      </div>
    </div>
  {:else}
    <div class="banner {d}">
      <StatusDot tone={d === "running" ? "ok" : d === "stopped" ? "off" : d === "loading" ? "busy" : "error"} size={11} />
      <div class="btext">
        {#if d === "running"}<b>The Mutagen daemon is running</b><span>Sessions sync in the background, even with this window closed.</span>
        {:else if d === "stopped"}<b>The Mutagen daemon is stopped</b><span>No session syncs or forwards until it runs.</span>
        {:else if d === "versionMismatch"}<b>The daemon is a different Mutagen version</b><span>Restart it so it matches the command line ({app.snap?.daemon.state === "versionMismatch" ? app.snap.daemon.message : ""}).</span>
        {:else if d === "loading"}<b>Reading Mutagen's state…</b><span></span>
        {:else}<b>Mutagen reported an error</b><span>{app.snap?.daemon.state === "error" ? app.snap.daemon.message : ""}</span>{/if}
      </div>
      <div class="bact">
        {#if d === "running"}
          <button class="btn" onclick={() => daemonAction("restart")}><Icon name="reset" size={14} /> Restart</button>
          <button class="btn" onclick={() => daemonAction("stop")}><Icon name="power" size={14} /> Stop</button>
        {:else if d !== "loading"}
          <button class="btn primary" onclick={() => daemonAction(d === "stopped" ? "start" : "restart")}><Icon name="play" size={14} /> {d === "stopped" ? "Start daemon" : "Restart daemon"}</button>
        {/if}
      </div>
    </div>

    <div class="stats">
      <button class="stat" onclick={() => go("sync")}><span class="n">{sync.length}</span><span class="l"><Icon name="sync" size={14} /> Sync sessions</span></button>
      <button class="stat" onclick={() => go("forward")}><span class="n">{fwd.length}</span><span class="l"><Icon name="forward" size={14} /> Forwards</span></button>
      <div class="stat"><span class="n" class:ok={healthy > 0}>{healthy}</span><span class="l"><StatusDot tone="ok" size={8} /> Healthy</span></div>
      <div class="stat"><span class="n" class:warn={conflicts > 0}>{conflicts}</span><span class="l"><Icon name="warn" size={14} /> Conflicts</span></div>
      <div class="stat"><span class="n" class:warn={problems > 0}>{problems}</span><span class="l"><Icon name="error" size={14} /> Problems</span></div>
      <div class="stat"><span class="n">{paused}</span><span class="l"><Icon name="pause" size={14} /> Paused</span></div>
    </div>

    <div class="cols">
      <section class="card">
        <h3>Needs attention</h3>
        {#if attention.length === 0}
          <div class="empty"><Icon name="check" size={18} /> {sync.length + fwd.length ? "Everything is in sync." : "No sessions yet."}</div>
        {:else}
          {#each attention as a}
            <button class="att" onclick={() => openSession(a.kind, a.s.identifier)}>
              <StatusDot tone={a.st.tone} />
              <div class="atext">
                <b>{sessionName(a.s)}</b>
                <span>{a.why}</span>
              </div>
              <Icon name="right" size={14} />
            </button>
          {/each}
        {/if}

        <h3 class="mt">Recently active</h3>
        {#if !sync.length && !fwd.length}
          <div class="empty">Create a session to start syncing.</div>
        {:else}
          {#each sync.slice(0, 6) as s}
            <button class="att" onclick={() => openSession("sync", s.identifier)}>
              <StatusDot tone={syncStatus(s).tone} />
              <div class="atext"><b>{sessionName(s)}</b><span>{endpointWhere(s.alpha)} ⇄ {endpointWhere(s.beta)} · {syncStatus(s).label}</span></div>
              <span class="muted small">{count(s.successfulCycles, "cycle")}</span>
            </button>
          {/each}
        {/if}
      </section>

      <section class="card">
        <h3>Quick actions</h3>
        <div class="qa">
          <button class="qbtn" onclick={() => openCreate("sync")}><Icon name="sync" /> New sync</button>
          <button class="qbtn" onclick={() => openCreate("forward")}><Icon name="forward" /> New forward</button>
          <button class="qbtn" disabled={!sync.length} onclick={() => sessionAction("sync", "flush", "all")}><Icon name="flush" /> Flush all</button>
          <button class="qbtn" disabled={!sync.length} onclick={() => sessionAction("sync", "pause", "all")}><Icon name="pause" /> Pause all</button>
          <button class="qbtn" disabled={!sync.length} onclick={() => sessionAction("sync", "resume", "all")}><Icon name="play" /> Resume all</button>
          <button class="qbtn" onclick={() => (app.palette = true)}><Icon name="command" /> All commands <kbd>{app.env?.os === "macos" ? "⌘" : "Ctrl"} K</kbd></button>
        </div>

        <h3 class="mt">Activity</h3>
        {#each app.activity.slice(0, 6) as e}
          <div class="act">
            <span class="aic" class:bad={e.ok === false}>{#if e.ok === null}<span class="spin"></span>{:else}<Icon name={e.ok ? "check" : "error"} size={13} />{/if}</span>
            <span class="atitle">{e.title}</span>
            <span class="muted small">{time(e.time)}</span>
          </div>
        {:else}
          <div class="empty">Nothing yet.</div>
        {/each}
        {#if app.activity.length}<button class="link" onclick={() => go("activity")}>All activity →</button>{/if}
      </section>
    </div>
    {#if snap}<div class="foot muted small">Updated {ago(snap.time)}</div>{/if}
  {/if}
</div>

<style>
  .page { padding: 20px 24px 30px; display: flex; flex-direction: column; gap: 16px; max-width: 1200px; }
  .hero { display: flex; gap: 20px; padding: 28px; border-radius: 16px; background: linear-gradient(135deg, var(--accent-soft), var(--panel)); border: 1px solid var(--line); }
  .hero h2 { margin: 0 0 6px; }
  .hero p { margin: 0 0 16px; color: var(--text-2); max-width: 560px; line-height: 1.55; }
  .heroicon { width: 56px; height: 56px; border-radius: 14px; background: var(--accent); color: white; display: grid; place-items: center; flex: none; }
  .banner { display: flex; align-items: center; gap: 14px; padding: 14px 16px; border-radius: 12px; border: 1px solid var(--line); background: var(--panel); }
  .banner.versionMismatch, .banner.error { border-color: color-mix(in srgb, var(--err) 40%, var(--line)); }
  .btext { flex: 1; display: flex; flex-direction: column; gap: 2px; }
  .btext span { color: var(--muted); font-size: 12.5px; }
  .bact { display: flex; gap: 8px; }
  .stats { display: grid; grid-template-columns: repeat(6, 1fr); gap: 10px; }
  .stat { background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding: 12px 14px; display: flex; flex-direction: column; gap: 4px; text-align: left; }
  button.stat:hover { border-color: var(--accent); }
  .n { font-size: 26px; font-weight: 700; letter-spacing: -0.02em; }
  .n.ok { color: var(--ok); }
  .n.warn { color: var(--warn); }
  .l { color: var(--muted); font-size: 12.5px; display: flex; gap: 6px; align-items: center; }
  .cols { display: grid; grid-template-columns: 1.4fr 1fr; gap: 14px; }
  .card { background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding: 14px 16px; display: flex; flex-direction: column; gap: 4px; }
  h3 { font-size: 13px; margin: 0 0 6px; font-weight: 650; }
  .mt { margin-top: 14px; }
  .att { display: flex; align-items: center; gap: 10px; padding: 8px; border-radius: 8px; border: 0; background: none; text-align: left; width: 100%; }
  .att:hover { background: var(--hover); }
  .atext { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .atext span { color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .empty { color: var(--muted); display: flex; gap: 8px; align-items: center; padding: 8px; font-size: 13px; }
  .qa { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .qbtn { display: flex; align-items: center; gap: 8px; white-space: nowrap; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--panel-2); font-weight: 550; }
  .qbtn:hover:not(:disabled) { border-color: var(--accent); color: var(--accent); }
  .qbtn kbd { margin-left: auto; }
  .act { display: flex; gap: 8px; align-items: center; padding: 4px 8px; font-size: 13px; }
  .aic { color: var(--ok); display: flex; width: 14px; }
  .aic.bad { color: var(--err); }
  .atitle { flex: 1; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .link { background: none; border: 0; color: var(--accent); padding: 4px 8px; text-align: left; font-weight: 550; }
  .small { font-size: 12px; }
  .foot { text-align: right; }
  .spin { width: 10px; height: 10px; border: 2px solid var(--accent); border-right-color: transparent; border-radius: 50%; animation: spin 0.8s linear infinite; display: inline-block; }
  @keyframes spin { to { transform: rotate(1turn); } }
  @media (max-width: 1050px) { .stats { grid-template-columns: repeat(3, 1fr); } .cols { grid-template-columns: 1fr; } }
</style>
