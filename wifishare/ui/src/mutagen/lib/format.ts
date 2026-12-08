import type { Endpoint, ForwardEndpoint, ForwardSession, SyncSession } from "./types";

export type Tone = "ok" | "busy" | "warn" | "error" | "paused" | "off";

const SYNC_STATUS: Record<string, [string, Tone]> = {
  disconnected: ["Disconnected", "error"],
  "halted-on-root-emptied": ["Halted: one side was emptied", "error"],
  "halted-on-root-deletion": ["Halted: a root was deleted", "error"],
  "halted-on-root-type-change": ["Halted: a root changed type", "error"],
  "connecting-alpha": ["Connecting to alpha", "busy"],
  "connecting-beta": ["Connecting to beta", "busy"],
  watching: ["Watching for changes", "ok"],
  scanning: ["Scanning files", "busy"],
  "waiting-for-rescan": ["Waiting to rescan", "warn"],
  reconciling: ["Reconciling changes", "busy"],
  "staging-alpha": ["Staging files on alpha", "busy"],
  "staging-beta": ["Staging files on beta", "busy"],
  transitioning: ["Applying changes", "busy"],
  saving: ["Saving archive", "busy"],
};

const FORWARD_STATUS: Record<string, [string, Tone]> = {
  disconnected: ["Disconnected", "error"],
  "connecting-source": ["Connecting to source", "busy"],
  "connecting-destination": ["Connecting to destination", "busy"],
  forwarding: ["Forwarding", "ok"],
};

export function problemCount(s: SyncSession) {
  return (["alpha", "beta"] as const).reduce(
    (n, side) => n + (s[side].scanProblems?.length ?? 0) + (s[side].transitionProblems?.length ?? 0),
    0,
  );
}

/** Status words and colour for a sync session, taking pausing, conflicts and errors into account. */
export function syncStatus(s: SyncSession): { label: string; tone: Tone; detail?: string } {
  if (s.paused) return { label: "Paused", tone: "paused" };
  const [label, base] = SYNC_STATUS[s.status] ?? [s.status, "warn" as Tone];
  if (s.lastError) return { label, tone: "error", detail: s.lastError };
  if (base === "ok" && ((s.conflicts?.length ?? 0) > 0 || problemCount(s) > 0)) return { label, tone: "warn" };
  return { label, tone: base };
}

export function forwardStatus(s: ForwardSession): { label: string; tone: Tone; detail?: string } {
  if (s.paused) return { label: "Paused", tone: "paused" };
  const [label, tone] = FORWARD_STATUS[s.status] ?? [s.status, "warn" as Tone];
  if (s.lastError) return { label, tone: "error", detail: s.lastError };
  return { label, tone };
}

export function needsAttention(s: SyncSession) {
  const t = syncStatus(s).tone;
  return t === "error" || t === "warn";
}

export function sessionName(s: { name?: string; identifier: string }) {
  return s.name || shortId(s.identifier);
}

export function shortId(id: string) {
  const [prefix, rest] = id.split("_");
  return rest ? `${prefix}_${rest.slice(0, 8)}…` : id.slice(0, 12);
}

/** The URL Mutagen accepts for a sync endpoint, rebuilt from its JSON. */
export function syncUrl(e: Endpoint) {
  const user = e.user ? `${e.user}@` : "";
  if (e.protocol === "ssh") return `${user}${e.host}${e.port ? `:${e.port}` : ""}:${e.path}`;
  if (e.protocol === "docker") return `docker://${user}${e.host}${e.path.startsWith("/") ? "" : "/"}${e.path}`;
  return e.path;
}

export function forwardUrl(e: ForwardEndpoint) {
  const user = e.user ? `${e.user}@` : "";
  if (e.protocol === "ssh") return `${user}${e.host}${e.port ? `:${e.port}` : ""}:${e.endpoint}`;
  if (e.protocol === "docker") return `docker://${user}${e.host}:${e.endpoint}`;
  return e.endpoint;
}

export function endpointWhere(e: { protocol: string; user?: string; host?: string }) {
  if (e.protocol === "local") return "This computer";
  if (e.protocol === "docker") return `Container ${e.host}`;
  return `${e.user ? e.user + "@" : ""}${e.host}`;
}

export function bytes(n?: number) {
  if (!n) return "0 B";
  const u = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  let v = n;
  while (v >= 1024 && i < u.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v < 10 && i > 0 ? v.toFixed(1) : Math.round(v)} ${u[i]}`;
}

export function count(n: number | undefined, word: string, plural = word + "s") {
  const v = n ?? 0;
  return `${v.toLocaleString()} ${v === 1 ? word : plural}`;
}

export function ago(iso: string | number) {
  const t = typeof iso === "number" ? iso : Date.parse(iso);
  if (!t) return "";
  const s = Math.round((Date.now() - t) / 1000);
  if (s < 45) return "just now";
  if (s < 3600) return `${Math.round(s / 60)} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  if (s < 86400 * 30) return `${Math.round(s / 86400)} d ago`;
  return new Date(t).toLocaleDateString();
}

export function time(ms: number) {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

export function labelsOf(s: { labels?: Record<string, string> }) {
  return Object.entries(s.labels ?? {})
    .filter(([k]) => k !== "io.mutagen.project")
    .map(([k, v]) => (v ? `${k}=${v}` : k));
}

let homeDir = "";
export function setHome(h: string | null | undefined) {
  homeDir = (h ?? "").replace(/[\\/]+$/, "");
}

/** Shows the home folder as ~ (display only). */
export function tilde(p: string) {
  if (homeDir && (p === homeDir || p.startsWith(homeDir + "/") || p.startsWith(homeDir + "\\"))) return "~" + p.slice(homeDir.length);
  return p;
}

/** A path cut down to its last parts when long: "…/projects/site/web". */
export function shortPath(p: string, max = 42) {
  const t = tilde(p);
  if (t.length <= max) return t;
  const sep = t.includes("/") ? "/" : "\\";
  const parts = t.split(sep);
  let out = parts.pop() ?? "";
  while (parts.length && out.length + parts[parts.length - 1].length + 1 <= max - 2) out = parts.pop() + sep + out;
  return "…" + sep + out;
}

export function basename(p: string) {
  return p.split(/[\\/]/).filter(Boolean).pop() ?? p;
}

export function dirname(p: string) {
  const parts = p.split(/([\\/])/);
  parts.splice(-2);
  return parts.join("") || p;
}

/** Joins a local endpoint path and a path inside it (Mutagen uses "/" inside sessions). */
export function joinLocal(root: string, rel: string) {
  if (!rel) return root;
  const sep = root.includes("\\") && !root.includes("/") ? "\\" : "/";
  return root.replace(/[\\/]+$/, "") + sep + rel.split("/").join(sep);
}
