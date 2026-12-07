<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Icon from "../components/Icon.svelte";
  import StatusDot from "../components/StatusDot.svelte";
  import YamlEditor from "../components/YamlEditor.svelte";
  import { api } from "../lib/api";
  import { basename, dirname, sessionName, syncStatus, forwardStatus } from "../lib/format";
  import { app, confirm, errText, go, runJob, toast } from "../lib/state.svelte";
  import type { ProjectInfo } from "../lib/types";

  let list = $state<ProjectInfo[]>([]);
  let editing = $state<string | null>(null);
  let text = $state("");
  let original = $state("");

  async function load() {
    try {
      list = await api.projects();
    } catch (e) {
      toast(errText(e), "error");
    }
  }
  // the lock file appears and disappears as projects start and stop
  $effect(() => {
    app.snap?.time;
    load();
  });

  async function addExisting() {
    const p = await open({ multiple: false, title: "Choose a Mutagen project file", filters: [{ name: "Mutagen project", extensions: ["yml", "yaml"] }] });
    if (typeof p === "string") {
      list = await api.projectAdd(p, false).catch((e) => (toast(errText(e), "error"), list));
    }
  }

  async function createNew() {
    const p = await save({ title: "New Mutagen project file", defaultPath: "mutagen.yml", filters: [{ name: "Mutagen project", extensions: ["yml"] }] });
    if (typeof p === "string") {
      list = await api.projectAdd(p, true).catch((e) => (toast(errText(e), "error"), list));
      edit(p);
    }
  }

  async function edit(path: string) {
    try {
      text = original = await api.readText(path);
      editing = path;
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  async function saveFile() {
    if (!editing) return;
    try {
      await api.writeText(editing, text);
      original = text;
      toast("Saved", "ok");
      load();
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  async function remove(p: ProjectInfo) {
    const ok = await confirm({ title: `Remove ${basename(dirname(p.path))} from the list?`, body: "The file itself stays where it is, and running sessions keep running.", confirm: "Remove" });
    if (ok) list = await api.projectRemove(p.path);
    if (editing === p.path) editing = null;
  }

  function sessionsOf(p: ProjectInfo) {
    if (!p.identifier) return { sync: [], forward: [] };
    const has = (s: { labels?: Record<string, string> }) => s.labels?.["io.mutagen.project"] === p.identifier;
    return { sync: (app.snap?.sync ?? []).filter(has), forward: (app.snap?.forward ?? []).filter(has) };
  }

  async function act(p: ProjectInfo, verb: string, extra: string[] = []) {
    if (verb === "terminate") {
      const ok = await confirm({ title: "Terminate this project's sessions?", body: "All of its sessions are terminated and the project is marked stopped (its lock file is removed). Your files stay put.", confirm: "Terminate", danger: true });
      if (!ok) return;
    }
    const args = ["project", verb, ...extra, "-f", p.path];
    await runJob(args, `Project ${basename(dirname(p.path))}: ${verb}${extra.length ? " " + extra.join(" ") : ""}`, { cwd: dirname(p.path), show: verb === "run" });
    load();
  }
</script>

<div class="page">
  <div class="intro">
    <p>A <b>project file</b> (<span class="mono">mutagen.yml</span>) describes a set of sync and forwarding sessions, with hooks and commands. Start it and Mutagen creates them all; terminate it and they all go.</p>
    <div class="btns">
      <button class="btn" onclick={addExisting}><Icon name="folder" size={14} /> Add existing…</button>
      <button class="btn primary" onclick={createNew}><Icon name="plus" size={14} /> New project file…</button>
    </div>
  </div>

  {#if list.length === 0}
    <div class="empty">No project files yet. Add a <span class="mono">mutagen.yml</span> you already have, or make one from a template.</div>
  {/if}

  {#each list as p (p.path)}
    {@const ss = sessionsOf(p)}
    {@const running = !!p.identifier}
    <section class="proj">
      <div class="head">
        <StatusDot tone={!p.exists || !p.valid ? "error" : running ? "ok" : "off"} />
        <div class="names">
          <b>{basename(dirname(p.path))}</b>
          <span class="mono muted small">{p.path}</span>
        </div>
        <span class="state" class:on={running}>{!p.exists ? "File missing" : !p.valid ? "Invalid YAML" : running ? "Running" : "Stopped"}</span>
      </div>
      {#if p.error}<div class="err small">{p.error}</div>{/if}

      <div class="defs">
        {#if p.syncs.length}<span><Icon name="sync" size={13} /> {p.syncs.join(", ")}</span>{/if}
        {#if p.forwards.length}<span><Icon name="forward" size={13} /> {p.forwards.join(", ")}</span>{/if}
        {#if p.hooks.length}<span title={p.hooks.join("\n")}><Icon name="terminal" size={13} /> {p.hooks.length} hook{p.hooks.length > 1 ? "s" : ""}</span>{/if}
      </div>

      <div class="actions">
        {#if !running}
          <button class="btn small primary" disabled={!p.valid} onclick={() => act(p, "start")}><Icon name="play" size={13} /> Start</button>
        {:else}
          <button class="btn small" onclick={() => act(p, "flush")}><Icon name="flush" size={13} /> Flush</button>
          <button class="btn small" onclick={() => act(p, "pause")}><Icon name="pause" size={13} /> Pause</button>
          <button class="btn small" onclick={() => act(p, "resume")}><Icon name="play" size={13} /> Resume</button>
          <button class="btn small" onclick={() => act(p, "reset")}><Icon name="reset" size={13} /> Reset</button>
          <button class="btn small danger" onclick={() => act(p, "terminate")}><Icon name="stop" size={13} /> Terminate</button>
        {/if}
        <span class="grow"></span>
        {#each p.commands as c}
          <button class="btn small" title="mutagen project run {c}" onclick={() => act(p, "run", [c])}><Icon name="terminal" size={13} /> {c}</button>
        {/each}
        <button class="btn small ghost" onclick={() => (editing === p.path ? (editing = null) : edit(p.path))}><Icon name="edit" size={13} /> {editing === p.path ? "Close editor" : "Edit"}</button>
        <button class="btn small ghost" onclick={() => api.openPath(p.path, true)} title="Show in folder"><Icon name="folder" size={13} /></button>
        <button class="btn small ghost" onclick={() => remove(p)} title="Remove from list"><Icon name="x" size={13} /></button>
      </div>

      {#if running && ss.sync.length + ss.forward.length}
        <div class="sessions">
          {#each ss.sync as s}
            <button class="sess" onclick={() => { app.selectedSync = s.identifier; go("sync"); }}><StatusDot tone={syncStatus(s).tone} size={8} /> {sessionName(s)} <span class="muted">{syncStatus(s).label}</span></button>
          {/each}
          {#each ss.forward as s}
            <button class="sess" onclick={() => { app.selectedForward = s.identifier; go("forward"); }}><StatusDot tone={forwardStatus(s).tone} size={8} /> {sessionName(s)} <span class="muted">{forwardStatus(s).label}</span></button>
          {/each}
        </div>
      {/if}

      {#if editing === p.path}
        <div class="editor">
          <YamlEditor bind:value={text} onsave={saveFile} height="360px" />
          <div class="edbtns">
            {#if running}<span class="muted small">Changes apply the next time the project starts.</span>{/if}
            <span class="grow"></span>
            <button class="btn small" disabled={text === original} onclick={() => (text = original)}>Revert</button>
            <button class="btn small primary" disabled={text === original} onclick={saveFile}><Icon name="save" size={13} /> Save</button>
          </div>
        </div>
      {/if}
    </section>
  {/each}
</div>

<style>
  .page { padding: 18px 24px 30px; display: flex; flex-direction: column; gap: 14px; max-width: 1100px; }
  .intro { display: flex; gap: 20px; align-items: center; justify-content: space-between; }
  .intro p { margin: 0; color: var(--text-2); line-height: 1.5; max-width: 640px; }
  .btns { display: flex; gap: 8px; flex: none; }
  .empty { color: var(--muted); padding: 40px; text-align: center; border: 1px dashed var(--line-2); border-radius: 12px; }
  .proj { border: 1px solid var(--line); border-radius: 12px; background: var(--panel); padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; }
  .head { display: flex; align-items: center; gap: 10px; }
  .names { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .names .mono { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state { font-size: 12px; color: var(--muted); background: var(--chip); padding: 2px 9px; border-radius: 10px; font-weight: 600; }
  .state.on { color: var(--ok); background: color-mix(in srgb, var(--ok) 14%, transparent); }
  .defs { display: flex; gap: 16px; flex-wrap: wrap; color: var(--text-2); font-size: 12.5px; }
  .defs span { display: flex; gap: 6px; align-items: center; }
  .actions { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .grow { flex: 1; }
  .sessions { display: flex; flex-wrap: wrap; gap: 6px; }
  .sess { display: flex; align-items: center; gap: 6px; border: 1px solid var(--line); background: var(--panel-2); border-radius: 8px; padding: 4px 9px; font-size: 12.5px; }
  .sess:hover { border-color: var(--accent); }
  .editor { display: flex; flex-direction: column; gap: 6px; }
  .edbtns { display: flex; gap: 6px; align-items: center; }
  .err { color: var(--err); }
  .small { font-size: 12px; }
</style>
