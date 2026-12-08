<script lang="ts">
  import Icon from "../../mutagen/components/Icon.svelte";
  import StatusDot from "../../mutagen/components/StatusDot.svelte";
  import { bytes, needsAttention } from "../../mutagen/lib/format";
  import { app, confirm } from "../../mutagen/lib/state.svelte";
  import { ws } from "../api";
  import { act, ago, reloadInfo, shortKey, sideLabel, span, st } from "../state.svelte";
  import type { AudioCfg, Mode, Side } from "../types";

  const s = $derived(st.status);
  const cfg = $derived(st.config);
  const mode = $derived(cfg?.mode ?? null);
  const peers = $derived(s?.peers ?? []);
  const clients = $derived(peers.filter((p) => p.role === "client"));
  const phones = $derived(peers.filter((p) => p.role === "phone"));
  const server = $derived([...peers].reverse().find((p) => p.role === "server") ?? null);
  const otherName = $derived(mode === "client" && server ? server.name : "the other computer");
  let pairTarget = $state("");

  const sync = $derived(app.snap?.sync ?? []);
  const syncAttention = $derived(sync.filter(needsAttention).length);

  async function setMode(m: Mode) {
    if (mode === m) return;
    const c = await act(() => ws.setMode(m));
    if (c) st.config = c;
  }

  function pair(target: string) {
    if (!target.trim()) return;
    st.pairing = target.trim();
    act(() => ws.pair(target.trim())).then((r) => r === undefined && (st.pairing = null));
  }

  async function forget(name: string, what: string) {
    const ok = await confirm({ title: `Forget ${name}?`, body: `${what} has to pair again before it can connect.`, confirm: "Forget", danger: true });
    if (ok) await act(() => ws.forget(name));
  }

  async function moveClient(name: string, side: Side) {
    const c = await act(() => ws.moveClient(name, side));
    if (c) st.config = c;
  }

  async function setAudio(patch: Partial<AudioCfg>) {
    if (!cfg) return;
    const c = await act(() => ws.setAudio({ ...cfg.audio, ...patch }));
    if (c) st.config = c;
  }

  function sideOf(name: string): Side {
    const live = s?.clients.find((c) => c.name.toLowerCase() === name.toLowerCase());
    if (live) return live.side;
    return cfg?.server.clients.find((c) => c.name.toLowerCase() === name.toLowerCase())?.side ?? cfg?.server.default_side ?? "right";
  }

  function warningAction(w: string): { label: string; url: string } | null {
    if (st.info?.os === "macos" && w.includes("Accessibility"))
      return { label: "Open Accessibility settings", url: "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility" };
    return null;
  }

  reloadInfo();
</script>

<div class="w-page">
  <div class="modes">
    {#each [["server", "Share this computer", "Its keyboard, mouse and clipboard control the others", "keyboard"], ["client", "Be controlled", "Use the keyboard and mouse of another computer", "monitor"]] as [m, title, sub, icon]}
      <button class="mode" class:on={mode === m} onclick={() => setMode(m as Mode)}>
        <span class="mic"><Icon name={icon} size={20} /></span>
        <span class="mt"><b>{title}</b><span>{sub}</span></span>
        {#if mode === m}<span class="tick"><Icon name="check" size={14} stroke={3} /></span>{/if}
      </button>
    {/each}
  </div>

  {#if s?.error}
    <div class="w-banner err"><Icon name="error" /><div><b>Sharing stopped</b>{s.error}</div></div>
  {/if}
  {#each s?.warnings ?? [] as w}
    {@const a = warningAction(w)}
    <div class="w-banner warn">
      <Icon name="warn" />
      <div class="w-grow"><b>Needs attention</b>{w}</div>
      {#if a}<button class="btn small" onclick={() => act(() => ws.openSettingsUrl(a.url))}>{a.label}</button>{/if}
    </div>
  {/each}

  {#if !mode}
    <div class="w-card hero">
      <h3><Icon name="info" size={16} /> Get started</h3>
      <p>Pick what this computer does above.</p>
      <ul>
        <li><b>Share this computer</b> on the machine whose keyboard and mouse you use (your Mac).</li>
        <li><b>Be controlled</b> on the other machines.</li>
      </ul>
      <p>Then pair them once: on the controlled computer, choose the server from the list and compare the 6-digit codes.</p>
    </div>
  {:else}
    <div class="w-grid">
      <div class="w-col">
        {#if mode === "server"}
          <div class="w-card">
            <h3><Icon name="screens" size={16} /> Computers
              {#if clients.length}<button class="btn small ghost w-right" onclick={() => (st.page = "screens")}>Arrange screens <Icon name="right" size={13} /></button>{/if}
            </h3>
            {#if !clients.length}
              <p class="w-empty">No computers paired yet. On the other computer, open wifishare, choose <b>Be controlled</b> and pick <b>{cfg?.name}</b> from the servers it finds.
                {#if !s?.running}<br />This computer has to be running (press Start) to be found.{/if}</p>
            {/if}
            {#each clients as p}
              {@const live = s?.clients.find((c) => c.name.toLowerCase() === p.name.toLowerCase())}
              <div class="w-item">
                <StatusDot tone={live ? "ok" : "off"} />
                <div class="w-grow">
                  <div class="w-row"><span class="w-name">{p.name}</span>{#if s?.active === p.name}<span class="w-pill accent">has the cursor</span>{/if}</div>
                  <div class="w-meta">
                    {#if live}{live.os} · {live.addr} · for {span(live.since)}{live.rtt ? ` · ${live.rtt} ms` : ""}{:else}not connected{/if}
                  </div>
                </div>
                <select class="side" value={sideOf(p.name)} onchange={(e) => moveClient(p.name, e.currentTarget.value as Side)} title="Which edge of this screen it sits on">
                  {#each ["left", "right", "top", "bottom"] as sd}<option value={sd}>{sideLabel[sd]}</option>{/each}
                </select>
                <button class="btn small ghost" onclick={() => forget(p.name, p.name)}>Forget</button>
              </div>
            {/each}
          </div>
        {:else}
          <div class="w-card">
            <h3><Icon name="wifi" size={16} /> Connection</h3>
            {#if !s?.running}
              <div class="big"><StatusDot tone="off" size={11} /><b>Not running</b></div><p class="w-sub">Press Start (bottom left) to connect.</p>
            {:else if s.link.state === "connected"}
              <div class="big"><StatusDot tone="ok" size={11} /><b>Connected to {s.link.server}</b></div>
              <p class="w-sub">{s.link.addr} · for {span(s.link.since)}{s.link.rtt ? ` · ${s.link.rtt} ms` : ""}</p>
            {:else if s.link.state === "searching"}
              <div class="big"><StatusDot tone="warn" size={11} pulse /><b>Looking for {s.link.server}…</b></div>
              <p class="w-sub">Trying for {span(s.link.since)}. It reconnects by itself as soon as {s.link.server} is reachable.
                {#if s.link.error}<br />Last attempt: {s.link.error}{/if}</p>
            {:else if s.link.state === "unpaired"}
              <div class="big"><StatusDot tone="warn" size={11} /><b>Not paired yet</b></div><p class="w-sub">Pick your server below to pair with it.</p>
            {:else}
              <div class="big"><StatusDot tone="busy" size={11} /><b>Starting…</b></div>
            {/if}
          </div>

          <div class="w-card">
            <h3><Icon name="search" size={16} /> Servers on this network</h3>
            {#if !s?.discovered.length}
              <p class="w-empty">{s?.running ? "Listening for servers…" : "Start to look for servers."}</p>
            {/if}
            {#each s?.discovered ?? [] as d}
              <div class="w-item">
                <StatusDot tone={d.paired ? "ok" : "off"} />
                <div class="w-grow"><span class="w-name">{d.name}</span> <span class="w-meta">{d.addr}</span></div>
                {#if d.paired}<span class="w-pill ok">paired</span>
                {:else}<button class="btn small primary" disabled={!!st.pairing} onclick={() => pair(d.addr)}>Pair</button>{/if}
              </div>
            {/each}
            <div class="w-row bytarget">
              <span class="w-sub">Or by address</span>
              <input bind:value={pairTarget} placeholder="192.168.1.25 or host name" onkeydown={(e) => e.key === "Enter" && pair(pairTarget)} />
              <button class="btn" disabled={!pairTarget.trim() || !!st.pairing} onclick={() => pair(pairTarget)}>Pair</button>
            </div>
            {#if st.pairing}
              <div class="w-row w-sub"><span class="w-spin"></span> Pairing with {st.pairing}… approve it on both computers.</div>
            {/if}
          </div>

          {#if server}
            <div class="w-card">
              <h3><Icon name="key" size={16} /> Paired server</h3>
              <div class="w-item">
                <div class="w-grow">
                  <span class="w-name">{server.name}</span>
                  <div class="w-meta">key {shortKey(server.fingerprint)}{server.lastAddr ? ` · last at ${server.lastAddr}` : ""}</div>
                </div>
                <button class="btn small ghost" onclick={() => forget(server.name, server.name)}>Forget</button>
              </div>
            </div>
          {/if}
        {/if}

        <div class="w-card">
          <h3><Icon name="sync" size={16} /> Synced folders
            <button class="btn small ghost w-right" onclick={() => (st.page = "sync")}>Open <Icon name="right" size={13} /></button>
          </h3>
          {#if !app.snap || app.snap.daemon.state === "missing"}
            <p class="w-empty">Keep folders in sync between your computers, always up to date (Mutagen). Set it up on the Sync page.</p>
          {:else if app.snap.daemon.state !== "running"}
            <p class="w-empty">The sync service isn't running. Start it on the Sync page.</p>
          {:else if !sync.length}
            <p class="w-empty">No synced folders yet.</p>
          {:else}
            <div class="w-row">
              <StatusDot tone={syncAttention ? "warn" : "ok"} />
              <span>{sync.length} synced folder{sync.length === 1 ? "" : "s"}{syncAttention ? ` · ${syncAttention} need${syncAttention === 1 ? "s" : ""} attention` : " · all fine"}</span>
            </div>
          {/if}
        </div>
      </div>

      <div class="w-col">
        <div class="w-card">
          <h3><Icon name="clipboard" size={16} /> Clipboard</h3>
          {#if !cfg?.clipboard.enabled}
            <p class="w-empty">Clipboard sharing is off (Settings).</p>
          {:else}
            <p class="w-sub">Copy on one computer, paste on the other: text, images and files.</p>
            {#if s?.clipboard}<div class="w-row"><Icon name="copy" size={14} /><span class="w-grow ellip">{s.clipboard.text}</span><span class="w-sub">{ago(s.clipboard.at)}</span></div>
            {:else}<p class="w-empty">Nothing copied yet.</p>{/if}
            {#each s?.transfers ?? [] as t}
              <div class="xfer">
                <div class="w-row"><span class="w-grow ellip">{t.label}</span><span class="w-sub">{bytes(t.done)} of {bytes(t.total)}</span></div>
                <div class="w-bar"><span style="width:{t.total ? (100 * t.done) / t.total : 100}%"></span></div>
              </div>
            {/each}
          {/if}
        </div>

        <div class="w-card">
          <h3><Icon name="volume" size={16} /> Sound</h3>
          {#if cfg}
            {#if st.info?.canSendAudio}
              <label class="w-check"><input type="checkbox" checked={cfg.audio.send} onchange={(e) => setAudio({ send: e.currentTarget.checked })} /><span>Play this computer's sound on {otherName}</span></label>
              {#if cfg.audio.send}
                <label class="w-check ind"><input type="checkbox" checked={cfg.audio.play_here} onchange={(e) => setAudio({ play_here: e.currentTarget.checked })} /><span>Keep playing it here too</span></label>
              {/if}
            {/if}
            <label class="w-check"><input type="checkbox" checked={cfg.audio.receive} onchange={(e) => setAudio({ receive: e.currentTarget.checked })} /><span>Play sound that other computers send here</span></label>
            {#each s?.audio ?? [] as a}
              <div class="w-row">
                <StatusDot tone="ok" />
                <span>{a.sending ? `Sending this computer's sound to ${a.peer}` : `Playing sound from ${a.peer}`}</span>
                <span class="w-sub">for {span(a.since)}{!a.sending && a.lost > 0 ? ` · ${((100 * a.lost) / Math.max(1, a.packets + a.lost)).toFixed(1)}% lost` : ""}</span>
              </div>
            {/each}
            {#if cfg.audio.send && !(s?.audio ?? []).some((a) => a.sending)}
              <p class="w-sub">{s?.running ? `Starts when ${otherName} is connected.` : "Starts when sharing is running."}</p>
            {/if}
          {/if}
        </div>

        <div class="w-card">
          <h3><Icon name="phone" size={16} /> Phones</h3>
          {#if !cfg?.phone.enabled}
            <p class="w-empty">Phone connections are off (Settings).</p>
          {:else}
            {#if !phones.length}
              <p class="w-empty">Install the wifishare app on your Android phone, then pick <b>{cfg.name}</b> there and compare the codes.</p>
            {/if}
            {#each phones as p}
              {@const live = s?.phones.find((x) => x.name === p.name)}
              <div class="w-item">
                <StatusDot tone={live ? "ok" : "off"} />
                <div class="w-grow">
                  <span class="w-name">{p.name}</span>
                  <div class="w-meta">{live ? `${live.addr} · for ${span(live.since)}${live.rtt ? ` · ${live.rtt} ms` : ""}` : "not connected"}</div>
                </div>
                {#if live}<button class="btn small" onclick={() => { st.page = "files"; st.filesPeer = p.name; }}>Browse</button>{/if}
                <button class="btn small ghost" onclick={() => forget(p.name, `The phone ${p.name}`)}>Forget</button>
              </div>
            {/each}
            <p class="w-sub">Files shared from a phone go to <span class="mono">{cfg.phone.inbox ?? st.info?.defaultInbox ?? "Downloads"}</span>.</p>
          {/if}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .modes { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .mode { display: flex; align-items: center; gap: 14px; text-align: left; padding: 14px 16px; border-radius: 12px; border: 1px solid var(--line); background: var(--panel); position: relative; transition: border-color 0.1s, box-shadow 0.1s; }
  .mode:hover { border-color: var(--muted-2); }
  .mode.on { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  .mic { width: 40px; height: 40px; border-radius: 10px; display: grid; place-items: center; background: var(--chip); color: var(--text-2); flex: none; }
  .mode.on .mic { background: var(--accent); color: white; }
  :global(:root[data-theme="dark"]) .mode.on .mic { color: #042f2e; }
  .mt { display: flex; flex-direction: column; gap: 2px; }
  .mt b { font-size: 14.5px; }
  .mt span { color: var(--muted); font-size: 12.5px; }
  .tick { position: absolute; top: 10px; right: 10px; width: 20px; height: 20px; border-radius: 50%; background: var(--accent); color: white; display: grid; place-items: center; }
  .hero p { margin: 0; color: var(--text-2); line-height: 1.55; }
  .hero ul { margin: 0; padding-left: 20px; color: var(--text-2); line-height: 1.7; }
  .big { display: flex; align-items: center; gap: 10px; font-size: 16px; }
  .big + .w-sub { margin: 0; line-height: 1.5; }
  .side { width: 96px; height: 30px; padding: 4px 26px 4px 10px; font-size: 12.5px; background-position: right 8px center; }
  .bytarget { margin-top: 6px; }
  .bytarget .w-sub { white-space: nowrap; }
  .bytarget input { flex: 1; }
  .ellip { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .xfer { display: flex; flex-direction: column; gap: 4px; }
  .ind { padding-left: 24px; }
  p.w-sub, p.w-empty { margin: 0; }
</style>
