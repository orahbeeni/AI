<script lang="ts">
  import Icon from "../components/Icon.svelte";
  import YamlEditor from "../components/YamlEditor.svelte";
  import { api } from "../lib/api";
  import { app, errText, toast } from "../lib/state.svelte";

  let text = $state("");
  let original = $state("");
  let loaded = $state(false);
  let editor: YamlEditor | undefined = $state();
  const path = $derived(app.env?.globalConfig ?? "");

  $effect(() => {
    if (path && !loaded) {
      api.readText(path).then((t) => {
        text = original = t;
        loaded = true;
      }).catch((e) => toast(errText(e), "error"));
    }
  });

  async function saveFile() {
    try {
      await api.writeText(path, text);
      original = text;
      toast("Saved. New sessions use these defaults; existing sessions keep the settings they were created with.", "ok");
    } catch (e) {
      toast(errText(e), "error");
    }
  }

  const snippets: [string, string, string][] = [
    ["Sync defaults", "Mode, ignores and VCS for every new sync session", `sync:
  defaults:
    mode: two-way-safe
    ignore:
      vcs: true
      paths:
        - node_modules/
        - ".DS_Store"
`],
    ["Watch by polling", "For network drives or VMs where file events don't arrive", `    watch:
      mode: force-poll
      pollingInterval: 10
`],
    ["Permissions", "Manual permission defaults for new files", `    permissions:
      mode: manual
      defaultFileMode: 0644
      defaultDirectoryMode: 0755
`],
    ["Symlinks", "How symbolic links are synced", `    symlink:
      mode: portable
`],
    ["Max file size", "Skip files larger than this", `    maxStagingFileSize: "500 MB"
`],
    ["Forward defaults", "Socket behaviour for forwarding sessions", `forward:
  defaults:
    socket:
      overwriteMode: overwrite
`],
  ];
</script>

<div class="page">
  <div class="main">
    <div class="intro">
      <div>
        <p>Defaults Mutagen applies to every <b>new</b> session unless the session sets its own. Stored in <span class="mono">{path}</span>.</p>
      </div>
      <div class="btns">
        <button class="btn small ghost" onclick={() => api.openUrl("https://mutagen.io/documentation/introduction/configuration")}><Icon name="external" size={13} /> Docs</button>
        <button class="btn small" disabled={text === original} onclick={() => (text = original)}>Revert</button>
        <button class="btn small primary" disabled={text === original} onclick={saveFile}><Icon name="save" size={13} /> Save</button>
      </div>
    </div>
    {#if loaded}
      {#if !text && !original}<div class="hint">The file doesn't exist yet. Start from a snippet on the right, or type below; saving creates it.</div>{/if}
      <YamlEditor bind:this={editor} bind:value={text} onsave={saveFile} height="calc(100vh - 230px)" />
    {/if}
  </div>
  <aside class="snips">
    <h3>Snippets</h3>
    <p class="muted small">Inserted at the cursor. Indented ones go under <span class="mono">sync: defaults:</span>.</p>
    {#each snippets as [t, d, body]}
      <button class="snip" onclick={() => editor?.insert(body)}>
        <b>{t}</b><span>{d}</span>
      </button>
    {/each}
  </aside>
</div>

<style>
  .page { padding: 18px 24px 24px; display: grid; grid-template-columns: 1fr 260px; gap: 18px; }
  .main { display: flex; flex-direction: column; gap: 10px; min-width: 0; }
  .intro { display: flex; justify-content: space-between; gap: 14px; align-items: center; }
  .intro p { margin: 0; color: var(--text-2); }
  .btns { display: flex; gap: 6px; flex: none; }
  .hint { background: var(--accent-soft); color: var(--text-2); padding: 8px 12px; border-radius: 8px; font-size: 12.5px; }
  .snips { display: flex; flex-direction: column; gap: 8px; }
  .snips h3 { margin: 0; font-size: 13px; }
  .snips p { margin: 0 0 4px; }
  .snip { text-align: left; border: 1px solid var(--line); background: var(--panel); border-radius: 10px; padding: 9px 11px; display: flex; flex-direction: column; gap: 2px; }
  .snip:hover { border-color: var(--accent); }
  .snip span { font-size: 12px; color: var(--muted); }
  .small { font-size: 12px; }
</style>
