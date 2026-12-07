<script lang="ts">
  // One endpoint of a new session, built from simple fields (local folder, SSH host, Docker container) or typed as a
  // raw Mutagen URL. The value is always the URL Mutagen takes.
  import { open } from "@tauri-apps/plugin-dialog";
  import { app } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let { value = $bindable(""), kind, label, hint }: { value: string; kind: "sync" | "forward"; label: string; hint?: string } = $props();

  type Where = "local" | "ssh" | "docker" | "url";
  let where: Where = $state("local");
  let user = $state("");
  let host = $state("");
  let port = $state("");
  let path = $state("");
  let fproto = $state("tcp");
  let faddr = $state("");
  let lastBuilt = "";

  // read an incoming value (a template, or editing a session) into the fields
  function parse(v: string) {
    let m: RegExpMatchArray | null;
    if ((m = v.match(/^docker:\/\/(?:([^@/]+)@)?([^/:]+)(.*)$/))) {
      where = "docker";
      user = m[1] ?? "";
      host = m[2];
      if (kind === "sync") path = m[3] || "/";
      else splitAddr(m[3].replace(/^:/, ""));
      return;
    }
    if (kind === "sync") {
      // user@host:path, host:port:path; a Windows drive "C:\" or a path with "/" before ":" is local
      if ((m = v.match(/^(?:([^@\s/]+)@)?([A-Za-z0-9._-]{2,}|\[[^\]]+\]):(?:(\d+):)?(.*)$/)) && !/^[A-Za-z]:[\\/]/.test(v)) {
        where = "ssh";
        user = m[1] ?? "";
        host = m[2];
        port = m[3] ?? "";
        path = m[4];
        return;
      }
      where = v ? "local" : where;
      path = v;
      return;
    }
    if ((m = v.match(/^(?:([^@\s]+)@)?([^:\s]+):(?:(\d+):)?((?:tcp[46]?|unix|npipe):.*)$/))) {
      where = "ssh";
      user = m[1] ?? "";
      host = m[2];
      port = m[3] ?? "";
      splitAddr(m[4]);
      return;
    }
    where = "local";
    splitAddr(v);
  }

  function splitAddr(a: string) {
    const m = a.match(/^(tcp[46]?|unix|npipe):(.*)$/);
    if (m) {
      fproto = m[1];
      faddr = m[2];
    } else if (a) {
      faddr = a;
    }
  }

  function build(): string {
    if (where === "url") return value;
    const u = user.trim() ? `${user.trim()}@` : "";
    const addr = `${fproto}:${faddr.trim()}`;
    if (kind === "sync") {
      if (where === "local") return path.trim();
      if (where === "ssh") return host.trim() ? `${u}${host.trim()}${port.trim() ? ":" + port.trim() : ""}:${path.trim()}` : "";
      return host.trim() ? `docker://${u}${host.trim()}${path.trim().startsWith("/") || path.trim().startsWith("~") ? "" : "/"}${path.trim()}` : "";
    }
    if (!faddr.trim()) return "";
    if (where === "local") return addr;
    if (where === "ssh") return host.trim() ? `${u}${host.trim()}${port.trim() ? ":" + port.trim() : ""}:${addr}` : "";
    return host.trim() ? `docker://${u}${host.trim()}:${addr}` : "";
  }

  $effect.pre(() => {
    if (value !== lastBuilt) {
      if (where !== "url") parse(value);
      lastBuilt = value;
    }
  });

  $effect(() => {
    const v = build();
    if (where !== "url" && v !== value) {
      lastBuilt = v;
      value = v;
    }
  });

  function pick(w: Where) {
    if (where === "url" && w !== "url") parse(value);
    where = w;
  }

  async function browse() {
    const picked = await open({ directory: true, multiple: false, defaultPath: path || undefined, title: `Choose the ${label.toLowerCase()} folder` });
    if (typeof picked === "string") path = picked;
  }

  const tabs: [Where, string, string][] = [
    ["local", "Local", "laptop"],
    ["ssh", "SSH", "server"],
    ["docker", "Docker", "box"],
    ["url", "URL", "link"],
  ];
  const recents = $derived((app.settings?.recentEndpoints ?? []).filter((e) => (kind === "forward") === /(tcp[46]?|unix|npipe):/.test(e)));
  const listId = `recent-${Math.random().toString(36).slice(2)}`;
</script>

<div class="ep">
  <div class="head">
    <span class="lab">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </div>
  <div class="seg">
    {#each tabs as [w, text, icon]}
      <button class:on={where === w} onclick={() => pick(w)} type="button"><Icon name={icon} size={14} /> {text}</button>
    {/each}
  </div>

  {#if where === "url"}
    <input class="mono" bind:value placeholder={kind === "sync" ? "/path, user@host:path, docker://container/path" : "tcp:localhost:8080, user@host:tcp:localhost:80"} list={listId} spellcheck="false" />
    <datalist id={listId}>{#each recents as r}<option value={r}></option>{/each}</datalist>
  {:else}
    <div class="grid">
      {#if where !== "local"}
        <label class="f" style="grid-column: span 2">{where === "docker" ? "Container" : "Host"}
          <input bind:value={host} placeholder={where === "docker" ? "container name or id" : "server.example.com or an ~/.ssh/config alias"} spellcheck="false" />
        </label>
        <label class="f">User <input bind:value={user} placeholder="optional" spellcheck="false" /></label>
        {#if where === "ssh"}<label class="f">Port <input bind:value={port} placeholder="22" inputmode="numeric" /></label>{/if}
      {/if}
      {#if kind === "sync"}
        <label class="f" style="grid-column: 1 / -1">{where === "local" ? "Folder" : "Path"}
          <div class="pathrow">
            <input class="mono" bind:value={path} placeholder={where === "local" ? (app.env?.os === "windows" ? "C:\\Users\\me\\project" : "/home/me/project") : where === "ssh" ? "~/project or /srv/app" : "/app"} spellcheck="false" />
            {#if where === "local"}<button class="btn" type="button" onclick={browse}><Icon name="folder" size={14} /> Browse…</button>{/if}
          </div>
        </label>
      {:else}
        <label class="f">Type
          <select bind:value={fproto}>
            <option value="tcp">TCP</option><option value="tcp4">TCP (IPv4)</option><option value="tcp6">TCP (IPv6)</option>
            <option value="unix">Unix socket</option>{#if app.env?.os === "windows" || where !== "local"}<option value="npipe">Named pipe</option>{/if}
          </select>
        </label>
        <label class="f" style="grid-column: span 3">{fproto.startsWith("tcp") ? "Address" : "Path"}
          <input class="mono" bind:value={faddr} placeholder={fproto.startsWith("tcp") ? "localhost:8080 (or :8080)" : fproto === "unix" ? "/var/run/docker.sock" : "\\\\.\\pipe\\name"} spellcheck="false" />
        </label>
      {/if}
    </div>
  {/if}
  {#if value}<div class="url mono" title="The Mutagen URL"><Icon name="link" size={12} /> {value}</div>{/if}
</div>

<style>
  .ep { border: 1px solid var(--line); border-radius: 12px; padding: 12px; background: var(--panel-2); display: flex; flex-direction: column; gap: 10px; }
  .head { display: flex; align-items: baseline; gap: 8px; }
  .lab { font-weight: 650; }
  .hint { color: var(--muted); font-size: 12px; }
  .seg { display: flex; gap: 4px; background: var(--field); border: 1px solid var(--line); border-radius: 9px; padding: 3px; width: fit-content; }
  .seg button { border: 0; background: none; padding: 5px 10px; white-space: nowrap; border-radius: 6px; color: var(--text-2); display: inline-flex; gap: 6px; align-items: center; font-size: 12.5px; }
  .seg button.on { background: var(--panel); color: var(--text); box-shadow: var(--shadow); font-weight: 600; }
  .grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 8px; }
  .f { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: var(--muted); }
  .pathrow { display: flex; gap: 6px; }
  .pathrow input { flex: 1; }
  .url { font-size: 11.5px; color: var(--muted); display: flex; gap: 6px; align-items: center; word-break: break-all; }
</style>
