<script lang="ts">
  // This computer's monitors in the middle, each client beside the edge it sits on, all at one
  // scale so relative sizes stay true. Drag a computer to another edge to move it there.
  import Icon from "../../mutagen/components/Icon.svelte";
  import StatusDot from "../../mutagen/components/StatusDot.svelte";
  import { ws } from "../api";
  import { act, sideLabel, span, st } from "../state.svelte";
  import type { Screen, Side } from "../types";

  interface Machine { name: string; screen: Screen; connected: boolean; active: boolean }
  interface Placed { m: Machine; side: Side; x: number; y: number; w: number; h: number }

  const GAP = 14;
  const PAD = 18;
  const SIDES: Side[] = ["left", "right", "top", "bottom"];

  let W = $state(800);
  const H = 300;

  const s = $derived(st.status);
  const cfg = $derived(st.config);
  const clientPeers = $derived((s?.peers ?? []).filter((p) => p.role === "client"));

  function bbox(sc: Screen) {
    const m = sc.monitors;
    if (!m.length) return { x: 0, y: 0, w: 1920, h: 1080 };
    const x0 = Math.min(...m.map((r) => r.x)), y0 = Math.min(...m.map((r) => r.y));
    const x1 = Math.max(...m.map((r) => r.x + r.w)), y1 = Math.max(...m.map((r) => r.y + r.h));
    return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
  }

  function sideOf(name: string): Side {
    const live = s?.clients.find((c) => c.name.toLowerCase() === name.toLowerCase());
    if (live) return live.side;
    return cfg?.server.clients.find((c) => c.name.toLowerCase() === name.toLowerCase())?.side ?? cfg?.server.default_side ?? "right";
  }

  const me: Machine = $derived({ name: cfg?.name ?? "this computer", screen: s?.localScreen ?? st.info?.screen ?? { monitors: [] }, connected: true, active: false });

  const clients = $derived.by(() => {
    const list: { m: Machine; side: Side }[] = clientPeers.map((p) => {
      const live = s?.clients.find((c) => c.name.toLowerCase() === p.name.toLowerCase());
      return {
        m: { name: p.name, screen: live?.screen ?? { monitors: [{ x: 0, y: 0, w: 1920, h: 1080 }] }, connected: !!live, active: s?.active === p.name },
        side: live?.side ?? sideOf(p.name),
      };
    });
    // Connected machines that are not (or no longer) in the peers file still get drawn.
    for (const c of s?.clients ?? []) {
      if (!list.some((x) => x.m.name.toLowerCase() === c.name.toLowerCase()))
        list.push({ m: { name: c.name, screen: c.screen, connected: true, active: s?.active === c.name }, side: c.side });
    }
    return list;
  });

  const layout = $derived.by(() => {
    const size = (sc: Screen) => { const b = bbox(sc); return { w: Math.max(1, b.w), h: Math.max(1, b.h) }; };
    const extent = (side: Side) =>
      clients.filter((c) => c.side === side).reduce((acc, c) => {
        const z = size(c.m.screen);
        return side === "left" || side === "right" ? { w: Math.max(acc.w, z.w), h: acc.h + z.h } : { w: acc.w + z.w, h: Math.max(acc.h, z.h) };
      }, { w: 0, h: 0 });
    const sv = size(me.screen);
    const l = extent("left"), r = extent("right"), t = extent("top"), b = extent("bottom");
    const gx = GAP * (+(l.w > 0) + +(r.w > 0)), gy = GAP * (+(t.h > 0) + +(b.h > 0));
    const fitW = (W - 2 * PAD - gx) / (l.w + Math.max(sv.w, t.w, b.w) + r.w);
    const fitH = (H - 2 * PAD - 18 - gy) / (t.h + Math.max(sv.h, l.h, r.h) + b.h);
    const k = Math.min(fitW, fitH, 0.11);
    const total = { w: (l.w + sv.w + r.w) * k + gx, h: (t.h + sv.h + b.h) * k + gy };
    const ox = W / 2 - total.w / 2, oy = H / 2 - total.h / 2 - 6;
    const srv = { x: ox + l.w * k + (l.w > 0 ? GAP : 0), y: oy + t.h * k + (t.h > 0 ? GAP : 0), w: sv.w * k, h: sv.h * k };
    const placed: Placed[] = [];
    for (const side of SIDES) {
      const on = clients.filter((c) => c.side === side);
      const along = on.map((c) => size(c.m.screen)).reduce((n, z) => n + (side === "left" || side === "right" ? z.h : z.w), 0) * k + GAP * Math.max(0, on.length - 1);
      let cur = side === "left" || side === "right" ? srv.y + srv.h / 2 - along / 2 : srv.x + srv.w / 2 - along / 2;
      for (const c of on) {
        const z = size(c.m.screen);
        const w = z.w * k, h = z.h * k;
        const x = side === "left" ? srv.x - GAP - w : side === "right" ? srv.x + srv.w + GAP : cur;
        const y = side === "top" ? srv.y - GAP - h : side === "bottom" ? srv.y + srv.h + GAP : cur;
        cur += (side === "left" || side === "right" ? h : w) + GAP;
        placed.push({ m: c.m, side, x, y, w, h });
      }
    }
    return { k, srv, placed };
  });

  /** Monitor rectangles of a machine drawn into a box at scale k. */
  function monitors(sc: Screen, x: number, y: number, k: number) {
    const b = bbox(sc);
    const ms = sc.monitors.length ? sc.monitors : [{ x: 0, y: 0, w: 1920, h: 1080 }];
    return ms.map((r) => ({ x: x + (r.x - b.x) * k + 1, y: y + (r.y - b.y) * k + 1, w: Math.max(2, r.w * k - 2), h: Math.max(2, r.h * k - 2) }));
  }

  let drag = $state<{ name: string; dx: number; dy: number; sx: number; sy: number } | null>(null);

  function sideAt(px: number, py: number): Side {
    const sr = layout.srv;
    const nx = (px - (sr.x + sr.w / 2)) / Math.max(1, sr.w), ny = (py - (sr.y + sr.h / 2)) / Math.max(1, sr.h);
    if (Math.abs(nx) >= Math.abs(ny)) return nx < 0 ? "left" : "right";
    return ny < 0 ? "top" : "bottom";
  }

  const target = $derived.by(() => {
    if (!drag) return null;
    const p = layout.placed.find((x) => x.m.name === drag!.name);
    if (!p) return null;
    return sideAt(p.x + p.w / 2 + drag.dx, p.y + p.h / 2 + drag.dy);
  });

  function down(e: PointerEvent, name: string) {
    (e.currentTarget as Element).setPointerCapture(e.pointerId);
    drag = { name, dx: 0, dy: 0, sx: e.clientX, sy: e.clientY };
  }
  function move(e: PointerEvent) {
    if (drag) drag = { ...drag, dx: e.clientX - drag.sx, dy: e.clientY - drag.sy };
  }
  async function up() {
    if (!drag) return;
    const p = layout.placed.find((x) => x.m.name === drag!.name);
    const t = target;
    const name = drag.name;
    drag = null;
    if (p && t && t !== p.side) await moveTo(name, t);
  }
  async function moveTo(name: string, side: Side) {
    const c = await act(() => ws.moveClient(name, side));
    if (c) st.config = c;
  }

  function edge(side: Side) {
    const r = layout.srv;
    if (side === "left") return { x1: r.x, y1: r.y, x2: r.x, y2: r.y + r.h };
    if (side === "right") return { x1: r.x + r.w, y1: r.y, x2: r.x + r.w, y2: r.y + r.h };
    if (side === "top") return { x1: r.x, y1: r.y, x2: r.x + r.w, y2: r.y };
    return { x1: r.x, y1: r.y + r.h, x2: r.x + r.w, y2: r.y + r.h };
  }
</script>

<div class="w-page">
  <div class="w-card">
    <h3><Icon name="screens" size={16} /> Arrangement <span class="w-sub w-right">Drag a computer to the edge of this screen where it physically sits.</span></h3>
    <div class="canvas" bind:clientWidth={W}>
      <svg width={W} height={H} role="img" aria-label="Screen arrangement" onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)}>
        {#each monitors(me.screen, layout.srv.x, layout.srv.y, layout.k) as r}
          <rect class="mon me" x={r.x} y={r.y} width={r.w} height={r.h} rx="4" />
        {/each}
        <text class="lbl strong" x={layout.srv.x + layout.srv.w / 2} y={layout.srv.y + layout.srv.h / 2}>{me.name}</text>
        <text class="cap" x={layout.srv.x + layout.srv.w / 2} y={layout.srv.y + layout.srv.h + 15}>this computer</text>
        {#if target}{@const e = edge(target)}<line class="edge" {...e} />{/if}
        {#each layout.placed as p (p.m.name)}
          {@const dx = drag?.name === p.m.name ? drag.dx : 0}
          {@const dy = drag?.name === p.m.name ? drag.dy : 0}
          {@const tw = p.m.name.length * 7.4 + 18}
          <g class="client" class:dragging={drag?.name === p.m.name} class:active={p.m.active} class:off={!p.m.connected}
            transform="translate({dx} {dy})" onpointerdown={(e) => down(e, p.m.name)} role="button" tabindex="-1" aria-label={p.m.name}>
            {#if p.m.screen.monitors.length > 1}<rect class="grp" x={p.x - 4} y={p.y - 4} width={p.w + 8} height={p.h + 8} rx="7" />{/if}
            {#each monitors(p.m.screen, p.x, p.y, layout.k) as r}
              <rect class="mon" x={r.x} y={r.y} width={r.w} height={r.h} rx="4" />
            {/each}
            <rect class="tag" x={p.x + p.w / 2 - tw / 2} y={p.y + p.h / 2 - 11} width={tw} height="22" rx="11" />
            <text class="lbl strong" x={p.x + p.w / 2} y={p.y + p.h / 2}>{p.m.name}</text>
            {#if p.m.active}<circle class="cur" cx={p.x + p.w - 9} cy={p.y + 9} r="4" />{/if}
          </g>
        {/each}
        {#if !layout.placed.length}
          <text class="cap" x={W / 2} y={H - 14}>Paired computers appear here</text>
        {/if}
      </svg>
    </div>
  </div>

  <div class="w-card">
    <h3><Icon name="monitor" size={16} /> Computers</h3>
    {#if !clientPeers.length}
      <p class="w-empty">No computers paired yet. On the other computer, open wifishare, choose <b>Be controlled</b> and pick <b>{cfg?.name}</b>.</p>
    {/if}
    {#each clientPeers as p}
      {@const live = s?.clients.find((c) => c.name.toLowerCase() === p.name.toLowerCase())}
      <div class="w-item">
        <StatusDot tone={live ? "ok" : "off"} />
        <div class="w-grow">
          <span class="w-name">{p.name}</span>
          <div class="w-meta">{live ? `${live.os} · ${live.screen.monitors.length} monitor${live.screen.monitors.length === 1 ? "" : "s"} · connected for ${span(live.since)}` : "not connected"}</div>
        </div>
        <div class="seg">
          {#each SIDES as sd}
            <button class:on={sideOf(p.name) === sd} onclick={() => moveTo(p.name, sd)}>{sideLabel[sd]}</button>
          {/each}
        </div>
      </div>
    {/each}
    <p class="w-sub">Pointer speed per computer and Cmd/Ctrl swapping are in Settings.</p>
  </div>
</div>

<style>
  .canvas { border-radius: 10px; background: var(--panel-2); border: 1px solid var(--line); overflow: hidden; }
  svg { display: block; touch-action: none; }
  .mon { fill: var(--chip); stroke: var(--line-2); stroke-width: 1; }
  .mon.me { fill: var(--panel); stroke: var(--accent); stroke-width: 1.5; }
  .client { cursor: grab; }
  .client.dragging { cursor: grabbing; opacity: 0.85; }
  .client.off .mon { fill: none; stroke-dasharray: 4 3; }
  .client.off .lbl { fill: var(--muted); }
  .client.active .mon { fill: var(--accent-soft); stroke: var(--accent); stroke-width: 2.5; }
  .grp { fill: none; stroke: var(--line-2); stroke-width: 1; stroke-dasharray: 3 3; }
  .tag { fill: var(--panel); stroke: var(--line); stroke-width: 1; pointer-events: none; }
  .client.active .tag { stroke: var(--accent); }
  .lbl { fill: var(--text); font-size: 12.5px; text-anchor: middle; dominant-baseline: middle; pointer-events: none; }
  .lbl.strong { font-weight: 650; }
  .cap { fill: var(--muted); font-size: 11px; text-anchor: middle; }
  .edge { stroke: var(--accent); stroke-width: 4; stroke-linecap: round; }
  .cur { fill: var(--accent); }
  .seg { display: flex; gap: 2px; background: var(--field); border: 1px solid var(--line); border-radius: 9px; padding: 3px; }
  .seg button { border: 0; background: none; padding: 3px 10px; border-radius: 6px; color: var(--text-2); font-size: 12.5px; }
  .seg button.on { background: var(--accent); color: white; font-weight: 600; }
  :global(:root[data-theme="dark"]) .seg button.on { color: #042f2e; }
</style>
