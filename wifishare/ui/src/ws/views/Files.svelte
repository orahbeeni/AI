<script lang="ts">
  // This computer's folders on the left, the other computer's shared folders on the right,
  // buttons to copy between them, and the copies in progress below.
  import Icon from "../../mutagen/components/Icon.svelte";
  import { bytes } from "../../mutagen/lib/format";
  import { errText } from "../../mutagen/lib/state.svelte";
  import { ws } from "../api";
  import FileList from "../components/FileList.svelte";
  import FoldersDialog from "../components/FoldersDialog.svelte";
  import { act, st } from "../state.svelte";
  import type { Item } from "../types";

  let hidden = $state(false);
  const visible = (items: Item[]) => (hidden ? items : items.filter((i) => !i.name.startsWith(".")));

  // ---- this computer ----
  let ldir = $state("");
  let lparent = $state<string | null>(null);
  let lpath = $state("");
  let litems = $state<Item[]>([]);
  let lerr = $state<string | null>(null);
  let lsel = $state(new Set<string>());
  let lnew = $state<string | null>(null);
  const sep = $derived(st.info?.os === "windows" ? "\\" : "/");

  async function lgo(dir: string | null) {
    try {
      const r = await ws.localList(dir);
      ldir = r.dir;
      lpath = r.dir;
      lparent = r.parent;
      litems = r.items;
      lerr = null;
      if (dir !== ldir) lsel = new Set();
      else lsel = new Set([...lsel].filter((n) => r.items.some((i) => i.name === n)));
    } catch (e) {
      lerr = errText(e);
    }
  }
  const ljoin = (name: string) => (ldir.endsWith(sep) ? ldir + name : ldir + sep + name);

  // ---- the other computer ----
  const s = $derived(st.status);
  const peers = $derived.by(() => {
    const list: string[] = [];
    if (st.config?.mode === "client" && s?.link.state === "connected") list.push(s.link.server);
    if (st.config?.mode === "server") list.push(...(s?.clients ?? []).map((c) => c.name));
    list.push(...(s?.phones ?? []).map((p) => p.name));
    return list;
  });
  let peer = $state<string | null>(null);
  let share = $state<string | null>(null);
  let rdir = $state("");
  let ritems = $state<Item[]>([]);
  let writable = $state<Record<string, boolean>>({});
  let rerr = $state<string | null>(null);
  let rloading = $state(false);
  let rsel = $state(new Set<string>());
  let rnew = $state<string | null>(null);
  const canWrite = $derived(!!share && !!writable[share]);
  const ready = $derived(!!s?.filesReady && !!peer);

  $effect(() => {
    // Follow connections: pick a peer when one appears, drop one that left.
    const want = st.filesPeer && peers.includes(st.filesPeer) ? st.filesPeer : peer && peers.includes(peer) ? peer : (peers[0] ?? null);
    if (st.filesPeer && peers.includes(st.filesPeer)) st.filesPeer = null;
    if (want !== peer) peer = want;
  });

  // A new peer, or sharing (re)started: start again at its list of shared folders.
  let loadedFor = "";
  $effect(() => {
    const key = `${peer}|${!!s?.filesReady}`;
    if (key !== loadedFor) {
      loadedFor = key;
      rgo(null, "");
    }
  });

  let seq = 0;
  async function rgo(sh: string | null, dir: string) {
    share = sh;
    rdir = dir;
    rsel = new Set();
    await rload();
  }
  async function rload() {
    const my = ++seq;
    ritems = [];
    rerr = null;
    if (!peer || !s?.filesReady) return;
    rloading = true;
    try {
      if (share === null) {
        const shares = await ws.remoteShares(peer);
        if (my !== seq) return;
        writable = Object.fromEntries(shares.map((x) => [x.name, x.write]));
        ritems = shares.map((x) => ({ name: x.name, dir: true, size: 0 }));
      } else {
        const items = await ws.remoteList(peer, share, rdir);
        if (my !== seq) return;
        ritems = items;
      }
    } catch (e) {
      if (my === seq) rerr = errText(e);
    } finally {
      if (my === seq) rloading = false;
    }
  }
  const rjoin = (a: string, b: string) => (a ? `${a}/${b}` : b);
  function rup() {
    if (!share) return;
    if (!rdir) rgo(null, "");
    else rgo(share, rdir.includes("/") ? rdir.slice(0, rdir.lastIndexOf("/")) : "");
  }

  // ---- copying ----
  const sendWhy = $derived(
    !ready ? "Not connected to the other computer"
    : !share ? "Open one of the other computer's shared folders on the right first"
    : !canWrite ? "That shared folder is read-only. The other computer can allow adding files in \"Folders I share\""
    : null,
  );
  async function send() {
    if (!peer || !share || !lsel.size) return;
    await act(() => ws.upload(peer!, share!, rdir, [...lsel].map(ljoin)));
    lsel = new Set();
  }
  async function get() {
    if (!peer || !share || !rsel.size) return;
    await act(() => ws.download(peer!, share!, rdir, [...rsel], ldir));
    rsel = new Set();
  }

  // Refresh a pane when a copy into it finishes.
  const finished = new Set<number>((st.status?.jobs ?? []).filter((j) => j.state !== "running" && j.state !== "waiting").map((j) => j.id));
  $effect(() => {
    for (const j of s?.jobs ?? []) {
      if (j.state === "running" || j.state === "waiting" || finished.has(j.id)) continue;
      finished.add(j.id);
      if (j.kind === "download") lgo(ldir);
      else rload();
    }
  });

  async function mkLocal() {
    if (!lnew?.trim()) return;
    const name = lnew.trim();
    lnew = null;
    await act(() => ws.localMkdir(ldir, name));
    lgo(ldir);
  }
  async function mkRemote() {
    if (!rnew?.trim() || !peer || !share) return;
    const name = rnew.trim();
    rnew = null;
    await act(() => ws.remoteMkdir(peer!, share!, rjoin(rdir, name)));
    rload();
  }

  let folders = $state(false);
  const jobs = $derived([...(s?.jobs ?? [])].reverse());

  lgo(null);
</script>

<div class="files">
  <div class="bar">
    <span class="w-sub">Browse the other computer's shared folders and copy files in either direction.</span>
    <span class="w-grow"></span>
    <label class="w-check"><input type="checkbox" bind:checked={hidden} /> Show hidden files</label>
  </div>

  <div class="panes">
    <section class="pane">
      <header>
        <b>This computer</b>
        <span class="w-grow"></span>
        <button class="btn small ghost" onclick={() => (folders = true)}><Icon name="share" size={13} /> Folders I share</button>
      </header>
      <div class="nav">
        <button class="icon-btn" title="Up" disabled={!lparent} onclick={() => lgo(lparent)}><Icon name="up" size={15} /></button>
        <button class="icon-btn" title="Home" onclick={() => lgo(null)}><Icon name="home" size={15} /></button>
        <input class="path mono" bind:value={lpath} onkeydown={(e) => e.key === "Enter" && lgo(lpath.trim())} spellcheck="false" />
        <button class="icon-btn" title="Refresh" onclick={() => lgo(ldir)}><Icon name="refresh" size={15} /></button>
      </div>
      <div class="box">
        {#if lerr}<p class="err">{lerr}</p>
        {:else}<FileList items={visible(litems)} bind:selected={lsel} onopen={(n) => lgo(ljoin(n))} />{/if}
      </div>
      {#if lnew !== null}
        <div class="newf">
          <!-- svelte-ignore a11y_autofocus -->
          <input bind:value={lnew} placeholder="Name of the new folder" autofocus onkeydown={(e) => { if (e.key === "Enter") mkLocal(); if (e.key === "Escape") lnew = null; }} />
          <button class="btn small" disabled={!lnew.trim()} onclick={mkLocal}>Create</button>
          <button class="btn small ghost" onclick={() => (lnew = null)}>Cancel</button>
        </div>
      {/if}
      <footer>
        <button class="btn primary" disabled={!lsel.size || !!sendWhy} title={!lsel.size ? "Select files or folders here first" : (sendWhy ?? "")} onclick={send}>
          <Icon name="upload" size={14} /> {peer && !sendWhy ? `Send to ${peer}` : "Send"}{lsel.size > 1 ? ` (${lsel.size})` : ""}
        </button>
        <button class="btn" onclick={() => (lnew = "")}><Icon name="plus" size={14} /> New folder</button>
      </footer>
    </section>

    <section class="pane">
      <header>
        <b>The other computer</b>
        <span class="w-grow"></span>
        {#if peers.length > 1}
          <select class="peer" value={peer} onchange={(e) => (peer = e.currentTarget.value)}>
            {#each peers as p}<option value={p}>{p}</option>{/each}
          </select>
        {:else if peer}<span class="w-pill accent">{peer}</span>{/if}
      </header>
      <div class="nav">
        <button class="icon-btn" title="Up" disabled={!share || !ready} onclick={rup}><Icon name="up" size={15} /></button>
        <span class="place mono">{share === null ? "Shared folders" : rdir ? `${share}/${rdir}` : share}</span>
        <button class="icon-btn" title="Refresh" disabled={!ready} onclick={rload}><Icon name="refresh" size={15} /></button>
      </div>
      <div class="box">
        {#if !s?.filesReady}<p class="hint">Sharing is stopped. Start it (bottom left) to see the other computer's files.</p>
        {:else if !peer}<p class="hint">Not connected to the other computer yet.</p>
        {:else if rerr}<p class="err">{rerr}</p>
        {:else if rloading && !ritems.length}<p class="hint"><span class="w-spin"></span> Loading…</p>
        {:else}
          <FileList items={visible(ritems)} bind:selected={rsel} onopen={(n) => (share === null ? rgo(n, "") : rgo(share, rjoin(rdir, n)))}
            empty={share === null ? "The other computer shares no folders yet. It chooses them with \"Folders I share\"." : "This folder is empty."} />
        {/if}
      </div>
      {#if rnew !== null}
        <div class="newf">
          <!-- svelte-ignore a11y_autofocus -->
          <input bind:value={rnew} placeholder="Name of the new folder" autofocus onkeydown={(e) => { if (e.key === "Enter") mkRemote(); if (e.key === "Escape") rnew = null; }} />
          <button class="btn small" disabled={!rnew.trim()} onclick={mkRemote}>Create</button>
          <button class="btn small ghost" onclick={() => (rnew = null)}>Cancel</button>
        </div>
      {/if}
      <footer>
        <button class="btn primary" disabled={!ready || !share || !rsel.size}
          title={!share ? "Open a shared folder first" : !rsel.size ? "Select files or folders here first" : `Copy the selection into ${ldir}`} onclick={get}>
          <Icon name="download" size={14} /> Get{rsel.size > 1 ? ` (${rsel.size})` : ""}
        </button>
        <button class="btn" disabled={!ready || !canWrite} title={share && !canWrite ? "This folder is shared read-only" : ""} onclick={() => (rnew = "")}><Icon name="plus" size={14} /> New folder</button>
      </footer>
    </section>
  </div>

  {#if jobs.length}
    <section class="jobs">
      <header>
        <b>Copies</b>
        <span class="w-grow"></span>
        {#if jobs.some((j) => j.state !== "running" && j.state !== "waiting")}
          <button class="btn small ghost" onclick={() => act(ws.jobsClear)}>Clear finished</button>
        {/if}
      </header>
      <div class="jlist">
        {#each jobs as j (j.id)}
          {@const live = j.state === "running" || j.state === "waiting"}
          <div class="job">
            <Icon name={j.kind === "download" ? "download" : "upload"} size={15} />
            <div class="w-grow">
              <div class="w-row">
                <b class="jt">{j.kind === "download" ? (live ? "Getting" : "Got") : live ? "Sending" : "Sent"} {j.what} {j.kind === "download" ? "from" : "to"} {j.peer}</b>
                <span class="w-grow"></span>
                {#if live}<span class="w-sub">{bytes(j.done)} of {bytes(j.total)}</span>{/if}
              </div>
              {#if live}<div class="w-bar"><span style="width:{j.total ? (100 * j.done) / j.total : 0}%"></span></div>{/if}
              {#if j.state === "waiting"}<span class="warn small">Paused: {j.reason}. It carries on by itself when the other computer is back.</span>
              {:else if j.state === "done"}<span class="ok small">Finished, {bytes(j.total)}</span>
              {:else if j.state === "failed"}<span class="bad small">{j.reason}</span>
              {:else if j.state === "cancelled"}<span class="w-sub">Cancelled</span>{/if}
            </div>
            {#if live}<button class="btn small ghost" onclick={() => act(() => ws.jobCancel(j.id))}>Cancel</button>
            {:else if j.state === "done" && j.kind === "download"}<button class="btn small ghost" onclick={() => act(() => ws.openFolder(j.place))}>Show</button>{/if}
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>

{#if folders}<FoldersDialog dir={ldir} onclose={() => (folders = false)} />{/if}

<style>
  .files { display: flex; flex-direction: column; height: 100%; padding: 14px 20px 18px; gap: 10px; min-height: 0; }
  .bar { display: flex; align-items: center; gap: 10px; }
  .bar .w-check { padding: 0; align-items: center; font-size: 12.5px; color: var(--text-2); white-space: nowrap; }
  .panes { display: grid; grid-template-columns: 1fr 1fr; gap: 14px; flex: 1; min-height: 240px; }
  .pane { display: flex; flex-direction: column; background: var(--panel); border: 1px solid var(--line); border-radius: 12px; min-height: 0; min-width: 0; overflow: hidden; }
  .pane header, .jobs header { display: flex; align-items: center; gap: 8px; padding: 10px 12px 6px; min-height: 42px; }
  .pane header b, .jobs header b { font-size: 13.5px; }
  .nav { display: flex; align-items: center; gap: 4px; padding: 0 10px 8px; border-bottom: 1px solid var(--line); }
  .path { height: 30px !important; font-size: 12px; padding: 4px 8px !important; }
  .place { flex: 1; font-size: 12px; color: var(--text-2); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; padding: 6px 4px; }
  .peer { width: auto; height: 28px; padding: 2px 28px 2px 8px; font-size: 12.5px; }
  .box { flex: 1; min-height: 0; display: flex; flex-direction: column; background: var(--panel-2); }
  .hint { color: var(--muted); padding: 12px; margin: 0; display: flex; gap: 8px; align-items: center; }
  .err { color: var(--err); padding: 12px; margin: 0; }
  .newf { display: flex; gap: 6px; padding: 8px 10px 0; border-top: 1px solid var(--line); }
  .newf input { height: 30px !important; }
  footer { display: flex; gap: 8px; padding: 10px; border-top: 1px solid var(--line); }
  .jobs { background: var(--panel); border: 1px solid var(--line); border-radius: 12px; max-height: 210px; display: flex; flex-direction: column; min-height: 0; }
  .jlist { overflow: auto; padding: 0 12px 10px; display: flex; flex-direction: column; gap: 8px; }
  .job { display: flex; gap: 10px; align-items: flex-start; }
  .job > :global(.icon) { margin-top: 2px; color: var(--muted); }
  .job .w-grow { display: flex; flex-direction: column; gap: 4px; }
  .jt { font-weight: 600; font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .small { font-size: 12px; }
  .ok { color: var(--ok); }
  .warn { color: var(--warn); }
  .bad { color: var(--err); }
</style>
