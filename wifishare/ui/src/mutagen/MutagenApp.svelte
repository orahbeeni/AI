<script lang="ts">
  import Confirm from "./components/Confirm.svelte";
  import CreateSession from "./components/CreateSession.svelte";
  import Icon from "./components/Icon.svelte";
  import JobConsole from "./components/JobConsole.svelte";
  import Palette from "./components/Palette.svelte";
  import StatusDot from "./components/StatusDot.svelte";
  import Toasts from "./components/Toasts.svelte";
  import { api } from "./lib/api";
  import { needsAttention } from "./lib/format";
  import { app, daemonAction, go, init, openCreate, type View } from "./lib/state.svelte";
  import Activity from "./views/Activity.svelte";
  import ConfigView from "./views/ConfigView.svelte";
  import ForwardView from "./views/ForwardView.svelte";
  import Overview from "./views/Overview.svelte";
  import Projects from "./views/Projects.svelte";
  import Setup from "./views/Setup.svelte";
  import SyncView from "./views/SyncView.svelte";

  let ready = $state(false);
  init().then(() => (ready = true));

  const d = $derived(app.snap?.daemon.state ?? "loading");
  const attention = $derived((app.snap?.sync ?? []).filter(needsAttention).length);
  const running = $derived(app.jobs.filter((j) => !j.done).length);
  const mod = $derived(app.env?.os === "macos" ? "⌘" : "Ctrl");

  const nav: [View, string, string][] = [
    ["overview", "Overview", "overview"],
    ["sync", "Sync", "sync"],
    ["forward", "Forwarding", "forward"],
    ["projects", "Projects", "projects"],
    ["config", "Configuration", "config"],
    ["activity", "Activity", "activity"],
    ["setup", "Setup", "setup"],
  ];
  const titles: Record<View, string> = {
    overview: "Overview", sync: "Sync sessions", forward: "Forwarding", projects: "Projects", config: "Global configuration", activity: "Activity & console", setup: "Setup",
  };

  let searchEl: HTMLInputElement | undefined = $state();

  function key(e: KeyboardEvent) {
    const m = e.ctrlKey || e.metaKey;
    const typing = (e.target as HTMLElement)?.closest?.("input, textarea, select");
    if (m && e.key.toLowerCase() === "k") {
      e.preventDefault();
      app.palette = !app.palette;
    } else if (m && e.key.toLowerCase() === "n" && !app.create) {
      e.preventDefault();
      openCreate(e.shiftKey || app.view === "forward" ? "forward" : "sync");
    } else if (m && e.key.toLowerCase() === "r") {
      e.preventDefault();
      api.refresh();
    } else if (e.key === "/" && !typing && (app.view === "sync" || app.view === "forward")) {
      e.preventDefault();
      searchEl?.focus();
    } else if (m && /^[1-7]$/.test(e.key)) {
      e.preventDefault();
      go(nav[+e.key - 1][0]);
    }
  }
</script>

<svelte:window onkeydown={key} />

{#if ready}
  <div class="shell">
    <nav class="side">
      <div class="brand">
        <img src="/icon.png" alt="" width="28" height="28" />
        <div><b>Sync</b><span>manager</span></div>
      </div>
      {#each nav as [v, label, icon], i}
        <button class="nav" class:on={app.view === v} onclick={() => go(v)} title="{label} ({mod}+{i + 1})">
          <Icon name={icon} size={17} />
          <span>{label}</span>
          {#if v === "sync" && attention}<span class="badge warn">{attention}</span>
          {:else if v === "sync" && app.snap?.sync.length}<span class="badge">{app.snap.sync.length}</span>
          {:else if v === "forward" && app.snap?.forward.length}<span class="badge">{app.snap.forward.length}</span>
          {:else if v === "activity" && running}<span class="badge busy">{running}</span>
          {:else if v === "setup" && d === "missing"}<span class="badge warn">!</span>{/if}
        </button>
      {/each}
      <span class="grow"></span>
      <button class="pal" onclick={() => (app.palette = true)}><Icon name="search" size={14} /> Commands <kbd>{mod} K</kbd></button>
      <div class="daemon">
        <StatusDot tone={d === "running" ? "ok" : d === "loading" ? "busy" : d === "stopped" || d === "missing" ? "off" : "error"} />
        <div class="dtext">
          <b>{d === "running" ? "Daemon running" : d === "stopped" ? "Daemon stopped" : d === "missing" ? "Not installed" : d === "loading" ? "Connecting…" : d === "versionMismatch" ? "Restart needed" : "Daemon error"}</b>
          <span>{app.env?.version ? "Mutagen " + app.env.version : app.env?.exe ? "Mutagen" : "Open Setup to install"}</span>
        </div>
        {#if d === "running"}
          <button class="icon-btn" title="Stop daemon" onclick={() => daemonAction("stop")}><Icon name="power" size={15} /></button>
        {:else if d === "stopped" || d === "versionMismatch"}
          <button class="icon-btn" title="Start daemon" onclick={() => daemonAction(d === "stopped" ? "start" : "restart")}><Icon name="play" size={15} /></button>
        {/if}
      </div>
    </nav>

    <main>
      <header class="top">
        <h1>{titles[app.view]}</h1>
        {#if app.view === "sync" || app.view === "forward"}
          <div class="search"><Icon name="search" size={14} /><input bind:this={searchEl} bind:value={app.search} placeholder="Filter by name, path, label…  ( / )" spellcheck="false" />{#if app.search}<button class="icon-btn" onclick={() => (app.search = "")}><Icon name="x" size={13} /></button>{/if}</div>
        {/if}
        <span class="grow"></span>
        {#if d !== "missing"}
          {#if app.view === "forward"}
            <button class="btn primary" onclick={() => openCreate("forward")}><Icon name="plus" size={15} /> New forward</button>
          {:else}
            <button class="btn primary" onclick={() => openCreate("sync")}><Icon name="plus" size={15} /> New sync</button>
          {/if}
        {/if}
      </header>
      <div class="view">
        {#if app.view === "overview"}<Overview />
        {:else if app.view === "sync"}<SyncView />
        {:else if app.view === "forward"}<ForwardView />
        {:else if app.view === "projects"}<Projects />
        {:else if app.view === "config"}<ConfigView />
        {:else if app.view === "activity"}<Activity />
        {:else}<Setup />{/if}
      </div>
    </main>
  </div>

  {#if app.create}{#key app.create}<CreateSession />{/key}{/if}
  <JobConsole />
  <Confirm />
  {#if app.palette}<Palette />{/if}
  <Toasts />
{/if}

<style>
  .shell { display: grid; grid-template-columns: 216px 1fr; height: 100vh; }
  .side { background: var(--side); border-right: 1px solid var(--line); display: flex; flex-direction: column; padding: 14px 10px; gap: 2px; min-height: 0; }
  .brand { display: flex; align-items: center; gap: 10px; padding: 2px 8px 16px; }
  .brand div { display: flex; flex-direction: column; line-height: 1.1; }
  .brand b { font-size: 15px; letter-spacing: -0.01em; }
  .brand span { font-size: 11px; color: var(--muted); letter-spacing: 0.12em; text-transform: uppercase; }
  .nav { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: 8px; border: 0; background: none; color: var(--text-2); font-weight: 550; text-align: left; }
  .nav span:not(.badge) { flex: 1; }
  .nav:hover { background: var(--hover); color: var(--text); }
  .nav.on { background: var(--panel); color: var(--text); box-shadow: var(--shadow); }
  .nav.on :global(.icon) { color: var(--accent); }
  .badge { font-size: 11px; background: var(--chip); color: var(--text-2); border-radius: 9px; padding: 0 7px; font-weight: 650; }
  .badge.warn { background: var(--warn); color: white; }
  .badge.busy { background: var(--busy); color: white; }
  .grow { flex: 1; }
  .pal { display: flex; gap: 8px; align-items: center; border: 1px solid var(--line); background: var(--panel); border-radius: 8px; padding: 7px 10px; color: var(--muted); font-size: 12.5px; margin-bottom: 8px; }
  .pal kbd { margin-left: auto; }
  .daemon { display: flex; align-items: center; gap: 10px; padding: 10px; border-radius: 10px; background: var(--panel); border: 1px solid var(--line); }
  .dtext { flex: 1; display: flex; flex-direction: column; min-width: 0; font-size: 12.5px; }
  .dtext span { color: var(--muted); font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .top { display: flex; align-items: center; gap: 14px; padding: 14px 24px 12px; border-bottom: 1px solid var(--line); }
  h1 { margin: 0; font-size: 19px; font-weight: 700; letter-spacing: -0.015em; white-space: nowrap; }
  .search { display: flex; align-items: center; gap: 6px; border: 1px solid var(--line-2); background: var(--field); border-radius: 8px; padding: 0 6px 0 10px; color: var(--muted); width: min(360px, 40vw); }
  .search input { border: 0 !important; background: none !important; box-shadow: none !important; flex: 1; padding: 6px 2px !important; }
  .view { flex: 1; overflow: auto; min-height: 0; }
</style>
