// The main window's state: the engine status (pushed as "ws-status"), the saved settings and
// which page is open. Toasts, confirmations and the theme come from the Mutagen side's state, so
// both halves of the window look and behave the same.

import { listen } from "@tauri-apps/api/event";
import { errText, toast } from "../mutagen/lib/state.svelte";
import { ws } from "./api";
import type { Config, Info, Status } from "./types";

export type Page = "overview" | "screens" | "files" | "sync" | "settings" | "log";

export const st = $state({
  page: "overview" as Page,
  info: null as Info | null,
  status: null as Status | null,
  /// The settings as saved (Settings keeps its own draft).
  config: null as Config | null,
  /// Address being paired with, while pairing runs.
  pairing: null as string | null,
  /// The Files page shows this peer next (Browse on a phone).
  filesPeer: null as string | null,
  now: Date.now(),
});

let lastNotice = 0;

function onStatus(s: Status) {
  st.status = s;
  if (s.notice && s.notice.at !== lastNotice) {
    const fresh = Date.now() - s.notice.at < 6000;
    lastNotice = s.notice.at;
    const t = s.notice.text;
    if (st.pairing && (t.startsWith("Paired") || t.startsWith("Pairing failed"))) st.pairing = null;
    if (fresh) toast(t, t.startsWith("Pairing failed") ? "error" : t.startsWith("Paired") ? "ok" : "info");
  }
}

export async function initWs() {
  await listen<Status>("ws-status", (e) => onStatus(e.payload));
  const [info, status] = await Promise.all([ws.info(), ws.status()]);
  st.info = info;
  st.config = info.config;
  lastNotice = status.notice?.at ?? 0;
  onStatus(status);
  setInterval(() => (st.now = Date.now()), 1000);
}

/** Runs an action and shows its error as a toast. */
export async function act<T>(f: () => Promise<T>): Promise<T | undefined> {
  try {
    return await f();
  } catch (e) {
    toast(errText(e), "error");
    return undefined;
  }
}

export async function reloadInfo() {
  const info = await ws.info();
  st.info = info;
  st.config = info.config;
}

/** "45 s", "3 min", "2 h 5 min" since a Unix-ms time. */
export function span(since: number) {
  const s = Math.max(0, Math.floor((st.now - since) / 1000));
  if (s < 60) return `${s} s`;
  if (s < 3600) return `${Math.floor(s / 60)} min`;
  return `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} min`;
}

export function ago(at: number) {
  return st.now - at < 3000 ? "just now" : `${span(at)} ago`;
}

export function shortKey(fp: string) {
  return fp.split(":").slice(0, 4).join(":");
}

export const sideLabel: Record<string, string> = { left: "Left", right: "Right", top: "Above", bottom: "Below" };

/** What the sidebar's status card says, and its colour. */
export function headline(s: Status | null, c: Config | null): { text: string; tone: "ok" | "warn" | "off" | "error" | "busy" } {
  if (!s || !c) return { text: "Starting…", tone: "busy" };
  if (!s.running) return s.error ? { text: "Stopped (error)", tone: "error" } : { text: "Stopped", tone: "off" };
  if (c.mode === "server") {
    if (!s.capturing) return { text: "Clipboard only", tone: "warn" };
    if (s.clients.length === 0) return { text: "Waiting for computers", tone: "warn" };
    if (s.clients.length === 1) return { text: `Sharing with ${s.clients[0].name}`, tone: "ok" };
    return { text: `Sharing with ${s.clients.length} computers`, tone: "ok" };
  }
  switch (s.link.state) {
    case "connected": return { text: `Connected to ${s.link.server}`, tone: "ok" };
    case "searching": return { text: `Looking for ${s.link.server}`, tone: "warn" };
    case "unpaired": return { text: "Not paired", tone: "warn" };
    default: return { text: "Starting…", tone: "busy" };
  }
}
