<script lang="ts">
  // Ctrl/Cmd+K: every action in the app, plus each session's own actions, by typing.
  import { api } from "../lib/api";
  import { sessionName } from "../lib/format";
  import { app, daemonAction, go, openCreate, sessionAction, type View } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  interface Cmd {
    title: string;
    hint?: string;
    icon: string;
    run: () => void;
  }

  let q = $state("");
  let idx = $state(0);
  let input: HTMLInputElement | undefined = $state();
  $effect(() => input?.focus());

  const cmds = $derived.by(() => {
    const c: Cmd[] = [
      { title: "New sync session", icon: "sync", run: () => openCreate("sync") },
      { title: "New forwarding session", icon: "forward", run: () => openCreate("forward") },
      { title: "Flush all sync sessions", icon: "flush", run: () => sessionAction("sync", "flush", "all") },
      { title: "Pause all sync sessions", icon: "pause", run: () => sessionAction("sync", "pause", "all") },
      { title: "Resume all sync sessions", icon: "play", run: () => sessionAction("sync", "resume", "all") },
      { title: "Pause all forwards", icon: "pause", run: () => sessionAction("forward", "pause", "all") },
      { title: "Resume all forwards", icon: "play", run: () => sessionAction("forward", "resume", "all") },
      { title: "Start daemon", icon: "play", run: () => daemonAction("start") },
      { title: "Stop daemon", icon: "power", run: () => daemonAction("stop") },
      { title: "Restart daemon", icon: "reset", run: () => daemonAction("restart") },
      { title: "Refresh now", icon: "reset", run: () => api.refresh() },
      { title: "Run a Mutagen command…", icon: "terminal", run: () => go("activity") },
      { title: "Install or update Mutagen", icon: "download", run: () => go("setup") },
      { title: "Edit global configuration", icon: "config", run: () => go("config") },
      { title: "Quit Mutagen GUI", icon: "power", run: () => api.quit() },
    ];
    const views: [View, string, string][] = [
      ["overview", "Overview", "overview"], ["sync", "Sync sessions", "sync"], ["forward", "Forwarding", "forward"],
      ["projects", "Projects", "projects"], ["config", "Configuration", "config"], ["activity", "Activity", "activity"], ["setup", "Setup", "setup"],
    ];
    for (const [v, t, i] of views) c.push({ title: `Go to ${t}`, icon: i, run: () => go(v) });
    for (const s of app.snap?.sync ?? []) {
      const n = sessionName(s);
      c.push({ title: `Open ${n}`, hint: "sync", icon: "sync", run: () => { app.selectedSync = s.identifier; go("sync"); } });
      c.push({ title: `Flush ${n}`, hint: "sync", icon: "flush", run: () => sessionAction("sync", "flush", [s.identifier], [n]) });
      c.push(s.paused
        ? { title: `Resume ${n}`, hint: "sync", icon: "play", run: () => sessionAction("sync", "resume", [s.identifier], [n]) }
        : { title: `Pause ${n}`, hint: "sync", icon: "pause", run: () => sessionAction("sync", "pause", [s.identifier], [n]) });
      c.push({ title: `Terminate ${n}`, hint: "sync", icon: "trash", run: () => sessionAction("sync", "terminate", [s.identifier], [n]) });
    }
    for (const s of app.snap?.forward ?? []) {
      const n = sessionName(s);
      c.push({ title: `Open ${n}`, hint: "forward", icon: "forward", run: () => { app.selectedForward = s.identifier; go("forward"); } });
      c.push(s.paused
        ? { title: `Resume ${n}`, hint: "forward", icon: "play", run: () => sessionAction("forward", "resume", [s.identifier], [n]) }
        : { title: `Pause ${n}`, hint: "forward", icon: "pause", run: () => sessionAction("forward", "pause", [s.identifier], [n]) });
      c.push({ title: `Terminate ${n}`, hint: "forward", icon: "trash", run: () => sessionAction("forward", "terminate", [s.identifier], [n]) });
    }
    return c;
  });

  const shown = $derived.by(() => {
    const words = q.toLowerCase().split(/\s+/).filter(Boolean);
    return cmds.filter((c) => words.every((w) => (c.title + " " + (c.hint ?? "")).toLowerCase().includes(w))).slice(0, 60);
  });

  $effect(() => {
    q;
    idx = 0;
  });

  function run(c: Cmd) {
    app.palette = false;
    c.run();
  }

  function key(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      idx = Math.min(shown.length - 1, idx + 1);
      e.preventDefault();
    } else if (e.key === "ArrowUp") {
      idx = Math.max(0, idx - 1);
      e.preventDefault();
    } else if (e.key === "Enter" && shown[idx]) {
      // cancelling the keydown also cancels its keypress, which WebKit would otherwise deliver to a button the
      // command focuses (a confirmation's OK button)
      e.preventDefault();
      run(shown[idx]);
    } else if (e.key === "Escape") {
      app.palette = false;
    }
  }
</script>

<div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && (app.palette = false)}>
  <div class="pal" role="dialog" aria-label="Commands">
    <div class="search"><Icon name="search" /><input bind:this={input} bind:value={q} onkeydown={key} placeholder="Type a command or a session name…" spellcheck="false" /></div>
    <div class="items">
      {#each shown as c, i}
        <button class:on={i === idx} onmouseenter={() => (idx = i)} onclick={() => run(c)}>
          <Icon name={c.icon} size={15} /> <span>{c.title}</span>{#if c.hint}<span class="hint">{c.hint}</span>{/if}
        </button>
      {:else}
        <div class="none">No matching command.</div>
      {/each}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(10 12 20 / 0.35); z-index: 70; display: flex; justify-content: center; padding-top: 12vh; }
  .pal { width: min(600px, calc(100vw - 40px)); background: var(--panel); border: 1px solid var(--line); border-radius: 14px; box-shadow: var(--shadow-lg); overflow: hidden; height: fit-content; }
  .search { display: flex; align-items: center; gap: 10px; padding: 12px 14px; border-bottom: 1px solid var(--line); color: var(--muted); }
  .search input { flex: 1; border: 0 !important; background: none !important; box-shadow: none !important; font-size: 15px; padding: 2px !important; color: var(--text); }
  .items { max-height: 50vh; overflow: auto; padding: 6px; }
  .items button { display: flex; gap: 10px; align-items: center; width: 100%; border: 0; background: none; padding: 8px 10px; border-radius: 8px; text-align: left; }
  .items button.on { background: var(--accent-soft); color: var(--accent); }
  .items span { flex: 1; }
  .items .hint { flex: none; font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .none { padding: 16px; color: var(--muted); text-align: center; }
</style>
