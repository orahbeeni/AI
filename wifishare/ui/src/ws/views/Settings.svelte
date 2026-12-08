<script lang="ts">
  import Icon from "../../mutagen/components/Icon.svelte";
  import { app, saveSettings } from "../../mutagen/lib/state.svelte";
  import { ws } from "../api";
  import { act, reloadInfo, shortKey, sideLabel, st } from "../state.svelte";
  import type { Config, Side } from "../types";

  // A draft that only becomes the settings on Save (saving restarts sharing).
  let draft = $state<Config>(JSON.parse(JSON.stringify(st.config)));
  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(st.config));
  let saving = $state(false);

  async function save() {
    saving = true;
    const c = await act(() => ws.saveConfig($state.snapshot(draft) as Config));
    saving = false;
    if (c) {
      st.config = c;
      draft = JSON.parse(JSON.stringify(c));
    }
  }

  function discard() {
    draft = JSON.parse(JSON.stringify(st.config));
  }

  async function toggleAutostart() {
    const on = await act(() => ws.setAutostart(!st.info?.autostart));
    if (on !== undefined && st.info) st.info.autostart = on;
  }

  async function launcher() {
    await act(ws.installLauncher);
    await reloadInfo();
  }

  const port = $derived(Number(draft.port) + 1);
  const num = (v: string, fallback: number) => (Number.isFinite(+v) && v.trim() !== "" ? +v : fallback);
</script>

<div class="w-page settings">
  <section class="w-card">
    <h3><Icon name="monitor" size={16} /> This computer</h3>
    <div class="grid">
      <label for="name">Name</label><input id="name" bind:value={draft.name} />
      <label for="port">Port</label><input id="port" type="number" min="1024" max="65534" value={draft.port} oninput={(e) => (draft.port = num(e.currentTarget.value, draft.port))} />
    </div>
  </section>

  <section class="w-card">
    <h3><Icon name="keyboard" size={16} /> When sharing this computer</h3>
    <div class="grid">
      <label for="dside">New computers go to the</label>
      <select id="dside" bind:value={draft.server.default_side}>
        {#each ["left", "right", "top", "bottom"] as sd}<option value={sd as Side}>{sideLabel[sd]}</option>{/each}
      </select>
      <span>Cmd and Ctrl</span>
      <label class="w-check"><input type="checkbox" bind:checked={draft.server.swap_cmd_ctrl} /> Swap them between a Mac and a PC (Cmd+C copies on Linux)</label>
      {#each draft.server.clients as c}
        <label for="sp-{c.name}">Pointer speed on {c.name}</label>
        <div class="w-row"><input id="sp-{c.name}" type="range" min="-2" max="2" step="0.05" value={Math.log2(c.speed)} oninput={(e) => (c.speed = Math.round(2 ** +e.currentTarget.value * 100) / 100)} /><span class="val">{c.speed.toFixed(2)}×</span></div>
      {/each}
    </div>
  </section>

  <section class="w-card">
    <h3><Icon name="laptop" size={16} /> When being controlled</h3>
    <div class="grid">
      <label for="srv">Server address</label>
      <input id="srv" value={draft.client.server ?? ""} placeholder="optional, found automatically" oninput={(e) => (draft.client.server = e.currentTarget.value.trim() || null)} />
      <label for="scroll">Scroll speed</label>
      <div class="w-row"><input id="scroll" type="range" min="-2" max="2" step="0.05" value={Math.log2(draft.client.scroll_speed ?? 1)} oninput={(e) => (draft.client.scroll_speed = Math.round(2 ** +e.currentTarget.value * 100) / 100)} /><span class="val">{(draft.client.scroll_speed ?? 1).toFixed(2)}×</span></div>
    </div>
  </section>

  <section class="w-card">
    <h3><Icon name="clipboard" size={16} /> Clipboard</h3>
    <label class="w-check"><input type="checkbox" bind:checked={draft.clipboard.enabled} /> Share the clipboard</label>
    <div class="grid">
      <label for="mf">Send copied files up to</label><div class="unit"><input id="mf" type="number" min="1" value={draft.clipboard.max_files_mb} oninput={(e) => (draft.clipboard.max_files_mb = num(e.currentTarget.value, 2048))} /><span>MB</span></div>
      <label for="mt">Text up to</label><div class="unit"><input id="mt" type="number" min="1" value={draft.clipboard.max_text_mb} oninput={(e) => (draft.clipboard.max_text_mb = num(e.currentTarget.value, 32))} /><span>MB</span></div>
      <label for="mi">Images up to</label><div class="unit"><input id="mi" type="number" min="1" value={draft.clipboard.max_image_mb} oninput={(e) => (draft.clipboard.max_image_mb = num(e.currentTarget.value, 128))} /><span>MB</span></div>
    </div>
  </section>

  <section class="w-card">
    <h3><Icon name="phone" size={16} /> Phones</h3>
    <label class="w-check"><input type="checkbox" bind:checked={draft.phone.enabled} /> Let paired phones connect (port {port}) while sharing runs</label>
    <div class="grid">
      <label for="inbox">Files sent from a phone go to</label>
      <input id="inbox" class="mono" value={draft.phone.inbox ?? ""} placeholder={st.info?.defaultInbox ?? ""} oninput={(e) => (draft.phone.inbox = e.currentTarget.value.trim() || null)} />
    </div>
  </section>

  <section class="w-card">
    <h3><Icon name="volume" size={16} /> Sound</h3>
    <div class="grid">
      <label for="buf">Buffer when playing another computer's sound</label>
      <div class="unit"><input id="buf" type="number" min="10" max="500" value={draft.audio.buffer_ms} oninput={(e) => (draft.audio.buffer_ms = num(e.currentTarget.value, 40))} /><span>ms</span></div>
    </div>
    <p class="w-sub">More rides out bad Wi-Fi; less keeps the sound closer to the picture.</p>
  </section>

  <section class="w-card">
    <h3><Icon name="wifi" size={16} /> Connection</h3>
    <div class="grid">
      <label for="hb">Heartbeat every</label><div class="unit"><input id="hb" type="number" min="200" max="10000" value={draft.network.heartbeat_ms} oninput={(e) => (draft.network.heartbeat_ms = num(e.currentTarget.value, 1000))} /><span>ms</span></div>
      <label for="to">Reconnect after silence of</label><div class="unit"><input id="to" type="number" min="1000" max="60000" value={draft.network.timeout_ms} oninput={(e) => (draft.network.timeout_ms = num(e.currentTarget.value, 4000))} /><span>ms</span></div>
    </div>
  </section>

  <section class="w-card">
    <h3><Icon name="power" size={16} /> Startup and appearance</h3>
    <div class="setting">
      <div><b>Start wifishare when I log in</b><p class="w-sub">It starts in the {st.info?.os === "macos" ? "menu bar" : "tray"}, without a window.</p></div>
      <button class="w-switch" class:on={st.info?.autostart} onclick={toggleAutostart} aria-label="Start at login"><span></span></button>
    </div>
    <div class="setting">
      <div><b>Start sharing as soon as wifishare opens</b></div>
      <button class="w-switch" class:on={draft.gui.start_sharing} onclick={() => (draft.gui.start_sharing = !draft.gui.start_sharing)} aria-label="Start sharing on open"><span></span></button>
    </div>
    {#if st.info?.hasTray}
      <div class="setting">
        <div><b>Keep running in the {st.info?.os === "macos" ? "menu bar" : "tray"} when the window is closed</b><p class="w-sub">Quit from its menu.</p></div>
        <button class="w-switch" class:on={draft.gui.keep_running} onclick={() => (draft.gui.keep_running = !draft.gui.keep_running)} aria-label="Keep running"><span></span></button>
      </div>
    {/if}
    {#if app.settings}
      <div class="setting">
        <div><b>Appearance</b></div>
        <select value={app.settings.theme} onchange={(e) => saveSettings({ theme: e.currentTarget.value as "system" })} style="width:auto">
          <option value="system">Follow the system</option><option value="light">Light</option><option value="dark">Dark</option>
        </select>
      </div>
    {/if}
    {#if st.info?.os === "linux" && !st.info.launcherInstalled}
      <div class="setting">
        <div><b>Applications menu</b><p class="w-sub">wifishare isn't listed there yet.</p></div>
        <button class="btn small" onclick={launcher}>Add wifishare</button>
      </div>
    {/if}
  </section>

  <p class="w-sub foot">
    Settings file: <span class="mono">{st.info?.configFile}</span><br />
    This computer's key: <span class="mono" title={st.info?.key}>{shortKey(st.info?.key ?? "")}…</span> · wifishare {st.info?.version}
  </p>
</div>

{#if dirty}
  <div class="savebar">
    <span>Saving restarts sharing (a second or two).</span>
    <span class="w-grow"></span>
    <button class="btn" onclick={discard}>Discard changes</button>
    <button class="btn primary" disabled={saving} onclick={save}><Icon name="save" size={14} /> Save</button>
  </div>
{/if}

<style>
  .settings { padding-bottom: 90px; }
  .grid { display: grid; grid-template-columns: 250px minmax(0, 380px); gap: 10px 18px; align-items: center; }
  .grid > label, .grid > span { color: var(--text-2); }
  .grid .w-check { padding: 0; }
  .unit { display: flex; align-items: center; gap: 8px; }
  .unit input { width: 120px !important; }
  .unit span { color: var(--muted); }
  .val { width: 52px; color: var(--muted); font-variant-numeric: tabular-nums; }
  input[type="range"] { flex: 1; accent-color: var(--accent); }
  .setting { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 8px 0; border-top: 1px solid var(--line); }
  .setting:first-of-type { border-top: 0; }
  .setting p { margin: 2px 0 0; }
  .foot { line-height: 1.7; margin: 0; }
  .savebar { position: fixed; left: 216px; right: 0; bottom: 0; display: flex; align-items: center; gap: 10px; padding: 12px 24px; background: var(--panel); border-top: 1px solid var(--line); box-shadow: 0 -4px 16px rgb(0 0 0 / 0.06); color: var(--text-2); }
</style>
