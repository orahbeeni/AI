<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api } from "../lib/api";
  import { emptySpec, FORWARD_GROUPS, IGNORE_SUGGESTIONS, SYNC_GROUPS, SYNC_MODES, type Opt } from "../lib/flags";
  import { app, confirm, copy, createViaJob, errText, runJob, saveSettings, toast } from "../lib/state.svelte";
  import type { CreateSpec } from "../lib/types";
  import EndpointInput from "./EndpointInput.svelte";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";

  const req = app.create!;
  const kind = req.kind;
  const initial = { ...emptySpec(kind), ...structuredClone($state.snapshot(req.spec) ?? {}) } as CreateSpec;
  let spec: CreateSpec = $state(initial);
  let ignoresText = $state(initial.ignores.join("\n"));
  let labelDraft = $state("");
  let showAdvanced = $state(Object.keys(initial.options).some((k) => k !== "mode" && k !== "ignore-vcs" && k !== "no-ignore-vcs"));
  let sided: Record<string, boolean> = $state({});
  let preview = $state<{ line: string; error: string | null }>({ line: "", error: null });
  let busy = $state(false);
  const groups = kind === "sync" ? SYNC_GROUPS : FORWARD_GROUPS;
  const [A, B] = kind === "sync" ? ["alpha", "beta"] : ["source", "destination"];

  for (const g of groups) for (const o of g.opts) if (o.sided && (initial.options[`${o.flag}-${A}`] || initial.options[`${o.flag}-${B}`])) sided[o.flag] = true;

  $effect(() => {
    spec.ignores = ignoresText.split("\n").map((l) => l.trim()).filter(Boolean);
  });

  let timer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const snap = $state.snapshot(spec) as CreateSpec;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try {
        const p = await api.previewCreate(snap);
        preview = { line: p.line, error: null };
      } catch (e) {
        preview = { line: "", error: errText(e) };
      }
    }, 120);
  });

  const vcs = $derived(spec.options["ignore-vcs"] === "true" ? "ignore" : spec.options["no-ignore-vcs"] === "true" ? "propagate" : "");
  function setVcs(v: string) {
    delete spec.options["ignore-vcs"];
    delete spec.options["no-ignore-vcs"];
    if (v === "ignore") spec.options["ignore-vcs"] = "true";
    if (v === "propagate") spec.options["no-ignore-vcs"] = "true";
  }

  function addLabel() {
    const l = labelDraft.trim();
    if (l && !spec.labels.includes(l)) spec.labels.push(l);
    labelDraft = "";
  }

  function addIgnore(p: string) {
    const lines = ignoresText.split("\n").map((l) => l.trim()).filter(Boolean);
    if (!lines.includes(p)) ignoresText = [...lines, p].join("\n");
  }

  function swap() {
    [spec.first, spec.second] = [spec.second, spec.first];
  }

  function setOpt(flag: string, v: string) {
    if (v) spec.options[flag] = v;
    else delete spec.options[flag];
  }

  async function addConfigFile() {
    const p = await open({ multiple: false, title: "Choose a Mutagen configuration file", filters: [{ name: "YAML", extensions: ["yml", "yaml"] }] });
    if (typeof p === "string" && !spec.configFiles.includes(p)) spec.configFiles.push(p);
  }

  let naming = $state<string | null>(null);

  async function saveTemplate() {
    const name = naming?.trim();
    naming = null;
    if (!name || !app.settings) return;
    const templates = app.settings.templates.filter((t) => t.name !== name);
    templates.push({ name, spec: $state.snapshot(spec) as CreateSpec });
    await saveSettings({ templates });
    toast(`Saved template “${name}”`, "ok");
  }

  function loadTemplate(name: string) {
    const t = app.settings?.templates.find((t) => t.name === name);
    if (!t) return;
    spec = { ...emptySpec(kind), ...structuredClone(t.spec), kind };
    ignoresText = spec.ignores.join("\n");
  }

  async function submit() {
    if (preview.error) return toast(preview.error, "error");
    busy = true;
    try {
      if (req.replaces) {
        const ok = await confirm({
          title: `Replace “${req.replaces.name}”?`,
          body: "Mutagen can't change a session's settings, so this terminates the current session and creates a new one with these settings. Files stay where they are; the new session compares both sides afresh on its first cycle.",
          confirm: "Replace session",
        });
        if (!ok) return;
        const t = await runJob([kind, "terminate", req.replaces.id], `Terminate ${req.replaces.name}`, { quiet: true });
        if (!t.ok) return;
      }
      const r = await createViaJob($state.snapshot(spec) as CreateSpec);
      if (r.ok) app.create = null;
    } finally {
      busy = false;
    }
  }

  const templates = $derived((app.settings?.templates ?? []).filter((t) => t.spec.kind === kind));
  const title = req.replaces ? `Edit ${req.replaces.name}` : kind === "sync" ? "New sync session" : "New forwarding session";
</script>

{#snippet optField(o: Opt, flag: string, label: string)}
  <label class="f" title={o.help}>
    <span>{label}</span>
    {#if o.choices}
      <select value={spec.options[flag] ?? ""} onchange={(e) => setOpt(flag, e.currentTarget.value)}>
        <option value="">Default</option>
        {#each o.choices as [v, t]}<option value={v}>{t}</option>{/each}
      </select>
    {:else}
      <input value={spec.options[flag] ?? ""} placeholder={o.placeholder ?? "default"} oninput={(e) => setOpt(flag, e.currentTarget.value)} spellcheck="false" />
    {/if}
  </label>
{/snippet}

<Modal {title} width={820} onclose={() => (app.create = null)}>
  {#snippet sub()}
    {kind === "sync" ? "Keeps two folders in step — on this computer, over SSH, or in a Docker container." : "Forwards a network port or socket from one place to another, like an SSH tunnel that stays up."}
  {/snippet}

  <div class="form">
    {#if templates.length}
      <div class="tpl">
        <Icon name="file" size={14} /> Start from a template:
        <select onchange={(e) => { loadTemplate(e.currentTarget.value); e.currentTarget.value = ""; }}>
          <option value="">Choose…</option>
          {#each templates as t}<option value={t.name}>{t.name}</option>{/each}
        </select>
      </div>
    {/if}

    <div class="row2">
      <label class="f">
        <span>Name <i>optional</i></span>
        <input bind:value={spec.name} placeholder={kind === "sync" ? "e.g. web-app" : "e.g. db-tunnel"} spellcheck="false" />
      </label>
      <div class="f">
        <span>Labels <i>key=value, to group and filter</i></span>
        <div class="chips">
          {#each spec.labels as l, i}
            <span class="chip">{l}<button onclick={() => spec.labels.splice(i, 1)} aria-label="Remove label"><Icon name="x" size={11} /></button></span>
          {/each}
          <input class="bare" bind:value={labelDraft} placeholder={spec.labels.length ? "" : "env=dev"} onkeydown={(e) => (e.key === "Enter" || e.key === ",") && (e.preventDefault(), addLabel())} onblur={addLabel} spellcheck="false" />
        </div>
      </div>
    </div>

    <div class="eps">
      <EndpointInput bind:value={spec.first} {kind} label={kind === "sync" ? "Alpha" : "Listen on (source)"} hint={kind === "sync" ? "usually your local copy" : "where connections arrive"} />
      <button class="swap icon-btn" onclick={swap} title="Swap the two sides" type="button"><Icon name="swap" /></button>
      <EndpointInput bind:value={spec.second} {kind} label={kind === "sync" ? "Beta" : "Connect to (destination)"} hint={kind === "sync" ? "usually the remote copy" : "where they're sent"} />
    </div>

    {#if kind === "sync"}
      <div class="section">
        <h3>Sync mode</h3>
        <div class="modes">
          {#each SYNC_MODES as [v, t, d]}
            <button type="button" class="mode" class:on={(spec.options.mode ?? "") === v || (!spec.options.mode && v === "two-way-safe")} onclick={() => setOpt("mode", v === "two-way-safe" ? "" : v)}>
              <b>{t}</b><span>{d}</span>
            </button>
          {/each}
        </div>
      </div>

      <div class="section two">
        <div>
          <h3>Ignore <i>one pattern per line</i></h3>
          <textarea class="mono" rows="5" bind:value={ignoresText} placeholder={"node_modules/\n*.log\n!keep.log"} spellcheck="false"></textarea>
          <div class="sugg">
            {#each IGNORE_SUGGESTIONS as p}<button type="button" class="tag" onclick={() => addIgnore(p)}>+ {p}</button>{/each}
          </div>
        </div>
        <div class="side">
          <label class="f"><span>Version-control folders (.git, .svn…)</span>
            <select value={vcs} onchange={(e) => setVcs(e.currentTarget.value)}>
              <option value="">Default (synced)</option><option value="ignore">Ignore them</option><option value="propagate">Sync them</option>
            </select>
          </label>
          <label class="f"><span>Pattern syntax</span>
            <select value={spec.options["ignore-syntax"] ?? ""} onchange={(e) => setOpt("ignore-syntax", e.currentTarget.value)}>
              <option value="">Default (Mutagen, gitignore-like)</option><option value="mutagen">Mutagen</option><option value="docker">Docker (.dockerignore)</option>
            </select>
          </label>
        </div>
      </div>
    {/if}

    <div class="section">
      <button class="disclose" type="button" onclick={() => (showAdvanced = !showAdvanced)}>
        <Icon name={showAdvanced ? "down" : "right"} size={14} /> Advanced options
        {#if Object.keys(spec.options).filter((k) => !["mode", "ignore-vcs", "no-ignore-vcs", "ignore-syntax"].includes(k)).length}<span class="count">{Object.keys(spec.options).filter((k) => !["mode", "ignore-vcs", "no-ignore-vcs", "ignore-syntax"].includes(k)).length} set</span>{/if}
      </button>
      {#if showAdvanced}
        {#each groups as g}
          <h4>{g.title}</h4>
          <div class="opts">
            {#each g.opts as o}
              <div class="opt">
                {@render optField(o, o.flag, o.label)}
                {#if o.sided}
                  <button type="button" class="link small" onclick={() => (sided[o.flag] = !sided[o.flag])}>{sided[o.flag] ? "Hide" : "Set"} per side</button>
                  {#if sided[o.flag]}
                    <div class="sides">
                      {@render optField(o, `${o.flag}-${A}`, `${A[0].toUpperCase() + A.slice(1)} only`)}
                      {@render optField(o, `${o.flag}-${B}`, `${B[0].toUpperCase() + B.slice(1)} only`)}
                    </div>
                  {/if}
                {/if}
              </div>
            {/each}
          </div>
        {/each}
        <h4>Session</h4>
        <div class="checks">
          <label class="check"><input type="checkbox" bind:checked={spec.paused} /> Create it paused</label>
          <label class="check"><input type="checkbox" bind:checked={spec.noGlobalConfig} /> Ignore the global configuration (~/.mutagen.yml)</label>
        </div>
        <div class="cfgfiles">
          {#each spec.configFiles as f, i}
            <span class="chip mono">{f}<button onclick={() => spec.configFiles.splice(i, 1)} aria-label="Remove"><Icon name="x" size={11} /></button></span>
          {/each}
          <button type="button" class="btn small" onclick={addConfigFile}><Icon name="plus" size={13} /> Extra configuration file…</button>
        </div>
      {/if}
    </div>

    <div class="cmd" class:bad={!!preview.error}>
      {#if preview.error}
        <Icon name="warn" size={14} /> {preview.error}
      {:else}
        <code>{preview.line}</code>
        <button class="icon-btn" title="Copy command" onclick={() => copy(preview.line, "Command copied")}><Icon name="copy" size={14} /></button>
      {/if}
    </div>
  </div>

  {#snippet footer()}
    {#if naming === null}
      <button class="btn ghost" onclick={() => (naming = spec.name || (kind === "sync" ? "My sync" : "My forward"))}><Icon name="save" size={14} /> Save as template</button>
    {:else}
      <!-- svelte-ignore a11y_autofocus -->
      <input class="tplname" bind:value={naming} autofocus placeholder="Template name"
        onkeydown={(e) => { if (e.key === "Enter") saveTemplate(); if (e.key === "Escape") { e.stopPropagation(); naming = null; } }} />
      <button class="btn" onclick={saveTemplate}>Save</button>
    {/if}
    <span style="flex:1"></span>
    <button class="btn" onclick={() => (app.create = null)}>Cancel</button>
    <button class="btn primary" disabled={busy || !!preview.error} onclick={submit}>
      <Icon name={req.replaces ? "check" : "plus"} size={14} /> {req.replaces ? "Replace session" : "Create session"}
    </button>
  {/snippet}
</Modal>

<style>
  .tplname { width: 180px; }
  .form { display: flex; flex-direction: column; gap: 16px; }
  .tpl { display: flex; align-items: center; gap: 8px; color: var(--muted); font-size: 13px; }
  .tpl select { width: auto; }
  .row2 { display: grid; grid-template-columns: 1fr 1.4fr; gap: 12px; }
  .f { display: flex; flex-direction: column; gap: 5px; font-size: 12.5px; color: var(--text-2); font-weight: 550; }
  .f i, h3 i { font-style: normal; color: var(--muted); font-weight: 400; }
  .eps { display: grid; grid-template-columns: 1fr auto 1fr; gap: 8px; align-items: center; }
  .swap { align-self: center; }
  .section h3 { font-size: 13px; margin: 0 0 8px; font-weight: 650; }
  .section h4 { font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); margin: 14px 0 8px; }
  .two { display: grid; grid-template-columns: 1.5fr 1fr; gap: 14px; }
  .side { display: flex; flex-direction: column; gap: 10px; padding-top: 26px; }
  .modes { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; }
  .mode { text-align: left; border: 1px solid var(--line); background: var(--panel-2); border-radius: 10px; padding: 10px; display: flex; flex-direction: column; gap: 4px; }
  .mode b { font-size: 13px; }
  .mode span { font-size: 11.5px; color: var(--muted); line-height: 1.4; }
  .mode.on { border-color: var(--accent); background: var(--accent-soft); box-shadow: 0 0 0 1px var(--accent) inset; }
  textarea { width: 100%; resize: vertical; }
  .sugg { display: flex; flex-wrap: wrap; gap: 5px; margin-top: 6px; }
  .tag { font-size: 11.5px; border: 1px dashed var(--line-2); background: none; border-radius: 6px; padding: 2px 7px; color: var(--text-2); font-family: var(--mono); }
  .tag:hover { border-color: var(--accent); color: var(--accent); }
  .disclose { background: none; border: 0; padding: 0; font-weight: 650; display: flex; align-items: center; gap: 6px; color: var(--text); }
  .count { font-size: 11px; background: var(--accent-soft); color: var(--accent); border-radius: 10px; padding: 1px 7px; font-weight: 600; }
  .opts { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px 14px; }
  .opt { display: flex; flex-direction: column; gap: 4px; }
  .sides { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; padding: 6px; border-left: 2px solid var(--line); }
  .small { font-size: 11.5px; }
  .link { background: none; border: 0; color: var(--accent); padding: 0; text-align: left; width: fit-content; }
  .checks { display: flex; flex-wrap: wrap; gap: 8px 18px; }
  .check { display: flex; gap: 7px; align-items: center; font-size: 13px; }
  .cfgfiles { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 10px; align-items: center; }
  .chips { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; border: 1px solid var(--line-2); border-radius: 8px; padding: 4px 6px; background-color: var(--field); min-height: 34px; }
  .chip { display: inline-flex; align-items: center; gap: 4px; background: var(--accent-soft); color: var(--accent); border-radius: 6px; padding: 2px 4px 2px 8px; font-size: 12px; font-weight: 550; }
  .chip button { background: none; border: 0; padding: 0 2px; color: inherit; display: flex; }
  .bare { border: 0 !important; background: none !important; box-shadow: none !important; flex: 1; min-width: 90px; padding: 0 3px !important; height: 24px !important; }
  .cmd { display: flex; gap: 8px; align-items: center; background: var(--code-bg); color: var(--code-fg); border-radius: 10px; padding: 9px 12px; font-size: 12px; }
  .cmd code { flex: 1; font-family: var(--mono); word-break: break-all; }
  .cmd .icon-btn { color: var(--code-fg); }
  .cmd.bad { background: color-mix(in srgb, var(--err) 12%, var(--panel)); color: var(--err); }
  @media (max-width: 900px) { .modes { grid-template-columns: 1fr 1fr; } .opts { grid-template-columns: 1fr 1fr; } .eps { grid-template-columns: 1fr; } .swap { justify-self: center; transform: rotate(90deg); } }
</style>
