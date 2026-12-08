// App-wide state and the helpers every view uses (running commands, toasts, confirmations).
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { api } from "./api";
import { setHome } from "./format";
import { Term, looksLikePrompt } from "./term";
import type { CreateSpec, EnvInfo, Kind, LogEntry, Settings, Snapshot } from "./types";

export type View = "overview" | "sync" | "forward" | "projects" | "config" | "activity" | "setup";

export interface Job {
  id: number;
  title: string;
  term: Term;
  text: string;
  prompt: string;
  done: boolean;
  ok: boolean | null;
  code: number | null;
  /** The console window is showing. */
  open: boolean;
  /** The user asked to see it, or it needs them; don't auto-close on success. */
  pinned: boolean;
  /** No success toast. */
  quiet?: boolean;
  resolve: (r: { ok: boolean; output: string }) => void;
}

export interface Toast {
  id: number;
  kind: "ok" | "error" | "info";
  text: string;
  action?: { label: string; run: () => void };
}

export interface ConfirmReq {
  title: string;
  body: string;
  confirm: string;
  danger?: boolean;
  /** A word the user must type to confirm (for destructive bulk actions). */
  typeToConfirm?: string;
  /** When it opened (performance.now()), so the keypress that opened it can't also confirm it. */
  opened: number;
  resolve: (ok: boolean) => void;
}

export interface CreateReq {
  kind: Kind;
  spec?: Partial<CreateSpec>;
  /** Recreating this session: it is terminated once the new one is created. */
  replaces?: { id: string; name: string };
}

export const app = $state({
  view: "overview" as View,
  snap: null as Snapshot | null,
  env: null as EnvInfo | null,
  settings: null as Settings | null,
  selectedSync: null as string | null,
  selectedForward: null as string | null,
  create: null as CreateReq | null,
  jobs: [] as Job[],
  toasts: [] as Toast[],
  confirm: null as ConfirmReq | null,
  palette: false,
  activity: [] as LogEntry[],
  search: "",
  dark: false,
});

let toastId = 1;
export function toast(text: string, kind: Toast["kind"] = "info", action?: Toast["action"]) {
  const id = toastId++;
  app.toasts.push({ id, kind, text, action });
  setTimeout(() => dismissToast(id), kind === "error" ? 9000 : 4000);
}

export function dismissToast(id: number) {
  const i = app.toasts.findIndex((t) => t.id === id);
  if (i >= 0) app.toasts.splice(i, 1);
}

export function confirm(req: Omit<ConfirmReq, "resolve" | "opened">): Promise<boolean> {
  return new Promise((resolve) => {
    app.confirm = { ...req, opened: performance.now(), resolve };
  });
}

export async function copy(text: string, what = "Copied") {
  try {
    await writeText(text);
    toast(what, "ok");
  } catch (e) {
    toast(String(e), "error");
  }
}

export function errText(e: unknown) {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}

/**
 * Runs `mutagen <args>` in a pseudo-terminal. The console window opens by itself if the run takes a while or asks a
 * question (SSH password, host key), and on failure; a quick success just shows a toast.
 */
export function runJob(args: string[], title: string, opts: { cwd?: string | null; show?: boolean; quiet?: boolean } = {}) {
  return new Promise<{ ok: boolean; output: string }>(async (resolve) => {
    let id: number;
    try {
      id = await api.startJob(args, title, opts.cwd);
    } catch (e) {
      toast(errText(e), "error");
      resolve({ ok: false, output: errText(e) });
      return;
    }
    attachJob(id, title, resolve, opts);
  });
}

export function createViaJob(spec: CreateSpec) {
  return new Promise<{ ok: boolean; output: string }>(async (resolve) => {
    try {
      const id = await api.createSession(spec);
      attachJob(id, `Create ${spec.kind} session${spec.name ? " " + spec.name : ""}`, resolve, {});
    } catch (e) {
      toast(errText(e), "error");
      resolve({ ok: false, output: errText(e) });
    }
  });
}

const early = new Map<number, { data: string[]; exit?: { code: number | null; ok: boolean; output: string } }>();

function attachJob(id: number, title: string, resolve: Job["resolve"], opts: { show?: boolean; quiet?: boolean }) {
  const job: Job = {
    id, title, term: new Term(), text: "", prompt: "", done: false, ok: null, code: null,
    open: !!opts.show, pinned: !!opts.show, quiet: opts.quiet || opts.show, resolve,
  };
  app.jobs.push(job);
  const pending = early.get(id);
  early.delete(id);
  for (const d of pending?.data ?? []) onData(id, d);
  if (pending?.exit) onExit(id, pending.exit);
  setTimeout(() => {
    const j = app.jobs.find((x) => x.id === id);
    if (j && !j.done) j.open = true;
  }, 1500);
}

function onData(id: number, data: string) {
  const j = app.jobs.find((x) => x.id === id);
  if (!j) {
    const e = early.get(id) ?? { data: [] };
    e.data.push(data);
    early.set(id, e);
    return;
  }
  j.term.write(data);
  j.text = j.term.text();
  const last = j.term.lastLine();
  j.prompt = looksLikePrompt(last) ? last : "";
  if (j.prompt) {
    j.open = true;
    j.pinned = true;
  }
}

function onExit(id: number, p: { code: number | null; ok: boolean; output: string }) {
  const j = app.jobs.find((x) => x.id === id);
  if (!j) {
    const e = early.get(id) ?? { data: [] };
    e.exit = p;
    early.set(id, e);
    // Jobs started in the other window are never claimed here.
    setTimeout(() => early.delete(id), 10_000);
    return;
  }
  j.done = true;
  j.ok = p.ok;
  j.code = p.code;
  j.prompt = "";
  j.resolve({ ok: p.ok, output: p.output });
  const lastLine = p.output.split("\n").filter((l) => /[A-Za-z0-9]/.test(l)).pop() ?? "";
  if (p.ok) {
    if (!j.quiet) toast(`${j.title}: done${lastLine && lastLine.length < 90 ? " — " + lastLine : ""}`, "ok");
    if (!j.pinned) closeJob(id);
  } else {
    j.open = true;
    j.pinned = true;
  }
}

export function closeJob(id: number) {
  const i = app.jobs.findIndex((x) => x.id === id);
  if (i >= 0 && app.jobs[i].done) app.jobs.splice(i, 1);
  else if (i >= 0) app.jobs[i].open = false;
}

// --- session actions -------------------------------------------------------------------------------------------

export type Action = "flush" | "pause" | "resume" | "reset" | "terminate";

const ACTION_WORDS: Record<Action, string> = {
  flush: "Flush",
  pause: "Pause",
  resume: "Resume",
  reset: "Reset",
  terminate: "Terminate",
};

/** Runs a session action on some sessions (by id), or on all of them. Destructive ones ask first. */
export async function sessionAction(kind: Kind, action: Action, ids: string[] | "all", names?: string[]) {
  const what = ids === "all" ? `all ${kind} sessions` : ids.length === 1 ? `“${names?.[0] ?? ids[0]}”` : `${ids.length} ${kind} sessions`;
  if (action === "terminate") {
    const ok = await confirm({
      title: `Terminate ${what}?`,
      body: "Terminating stops and deletes the session for good. Files on both sides stay as they are, but the session's history (what it knows about past changes) is lost.",
      confirm: "Terminate",
      danger: true,
      typeToConfirm: ids === "all" ? "terminate" : undefined,
    });
    if (!ok) return;
  }
  if (action === "reset") {
    const ok = await confirm({
      title: `Reset ${what}?`,
      body: "Resetting forgets the session's sync history, as if it had just been created. The next cycle compares both sides from scratch; in the safe modes differences become conflicts instead of being overwritten.",
      confirm: "Reset",
    });
    if (!ok) return;
  }
  const args: string[] = [kind, action];
  if (action === "flush") args.push("--skip-wait");
  if (ids === "all") args.push("--all");
  else args.push(...ids);
  if (ids !== "all" && ids.length === 0) return;
  await runJob(args, `${ACTION_WORDS[action]} ${what.replace(/[“”]/g, "")}`);
}

export async function daemonAction(action: "start" | "stop" | "restart") {
  try {
    await api.daemon(action);
    toast(`Daemon ${action === "stop" ? "stopped" : action === "start" ? "started" : "restarted"}`, "ok");
  } catch (e) {
    toast(errText(e), "error");
  }
}

export function openCreate(kind: Kind, spec?: Partial<CreateSpec>, replaces?: CreateReq["replaces"]) {
  app.create = { kind, spec, replaces };
}

export function go(view: View) {
  app.view = view;
}

export async function saveSettings(patch: Partial<Settings>) {
  if (!app.settings) return;
  try {
    app.settings = await api.saveSettings({ ...app.settings, ...patch });
  } catch (e) {
    toast(errText(e), "error");
  }
}

export function applyTheme() {
  const pref = app.settings?.theme ?? "system";
  const sys = window.matchMedia("(prefers-color-scheme: dark)").matches;
  app.dark = pref === "dark" || (pref === "system" && sys);
  document.documentElement.dataset.theme = app.dark ? "dark" : "light";
}

export async function init() {
  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyTheme);
  await listen<Snapshot>("snapshot", (e) => {
    app.snap = e.payload;
    // drop selections of sessions that are gone
    if (app.selectedSync && !e.payload.sync.some((s) => s.identifier === app.selectedSync)) app.selectedSync = null;
    if (app.selectedForward && !e.payload.forward.some((s) => s.identifier === app.selectedForward)) app.selectedForward = null;
  });
  await listen<{ id: number; data: string }>("job-data", (e) => onData(e.payload.id, e.payload.data));
  await listen<{ id: number; code: number | null; ok: boolean; output: string }>("job-exit", (e) => onExit(e.payload.id, e.payload));
  await listen<LogEntry>("activity", (e) => {
    const i = app.activity.findIndex((a) => a.id === e.payload.id);
    if (i >= 0) app.activity[i] = e.payload;
    else app.activity.unshift(e.payload);
    if (app.activity.length > 300) app.activity.length = 300;
  });
  await listen<Settings>("settings", (e) => {
    app.settings = e.payload;
    applyTheme();
  });
  await listen<string>("ui-command", (e) => {
    // Sent to the Sync manager window; the main window's Sync page ignores it.
    if (getCurrentWindow().label !== "mutagen") return;
    if (e.payload === "new-sync") openCreate("sync");
    else if (e.payload.startsWith("view:")) app.view = e.payload.slice(5) as View;
  });
  const [env, settings, activity, snap] = await Promise.all([api.envInfo(), api.getSettings(), api.activity(), api.lastSnapshot()]);
  app.env = env;
  setHome(env.home);
  app.settings = settings;
  app.activity = activity;
  if (snap && (snap as Snapshot).daemon) app.snap = snap;
  applyTheme();
  const v = location.hash.slice(1) as View;
  if (v) app.view = v;
}

export async function refreshEnv() {
  app.env = await api.envInfo();
}
