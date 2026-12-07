<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { onDestroy } from "svelte";
  import Icon from "../components/Icon.svelte";
  import StatusDot from "../components/StatusDot.svelte";
  import { api } from "../lib/api";
  import { bytes } from "../lib/format";
  import { app, confirm, daemonAction, errText, refreshEnv, saveSettings, toast } from "../lib/state.svelte";
  import type { AutostartStatus, Found, InstallProgress, PathStatus, Release } from "../lib/types";

  let found = $state<Found[]>([]);
  let releases = $state<Release[] | null>(null);
  let relError = $state<string | null>(null);
  let showPre = $state(false);
  let chosen = $state("");
  let progress = $state<InstallProgress | null>(null);
  let installing = $state(false);
  let pathSt = $state<PathStatus | null>(null);
  let daemonAuto = $state<AutostartStatus | null>(null);
  let guiAuto = $state(false);
  let busy = $state<string | null>(null);

  const current = $derived(found.find((f) => f.path === app.env?.exe) ?? null);
  const managedExe = $derived(found.find((f) => f.source === "managed") ?? null);
  const visibleReleases = $derived((releases ?? []).filter((r) => r.asset && (showPre || !r.prerelease)));
  const latest = $derived((releases ?? []).find((r) => !r.prerelease && r.asset) ?? null);
  const updateAvailable = $derived(!!(latest && current?.version && cmp(latest.version, current.version) > 0));
  const d = $derived(app.snap?.daemon.state ?? "loading");

  function cmp(a: string, b: string) {
    const pa = a.split(/[.-]/).map((x) => parseInt(x) || 0);
    const pb = b.split(/[.-]/).map((x) => parseInt(x) || 0);
    for (let i = 0; i < 3; i++) if ((pa[i] ?? 0) !== (pb[i] ?? 0)) return (pa[i] ?? 0) - (pb[i] ?? 0);
    return 0;
  }

  async function loadLocal() {
    [found, pathSt, daemonAuto, guiAuto] = await Promise.all([
      api.locateAll(),
      api.pathStatus().catch(() => null),
      api.daemonAutostart().catch(() => null),
      api.guiAutostart().catch(() => false),
    ]);
  }

  async function loadReleases() {
    relError = null;
    try {
      releases = await api.releases();
      if (!chosen && latest) chosen = latest.tag;
    } catch (e) {
      relError = errText(e);
    }
  }

  loadLocal();
  loadReleases();

  const unlisten = listen<InstallProgress>("install-progress", (e) => (progress = e.payload));
  onDestroy(() => unlisten.then((f) => f()));

  async function install() {
    const r = (releases ?? []).find((x) => x.tag === chosen);
    if (!r) return;
    if (d === "running" && (app.snap?.sync.length || app.snap?.forward.length)) {
      const ok = await confirm({
        title: `Install Mutagen ${r.version}?`,
        body: "The daemon is stopped while the new version is put in place and started again afterwards. Sessions pause for a few seconds and carry on.",
        confirm: "Install",
      });
      if (!ok) return;
    }
    installing = true;
    progress = { phase: "download", done: 0, total: r.asset?.size ?? 0 };
    try {
      const exe = await api.installRelease(r);
      toast(`Mutagen ${r.version} installed`, "ok");
      if (app.settings?.mutagenPath && app.settings.mutagenPath !== exe) {
        toast("You have a different Mutagen pinned in settings; choose “Use” on the new one to switch.", "info");
      }
      await refreshEnv();
      await loadLocal();
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      installing = false;
      progress = null;
    }
  }

  async function uninstall() {
    const ok = await confirm({
      title: "Remove the Mutagen this app installed?",
      body: `Deletes ${app.env?.managedDir}. Its daemon is stopped; sessions stay saved and come back when a Mutagen daemon runs again.`,
      confirm: "Remove",
      danger: true,
    });
    if (!ok) return;
    try {
      await api.uninstallManaged();
      toast("Removed", "ok");
      await refreshEnv();
      await loadLocal();
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  async function use(path: string | null) {
    await saveSettings({ mutagenPath: path });
    await api.refresh();
    await refreshEnv();
    await loadLocal();
  }

  async function chooseBinary() {
    const p = await open({ multiple: false, title: "Choose the mutagen program" });
    if (typeof p === "string") await use(p);
  }

  async function togglePath() {
    busy = "path";
    try {
      pathSt = await api.pathSet(!pathSt?.installed);
      toast(pathSt.installed ? "Added. Open a new terminal to use “mutagen”." : "Removed from the PATH", "ok");
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      busy = null;
    }
  }

  async function toggleDaemonAuto() {
    busy = "dauto";
    try {
      daemonAuto = await api.setDaemonAutostart(!daemonAuto?.enabled);
      toast(daemonAuto.enabled ? "The daemon now starts when you log in" : "The daemon no longer starts at login", "ok");
    } catch (e) {
      toast(errText(e), "error");
    } finally {
      busy = null;
    }
  }

  async function toggleGuiAuto() {
    try {
      guiAuto = await api.setGuiAutostart(!guiAuto);
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  async function chooseDataDir() {
    const p = await open({ directory: true, title: "Choose a Mutagen data folder" });
    if (typeof p === "string") {
      const ok = await confirm({
        title: "Use a separate Mutagen data folder?",
        body: "Mutagen keeps its daemon, sessions and caches in its data folder. A different folder means a separate daemon with its own sessions; the ones in ~/.mutagen keep running but won't show here. Mainly useful for testing.",
        confirm: "Use this folder",
      });
      if (ok) {
        await saveSettings({ dataDir: p });
        await refreshEnv();
      }
    }
  }

  const sourceText: Record<Found["source"], string> = { managed: "Installed by this app", custom: "Chosen by you", path: "On your PATH", common: "Found in a usual folder" };
  const phaseText: Record<InstallProgress["phase"], string> = { download: "Downloading", verify: "Checking the download", extract: "Unpacking", swap: "Putting it in place", done: "Done" };
  const pathHelp = $derived(
    app.env?.os === "windows"
      ? "Adds the app's Mutagen folder to your user PATH, so “mutagen” works in new terminals."
      : `Puts a small “mutagen” launcher in ${pathSt?.location ?? "~/.local/bin"}, so the same Mutagen works in your terminal.`,
  );
  const autoMethod: Record<string, string> = {
    systemd: "a systemd user service", xdg: "a desktop autostart entry", launchd: "a launchd agent (mutagen daemon register)", registry: "the Windows Run key (mutagen daemon register)", none: "—",
  };
</script>

<div class="page">
  <!-- Mutagen itself -->
  <section class="card">
    <h3><Icon name="terminal" size={15} /> Mutagen</h3>
    {#if current}
      <div class="cur">
        <div class="big">{current.version ?? "unknown version"}</div>
        <div class="curinfo">
          <span class="mono">{current.path}</span>
          <span class="muted small">{sourceText[current.source]}</span>
        </div>
        {#if updateAvailable}<span class="upd">Update available: {latest?.version}</span>{/if}
      </div>
      {#if !current.agentBundle}
        <div class="warnbox"><Icon name="warn" size={14} /> <div><b>No agent bundle next to this binary</b> (mutagen-agents.tar.gz). Local sessions work, but SSH and Docker endpoints won't. Install a release here to get a complete copy.</div></div>
      {/if}
    {:else if app.snap?.daemon.state === "missing"}
      <p class="muted">Mutagen isn't installed. Pick a version below and install it.</p>
    {/if}

    {#if found.length > 1 || app.settings?.mutagenPath}
      <h4>Found on this computer</h4>
      <div class="found">
        {#each found as f}
          <div class="frow" class:on={f.path === app.env?.exe}>
            <span class="ver">{f.version ?? "?"}</span>
            <span class="mono fp">{f.path}</span>
            <span class="muted small">{sourceText[f.source]}{f.agentBundle ? "" : " · no agents"}</span>
            {#if f.path === app.env?.exe}<span class="inuse">In use</span>{:else}<button class="btn small" onclick={() => use(f.path)}>Use</button>{/if}
          </div>
        {/each}
      </div>
    {/if}
    <div class="row">
      <button class="btn small ghost" onclick={chooseBinary}><Icon name="folder" size={13} /> Choose a binary…</button>
      {#if app.settings?.mutagenPath}<button class="btn small ghost" onclick={() => use(null)}>Pick automatically</button>{/if}
      <button class="btn small ghost" onclick={loadLocal}><Icon name="reset" size={13} /> Search again</button>
    </div>
  </section>

  <!-- install / update -->
  <section class="card">
    <h3><Icon name="download" size={15} /> Install or update</h3>
    <p class="muted small">Downloads the official release for {app.env?.platform ?? "this computer"} from github.com/mutagen-io/mutagen, checks it against the release's SHA256SUMS, and installs it in <span class="mono">{app.env?.managedDir}</span> — no admin rights needed.</p>
    {#if relError}
      <div class="warnbox"><Icon name="error" size={14} /> <div>{relError} <button class="link" onclick={loadReleases}>Try again</button></div></div>
    {:else if !releases}
      <div class="muted small"><span class="spin"></span> Asking GitHub for releases…</div>
    {:else}
      <div class="row">
        <select bind:value={chosen} disabled={installing} style="width:auto;min-width:260px">
          {#each visibleReleases as r}
            <option value={r.tag}>{r.version}{r.prerelease ? " (pre-release)" : ""}{r === latest ? " — latest" : ""}{current?.version === r.version ? " — installed" : ""} · {new Date(r.published).toLocaleDateString()}</option>
          {/each}
        </select>
        <label class="check small"><input type="checkbox" bind:checked={showPre} /> Show pre-releases</label>
        <span class="grow"></span>
        <button class="btn small ghost" onclick={() => { const r = releases?.find((x) => x.tag === chosen); if (r) api.openUrl(r.pageUrl); }}><Icon name="external" size={13} /> Release notes</button>
        <button class="btn primary" disabled={installing || !chosen} onclick={install}>
          <Icon name="download" size={14} /> {managedExe ? (managedExe.version === chosen.replace(/^v/, "") ? "Reinstall" : "Install " + chosen.replace(/^v/, "")) : "Install"}
        </button>
      </div>
      {#if progress}
        <div class="prog">
          <div class="bar"><span style="width:{progress.phase === 'download' && progress.total ? Math.round((progress.done / progress.total) * 100) : progress.phase === 'download' ? 0 : 100}%" class:indet={progress.phase !== "download"}></span></div>
          <span class="small">{phaseText[progress.phase]}{progress.phase === "download" ? ` — ${bytes(progress.done)} of ${bytes(progress.total)}` : "…"}</span>
        </div>
      {/if}
    {/if}
    {#if managedExe && !installing}
      <div class="row"><button class="btn small ghost danger" onclick={uninstall}><Icon name="trash" size={13} /> Remove the app's copy ({managedExe.version})</button></div>
    {/if}
  </section>

  <!-- PATH -->
  {#if current}
    <section class="card">
      <h3><Icon name="terminal" size={15} /> Command line</h3>
      <div class="setting">
        <div>
          <b>Use this Mutagen in terminals</b>
          <p class="muted small">{pathHelp} Your terminal and this app then talk to the same daemon version.</p>
          {#if pathSt?.foreign}<p class="err small">Something else already exists at {pathSt.location}; remove it first.</p>{/if}
          {#if pathSt?.installed && !pathSt.onPath}<p class="warn small">{pathSt.location.replace(/[\\/][^\\/]*$/, "")} isn't on your login PATH yet; add it in your shell profile.</p>{/if}
        </div>
        <button class="switch" class:on={pathSt?.installed} disabled={busy === "path" || pathSt?.foreign} onclick={togglePath} aria-label="Toggle"><span></span></button>
      </div>
    </section>
  {/if}

  <!-- daemon -->
  <section class="card">
    <h3><Icon name="power" size={15} /> Daemon</h3>
    <div class="drow">
      <StatusDot tone={d === "running" ? "ok" : d === "stopped" || d === "missing" ? "off" : "error"} />
      <b>{d === "running" ? "Running" : d === "stopped" ? "Stopped" : d === "missing" ? "Not installed" : d === "versionMismatch" ? "Version mismatch" : d === "loading" ? "…" : "Error"}</b>
      <span class="grow"></span>
      <button class="btn small" disabled={d === "missing"} onclick={() => daemonAction("start")}><Icon name="play" size={13} /> Start</button>
      <button class="btn small" disabled={d === "missing"} onclick={() => daemonAction("restart")}><Icon name="reset" size={13} /> Restart</button>
      <button class="btn small" disabled={d === "missing"} onclick={() => daemonAction("stop")}><Icon name="power" size={13} /> Stop</button>
    </div>
    {#if daemonAuto}
      <div class="setting">
        <div>
          <b>Start the daemon when I log in</b>
          <p class="muted small">So sessions keep syncing after a restart even if this app isn't open. Uses {autoMethod[daemonAuto.method]}{daemonAuto.enabled ? ` (${daemonAuto.location})` : ""}.</p>
        </div>
        <button class="switch" class:on={daemonAuto.enabled} disabled={busy === "dauto" || d === "missing"} onclick={toggleDaemonAuto} aria-label="Toggle"><span></span></button>
      </div>
    {/if}
    <div class="setting">
      <div>
        <b>Data folder</b>
        <p class="muted small"><span class="mono">{app.env?.dataFolder ?? "~/.mutagen"}</span>{app.settings?.dataDir ? " (custom: a separate daemon and sessions)" : ""}</p>
      </div>
      <div class="row">
        {#if app.env?.dataFolder}<button class="btn small ghost" onclick={() => api.openPath(app.env!.dataFolder!)}><Icon name="folder" size={13} /></button>{/if}
        {#if app.settings?.dataDir}<button class="btn small" onclick={async () => { await saveSettings({ dataDir: null }); await refreshEnv(); }}>Use default</button>{/if}
        <button class="btn small ghost" onclick={chooseDataDir}>Change…</button>
      </div>
    </div>
  </section>

  <!-- the app -->
  {#if app.settings}
    <section class="card">
      <h3><Icon name="setup" size={15} /> This app</h3>
      <div class="setting">
        <div><b>Open Mutagen GUI when I log in</b><p class="muted small">Starts quietly in the tray, so you see notifications and status.</p></div>
        <button class="switch" class:on={guiAuto} onclick={toggleGuiAuto} aria-label="Toggle"><span></span></button>
      </div>
      <div class="setting">
        <div><b>Keep running in the tray when the window closes</b><p class="muted small">Quit from the tray menu. Sessions run in the daemon either way.</p></div>
        <button class="switch" class:on={app.settings.closeToTray} onclick={() => saveSettings({ closeToTray: !app.settings!.closeToTray })} aria-label="Toggle"><span></span></button>
      </div>
      <div class="setting">
        <div><b>Notifications</b><p class="muted small">Tell me about new conflicts, problems, errors and halted sessions.</p></div>
        <button class="switch" class:on={app.settings.notify} onclick={() => saveSettings({ notify: !app.settings!.notify })} aria-label="Toggle"><span></span></button>
      </div>
      <div class="setting">
        <div><b>Refresh every</b></div>
        <select value={app.settings.pollMs} onchange={(e) => saveSettings({ pollMs: +e.currentTarget.value })} style="width:auto">
          <option value={1000}>1 second</option><option value={1500}>1.5 seconds</option><option value={3000}>3 seconds</option><option value={5000}>5 seconds</option><option value={10000}>10 seconds</option>
        </select>
      </div>
      <div class="setting">
        <div><b>Appearance</b></div>
        <select value={app.settings.theme} onchange={(e) => saveSettings({ theme: e.currentTarget.value as "system" })} style="width:auto">
          <option value="system">Follow the system</option><option value="light">Light</option><option value="dark">Dark</option>
        </select>
      </div>
      {#if app.settings.templates.length}
        <h4>Session templates</h4>
        {#each app.settings.templates as t}
          <div class="frow">
            <Icon name={t.spec.kind === "sync" ? "sync" : "forward"} size={13} />
            <span class="fp">{t.name}</span>
            <span class="muted small mono">{t.spec.first} ⇄ {t.spec.second}</span>
            <button class="btn small ghost" onclick={() => saveSettings({ templates: app.settings!.templates.filter((x) => x !== t) })}><Icon name="trash" size={13} /></button>
          </div>
        {/each}
      {/if}
    </section>
  {/if}

  <p class="about muted small">
    Mutagen GUI {app.env?.appVersion} · {app.env?.os} {app.env?.arch} · An unofficial front end for
    <button class="link" onclick={() => api.openUrl("https://mutagen.io")}>Mutagen</button>, which is developed by its own authors and licensed separately.
    <button class="link" onclick={() => api.openUrl("https://mutagen.io/documentation/introduction")}>Mutagen documentation</button>
  </p>
</div>

<style>
  .page { padding: 18px 24px 30px; display: flex; flex-direction: column; gap: 14px; max-width: 900px; }
  .card { background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; }
  h3 { margin: 0; font-size: 14px; display: flex; gap: 8px; align-items: center; }
  h4 { margin: 6px 0 0; font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); }
  p { margin: 0; line-height: 1.5; }
  .cur { display: flex; align-items: center; gap: 14px; }
  .big { font-size: 26px; font-weight: 700; letter-spacing: -0.02em; }
  .curinfo { display: flex; flex-direction: column; flex: 1; min-width: 0; font-size: 12.5px; }
  .curinfo .mono { word-break: break-all; }
  .upd { background: var(--accent-soft); color: var(--accent); padding: 3px 10px; border-radius: 10px; font-size: 12px; font-weight: 650; }
  .warnbox { display: flex; gap: 8px; background: color-mix(in srgb, var(--warn) 12%, transparent); color: var(--text); border-radius: 8px; padding: 9px 11px; font-size: 12.5px; line-height: 1.45; }
  .warnbox :global(.icon) { color: var(--warn); margin-top: 2px; }
  .found { display: flex; flex-direction: column; border: 1px solid var(--line); border-radius: 10px; overflow: hidden; }
  .frow { display: flex; align-items: center; gap: 10px; padding: 7px 10px; font-size: 12.5px; }
  .frow + .frow { border-top: 1px solid var(--line); }
  .frow.on { background: var(--accent-soft); }
  .ver { font-weight: 650; min-width: 54px; }
  .fp { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .inuse { font-size: 11.5px; color: var(--accent); font-weight: 650; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .grow { flex: 1; }
  .check { display: flex; gap: 6px; align-items: center; }
  .prog { display: flex; flex-direction: column; gap: 5px; }
  .bar { height: 8px; border-radius: 4px; background: var(--chip); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.3s; }
  .bar span.indet { animation: pulse 1.2s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.45; } }
  .setting { display: flex; justify-content: space-between; align-items: center; gap: 20px; padding-top: 8px; border-top: 1px solid var(--line); }
  .setting > div:first-child { display: flex; flex-direction: column; gap: 2px; }
  .drow { display: flex; gap: 8px; align-items: center; }
  .switch { width: 38px; height: 22px; border-radius: 11px; background: var(--line-2); border: 0; padding: 0; position: relative; flex: none; transition: background 0.15s; }
  .switch span { position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 50%; background: white; transition: transform 0.15s; box-shadow: 0 1px 2px rgb(0 0 0 / 0.25); }
  .switch.on { background: var(--accent); }
  .switch.on span { transform: translateX(16px); }
  .link { background: none; border: 0; color: var(--accent); padding: 0; font-size: inherit; }
  .err { color: var(--err); }
  .warn { color: var(--warn); }
  .small { font-size: 12px; }
  .about { line-height: 1.6; }
  .spin { width: 10px; height: 10px; border: 2px solid var(--accent); border-right-color: transparent; border-radius: 50%; animation: spin 0.8s linear infinite; display: inline-block; vertical-align: middle; }
  @keyframes spin { to { transform: rotate(1turn); } }
</style>
