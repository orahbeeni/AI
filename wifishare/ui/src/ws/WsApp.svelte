<script lang="ts">
  import Confirm from "../mutagen/components/Confirm.svelte";
  import CreateSession from "../mutagen/components/CreateSession.svelte";
  import Icon from "../mutagen/components/Icon.svelte";
  import JobConsole from "../mutagen/components/JobConsole.svelte";
  import StatusDot from "../mutagen/components/StatusDot.svelte";
  import Toasts from "../mutagen/components/Toasts.svelte";
  import { needsAttention } from "../mutagen/lib/format";
  import { app, init as initMutagen } from "../mutagen/lib/state.svelte";
  import { ws } from "./api";
  import PairDialog from "./components/PairDialog.svelte";
  import { act, headline, initWs, st, type Page } from "./state.svelte";
  import Files from "./views/Files.svelte";
  import Log from "./views/Log.svelte";
  import Overview from "./views/Overview.svelte";
  import Screens from "./views/Screens.svelte";
  import Settings from "./views/Settings.svelte";
  import SyncPage from "./views/SyncPage.svelte";

  let ready = $state(false);
  Promise.all([initWs(), initMutagen()]).then(() => (ready = true));

  const mod = $derived(st.info?.os === "macos" ? "⌘" : "Ctrl");
  const head = $derived(headline(st.status, st.config));
  const server = $derived(st.config?.mode === "server");
  const syncAttention = $derived((app.snap?.sync ?? []).filter(needsAttention).length);
  const copying = $derived((st.status?.jobs ?? []).filter((j) => j.state === "running" || j.state === "waiting").length);

  const nav = $derived(
    (
      [
        ["overview", "Overview", "overview"],
        ["screens", "Screens", "screens"],
        ["files", "Files", "folder"],
        ["sync", "Sync", "sync"],
        ["settings", "Settings", "gear"],
        ["log", "Log", "activity"],
      ] as [Page, string, string][]
    ).filter(([p]) => p !== "screens" || server),
  );
  const titles: Record<Page, string> = {
    overview: "Overview", screens: "Screens", files: "Files", sync: "Synced folders", settings: "Settings", log: "Log",
  };

  $effect(() => {
    if (st.page === "screens" && !server) st.page = "overview";
  });

  function key(e: KeyboardEvent) {
    const m = e.ctrlKey || e.metaKey;
    if (m && /^[1-6]$/.test(e.key) && nav[+e.key - 1]) {
      e.preventDefault();
      st.page = nav[+e.key - 1][0];
    }
  }
</script>

<svelte:window onkeydown={key} />

{#if ready}
  <div class="shell">
    <nav class="side">
      <div class="brand">
        <img src="/icon.png" alt="" width="30" height="30" />
        <div><b>wifishare</b><span>{st.config?.name ?? ""}</span></div>
      </div>
      {#each nav as [p, label, icon], i}
        <button class="nav" class:on={st.page === p} onclick={() => (st.page = p)} title="{label} ({mod}+{i + 1})">
          <Icon name={icon} size={17} />
          <span>{label}</span>
          {#if p === "overview" && (st.status?.warnings.length || st.status?.error)}<span class="badge warn">!</span>
          {:else if p === "files" && copying}<span class="badge busy">{copying}</span>
          {:else if p === "sync" && syncAttention}<span class="badge warn">{syncAttention}</span>
          {:else if p === "sync" && app.snap?.sync.length}<span class="badge">{app.snap.sync.length}</span>{/if}
        </button>
      {/each}
      <span class="grow"></span>
      <div class="status">
        <StatusDot tone={head.tone} />
        <div class="stext">
          <b>{head.text}</b>
          <span>{server ? "Sharing this computer" : st.config?.mode === "client" ? "Being controlled" : "Not set up yet"}</span>
        </div>
        {#if st.status?.running}
          <button class="icon-btn" title="Stop sharing" onclick={() => act(ws.stop)}><Icon name="power" size={15} /></button>
        {:else if st.config?.mode}
          <button class="icon-btn go" title="Start sharing" onclick={() => act(ws.start)}><Icon name="play" size={15} /></button>
        {/if}
      </div>
    </nav>

    <main>
      <header class="top">
        <h1>{titles[st.page]}</h1>
        <span class="grow"></span>
        {#if st.page === "sync"}
          <button class="btn" onclick={() => ws.openManager()}><Icon name="external" size={14} /> Sync manager</button>
        {/if}
      </header>
      <div class="view">
        {#if st.page === "overview"}<Overview />
        {:else if st.page === "screens"}<Screens />
        {:else if st.page === "files"}<Files />
        {:else if st.page === "sync"}<SyncPage />
        {:else if st.page === "settings"}<Settings />
        {:else}<Log />{/if}
      </div>
    </main>
  </div>

  {#if app.create}{#key app.create}<CreateSession />{/key}{/if}
  <PairDialog />
  <JobConsole />
  <Confirm />
  <Toasts />
{/if}

<style>
  .shell { display: grid; grid-template-columns: 216px 1fr; height: 100vh; }
  .side { background: var(--side); border-right: 1px solid var(--line); display: flex; flex-direction: column; padding: 14px 10px; gap: 2px; min-height: 0; }
  .brand { display: flex; align-items: center; gap: 10px; padding: 2px 8px 16px; }
  .brand div { display: flex; flex-direction: column; line-height: 1.15; min-width: 0; }
  .brand b { font-size: 15px; letter-spacing: -0.01em; }
  .brand span { font-size: 11.5px; color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .nav { display: flex; align-items: center; gap: 10px; padding: 8px 10px; border-radius: 8px; border: 0; background: none; color: var(--text-2); font-weight: 550; text-align: left; }
  .nav span:not(.badge) { flex: 1; }
  .nav:hover { background: var(--hover); color: var(--text); }
  .nav.on { background: var(--panel); color: var(--text); box-shadow: var(--shadow); }
  .nav.on :global(.icon) { color: var(--accent); }
  .badge { font-size: 11px; background: var(--chip); color: var(--text-2); border-radius: 9px; padding: 0 7px; font-weight: 650; }
  .badge.warn { background: var(--warn); color: white; }
  .badge.busy { background: var(--busy); color: white; }
  .grow { flex: 1; }
  .status { display: flex; align-items: center; gap: 10px; padding: 10px; border-radius: 10px; background: var(--panel); border: 1px solid var(--line); }
  .stext { flex: 1; display: flex; flex-direction: column; min-width: 0; font-size: 12.5px; }
  .stext b { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stext span { color: var(--muted); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .go { color: var(--accent); }
  main { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .top { display: flex; align-items: center; gap: 14px; padding: 14px 24px 12px; border-bottom: 1px solid var(--line); min-height: 59px; }
  h1 { margin: 0; font-size: 19px; font-weight: 700; letter-spacing: -0.015em; white-space: nowrap; }
  .view { flex: 1; overflow: auto; min-height: 0; }
</style>
