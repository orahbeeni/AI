<script lang="ts">
  // Synced folders (Mutagen sync sessions) inside the main window. Everything else Mutagen can
  // do (forwarding, projects, configuration, console, setup) is in the Sync manager window.
  import { listen } from "@tauri-apps/api/event";
  import { onDestroy } from "svelte";
  import Icon from "../../mutagen/components/Icon.svelte";
  import StatusDot from "../../mutagen/components/StatusDot.svelte";
  import { api } from "../../mutagen/lib/api";
  import { bytes } from "../../mutagen/lib/format";
  import { app, daemonAction, errText, openCreate, refreshEnv, toast } from "../../mutagen/lib/state.svelte";
  import type { Found, InstallProgress } from "../../mutagen/lib/types";
  import SyncView from "../../mutagen/views/SyncView.svelte";
  import { ws } from "../api";

  const d = $derived(app.snap?.daemon.state ?? "loading");
  let current = $state<Found | null>(null);
  let installing = $state(false);
  let progress = $state<InstallProgress | null>(null);
  let searchEl: HTMLInputElement | undefined = $state();

  async function look() {
    const all = await api.locateAll().catch(() => [] as Found[]);
    current = all.find((f) => f.path === app.env?.exe) ?? all[0] ?? null;
  }
  $effect(() => {
    void app.env?.exe;
    look();
  });

  const unlisten = listen<InstallProgress>("install-progress", (e) => (progress = e.payload));
  onDestroy(() => unlisten.then((f) => f()));

  /** Installs the newest stable Mutagen into the app's own folder. */
  async function install() {
    installing = true;
    progress = null;
    try {
      const rel = (await api.releases()).find((r) => !r.prerelease && r.asset);
      if (!rel) throw new Error("No Mutagen release for this computer was found on GitHub.");
      await api.installRelease(rel);
      await api.refresh();
      await refreshEnv();
      await look();
      toast(`Mutagen ${rel.version} is installed and running`, "ok");
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      installing = false;
    }
  }

  const phase: Record<string, string> = { download: "Downloading", verify: "Checking", extract: "Unpacking", swap: "Installing", done: "Done" };

  function key(e: KeyboardEvent) {
    const typing = (e.target as HTMLElement)?.closest?.("input, textarea, select");
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n" && !app.create && d === "running") {
      e.preventDefault();
      openCreate("sync");
    } else if (e.key === "/" && !typing) {
      e.preventDefault();
      searchEl?.focus();
    }
  }
</script>

<svelte:window onkeydown={key} />

<div class="sync">
  {#if d === "missing" || installing}
    <div class="w-page">
      <div class="hero">
        <div class="heroicon"><Icon name="sync" size={28} /></div>
        <div class="w-grow">
          <h2>Keep folders in sync between your computers</h2>
          <p>Pick a folder here and one on another computer, and they stay the same: change a file on either side and the other follows within a second. It runs on <b>Mutagen</b>, a free sync tool that wifishare installs and manages for you.</p>
          {#if installing}
            <div class="prog">
              <span class="w-spin"></span>
              <span>{progress ? phase[progress.phase] : "Finding the latest release"}{progress?.phase === "download" && progress.total ? ` · ${bytes(progress.done)} of ${bytes(progress.total)}` : "…"}</span>
            </div>
            {#if progress?.phase === "download" && progress.total}<div class="w-bar"><span style="width:{(100 * progress.done) / progress.total}%"></span></div>{/if}
          {:else}
            <div class="w-row">
              <button class="btn primary big" onclick={install}><Icon name="download" /> Install Mutagen</button>
              <button class="btn ghost" onclick={() => ws.openManager("setup")}>Other versions…</button>
            </div>
          {/if}
        </div>
      </div>
    </div>
  {:else}
    <div class="head">
      {#if d !== "running"}
        <div class="w-banner {d === 'stopped' || d === 'loading' ? 'warn' : 'err'}">
          <Icon name={d === "stopped" ? "power" : "warn"} />
          <div class="w-grow">
            {#if d === "stopped"}<b>The sync service is stopped</b>Folders don't sync until it runs.
            {:else if d === "loading"}<b>Reading the sync state…</b>
            {:else if d === "versionMismatch"}<b>The sync service is a different Mutagen version</b>Restart it so it matches.
            {:else}<b>Mutagen reported an error</b>{app.snap?.daemon.state === "error" ? app.snap.daemon.message : ""}{/if}
          </div>
          {#if d === "stopped"}<button class="btn primary" onclick={() => daemonAction("start")}><Icon name="play" size={14} /> Start</button>
          {:else if d !== "loading"}<button class="btn" onclick={() => daemonAction("restart")}><Icon name="reset" size={14} /> Restart</button>{/if}
        </div>
      {/if}
      {#if current && !current.agentBundle}
        <div class="w-banner warn">
          <Icon name="warn" />
          <div class="w-grow"><b>This Mutagen can only sync folders on this computer</b>It was installed without the helper files Mutagen copies to other computers, so syncing over SSH or with Docker fails. Install wifishare's own copy to fix that.</div>
          <button class="btn primary" onclick={install}><Icon name="download" size={14} /> Install</button>
        </div>
      {/if}
      <div class="tools">
        <div class="search"><Icon name="search" size={14} /><input bind:this={searchEl} bind:value={app.search} placeholder="Filter by name, path, label…  ( / )" spellcheck="false" />{#if app.search}<button class="icon-btn" onclick={() => (app.search = "")}><Icon name="x" size={13} /></button>{/if}</div>
        <span class="w-grow"></span>
        <span class="daemon"><StatusDot tone={d === "running" ? "ok" : d === "loading" ? "busy" : "off"} /> {app.env?.version ? `Mutagen ${app.env.version}` : "Mutagen"}</span>
        <button class="btn primary" disabled={d !== "running"} onclick={() => openCreate("sync")}><Icon name="plus" size={15} /> New synced folder</button>
      </div>
    </div>
    <div class="list"><SyncView /></div>
  {/if}
</div>

<style>
  .sync { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .head { padding: 14px 20px 0; display: flex; flex-direction: column; gap: 10px; }
  .tools { display: flex; align-items: center; gap: 12px; }
  .search { display: flex; align-items: center; gap: 6px; border: 1px solid var(--line-2); background: var(--field); border-radius: 8px; padding: 0 6px 0 10px; color: var(--muted); width: min(340px, 40vw); }
  .search input { border: 0 !important; background: none !important; box-shadow: none !important; flex: 1; padding: 6px 2px !important; }
  .daemon { display: flex; align-items: center; gap: 7px; color: var(--muted); font-size: 12.5px; white-space: nowrap; }
  .list { flex: 1; min-height: 0; }
  .list :global(.list) { padding-top: 10px; }
  .hero { display: flex; gap: 20px; padding: 28px; border-radius: 16px; background: linear-gradient(135deg, var(--accent-soft), var(--panel)); border: 1px solid var(--line); }
  .hero h2 { margin: 0 0 6px; font-size: 18px; }
  .hero p { margin: 0 0 16px; color: var(--text-2); max-width: 620px; line-height: 1.55; }
  .heroicon { width: 56px; height: 56px; border-radius: 14px; background: var(--accent); color: white; display: grid; place-items: center; flex: none; }
  .prog { display: flex; align-items: center; gap: 10px; margin-bottom: 8px; color: var(--text-2); }
</style>
