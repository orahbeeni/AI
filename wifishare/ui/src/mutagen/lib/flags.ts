// Every `create` option the form offers, grouped as in the UI, plus mapping a live session back into a form (for
// "Edit" and "Duplicate", which recreate the session).
import type { CreateSpec, ForwardSession, SyncSession } from "./types";
import { forwardUrl, labelsOf, syncUrl } from "./format";

export interface Opt {
  /** The flag without dashes; side-specific variants add "-alpha"/"-beta" (or "-source"/"-destination"). */
  flag: string;
  label: string;
  help: string;
  choices?: [string, string][];
  placeholder?: string;
  /** Has per-side variants. */
  sided?: boolean;
}

export interface Group {
  title: string;
  opts: Opt[];
}

export const SYNC_MODES: [string, string, string][] = [
  ["two-way-safe", "Two-way safe", "Changes flow both ways. When both sides change a file, nothing is overwritten: you get a conflict to settle. Mutagen's default."],
  ["two-way-resolved", "Two-way, alpha wins", "Changes flow both ways; when both sides change a file, alpha's version wins automatically."],
  ["one-way-safe", "One-way safe", "Alpha → beta. Beta's own changes are kept and never sent back; a clash becomes a conflict."],
  ["one-way-replica", "One-way mirror", "Alpha → beta exactly. Beta becomes a copy of alpha; anything changed there is overwritten or deleted."],
];

export const SYNC_GROUPS: Group[] = [
  {
    title: "Scanning and watching",
    opts: [
      { flag: "watch-mode", label: "Watch mode", help: "How changes are noticed. Portable uses the OS's file events where it can, polling otherwise.", sided: true,
        choices: [["portable", "Portable (default)"], ["force-poll", "Always poll"], ["no-watch", "Don't watch (flush by hand)"]] },
      { flag: "watch-polling-interval", label: "Polling interval (s)", help: "Seconds between polls when polling.", placeholder: "10", sided: true },
      { flag: "scan-mode", label: "Scan mode", help: "Accelerated rescans only what the watcher reports changed.", sided: true,
        choices: [["accelerated", "Accelerated (default)"], ["full", "Full"]] },
      { flag: "probe-mode", label: "Probe mode", help: "Whether to test the filesystem's behaviour (case sensitivity, executability) or assume the platform default.", sided: true,
        choices: [["probe", "Probe (default)"], ["assume", "Assume"]] },
    ],
  },
  {
    title: "Files and links",
    opts: [
      { flag: "symlink-mode", label: "Symbolic links", help: "Portable keeps links that are relative and stay inside the sync root; POSIX raw copies link targets as-is.",
        choices: [["portable", "Portable (default)"], ["ignore", "Ignore links"], ["posix-raw", "POSIX raw"]] },
      { flag: "hash", label: "Hash", help: "How file contents are compared.", choices: [["sha1", "SHA-1 (default)"], ["sha256", "SHA-256"], ["xxh128", "XXH128 (fast)"]] },
      { flag: "max-entry-count", label: "Max entries", help: "Refuse to sync more than this many files and folders.", placeholder: "no limit" },
      { flag: "max-staging-file-size", label: "Max file size", help: "Largest single file to transfer, e.g. 100MB.", placeholder: "no limit" },
      { flag: "stage-mode", label: "Staging", help: "Where incoming files are staged before they are moved into place.", sided: true,
        choices: [["mutagen", "Mutagen data folder (default)"], ["neighboring", "Next to the file"]] },
    ],
  },
  {
    title: "Permissions and ownership",
    opts: [
      { flag: "permissions-mode", label: "Permissions mode", help: "Portable propagates only the executable bit; manual uses the defaults below.",
        choices: [["portable", "Portable (default)"], ["manual", "Manual"]] },
      { flag: "default-file-mode", label: "File mode", help: "Octal, e.g. 0644.", placeholder: "0644", sided: true },
      { flag: "default-directory-mode", label: "Folder mode", help: "Octal, e.g. 0755.", placeholder: "0755", sided: true },
      { flag: "default-owner", label: "Owner", help: "User name or id:NNN for new files.", sided: true },
      { flag: "default-group", label: "Group", help: "Group name or id:NNN for new files.", sided: true },
    ],
  },
  {
    title: "Transfer",
    opts: [
      { flag: "compression", label: "Compression", help: "Compression for data sent between endpoints.", sided: true,
        choices: [["deflate", "Deflate"], ["zstandard", "Zstandard"], ["none", "None"]] },
    ],
  },
];

export const FORWARD_GROUPS: Group[] = [
  {
    title: "Unix sockets and named pipes",
    opts: [
      { flag: "socket-overwrite-mode", label: "Existing socket", help: "What to do if the listening socket file already exists.", sided: true,
        choices: [["leave", "Leave it (default)"], ["overwrite", "Overwrite"]] },
      { flag: "socket-owner", label: "Owner", help: "Owner of the listening socket.", sided: true },
      { flag: "socket-group", label: "Group", help: "Group of the listening socket.", sided: true },
      { flag: "socket-permission-mode", label: "Permissions", help: "Octal, e.g. 0600.", placeholder: "0600", sided: true },
    ],
  },
];

export const IGNORE_SUGGESTIONS = ["node_modules/", ".DS_Store", "*.log", "dist/", "build/", "target/", "vendor/", ".idea/", ".vscode/", "__pycache__/", "*.swp", ".venv/", ".cache/"];

export function emptySpec(kind: CreateSpec["kind"]): CreateSpec {
  return { kind, name: "", labels: [], paused: false, noGlobalConfig: false, configFiles: [], first: "", second: "", ignores: [], options: {} };
}

function put(o: Record<string, string>, k: string, v: unknown) {
  if (v === undefined || v === null || v === "" || v === 0) return;
  o[k] = String(v);
}

function sideOpts(o: Record<string, string>, e: Record<string, any>, suffix: string) {
  put(o, `probe-mode-${suffix}`, e.probeMode);
  put(o, `scan-mode-${suffix}`, e.scanMode);
  put(o, `stage-mode-${suffix}`, e.stageMode);
  put(o, `watch-mode-${suffix}`, e.watch?.mode);
  put(o, `watch-polling-interval-${suffix}`, e.watch?.pollingInterval);
  put(o, `default-file-mode-${suffix}`, e.permissions?.defaultFileMode);
  put(o, `default-directory-mode-${suffix}`, e.permissions?.defaultDirectoryMode);
  put(o, `default-owner-${suffix}`, e.permissions?.defaultOwner);
  put(o, `default-group-${suffix}`, e.permissions?.defaultGroup);
  put(o, `compression-${suffix}`, e.compression?.algorithm);
}

/** A form filled in from a live sync session (its settings as Mutagen reports them). */
export function specFromSync(s: SyncSession): CreateSpec {
  const o: Record<string, string> = {};
  put(o, "mode", s.mode);
  put(o, "hash", s.hash);
  put(o, "max-entry-count", s.maxEntryCount);
  put(o, "max-staging-file-size", s.maxStagingFileSize);
  put(o, "probe-mode", s.probeMode);
  put(o, "scan-mode", s.scanMode);
  put(o, "stage-mode", s.stageMode);
  put(o, "symlink-mode", s.symlink?.mode);
  put(o, "watch-mode", s.watch?.mode);
  put(o, "watch-polling-interval", s.watch?.pollingInterval);
  put(o, "ignore-syntax", s.ignore?.syntax);
  if (s.ignore?.vcs === true || s.ignore?.vcs === "ignore") o["ignore-vcs"] = "true";
  if (s.ignore?.vcs === false || s.ignore?.vcs === "propagate") o["no-ignore-vcs"] = "true";
  put(o, "permissions-mode", s.permissions?.mode);
  put(o, "default-file-mode", s.permissions?.defaultFileMode);
  put(o, "default-directory-mode", s.permissions?.defaultDirectoryMode);
  put(o, "default-owner", s.permissions?.defaultOwner);
  put(o, "default-group", s.permissions?.defaultGroup);
  put(o, "compression", s.compression?.algorithm);
  sideOpts(o, s.alpha as Record<string, any>, "alpha");
  sideOpts(o, s.beta as Record<string, any>, "beta");
  return {
    ...emptySpec("sync"),
    name: s.name ?? "",
    labels: labelsOf(s),
    paused: s.paused,
    first: syncUrl(s.alpha),
    second: syncUrl(s.beta),
    ignores: [...(s.ignore?.paths ?? [])],
    options: o,
  };
}

export function specFromForward(s: ForwardSession): CreateSpec {
  const o: Record<string, string> = {};
  const sock = (src: Record<string, any> | undefined, suffix: string) => {
    const x = suffix ? `-${suffix}` : "";
    put(o, `socket-overwrite-mode${x}`, src?.overwriteMode);
    put(o, `socket-owner${x}`, src?.owner);
    put(o, `socket-group${x}`, src?.group);
    put(o, `socket-permission-mode${x}`, src?.permissionMode);
  };
  sock(s.socket, "");
  sock(s.source.socket, "source");
  sock(s.destination.socket, "destination");
  return {
    ...emptySpec("forward"),
    name: s.name ?? "",
    labels: labelsOf(s),
    paused: s.paused,
    first: forwardUrl(s.source),
    second: forwardUrl(s.destination),
    options: o,
  };
}

/** Settings worth listing in a session's details: [label, value]. */
export function syncSettingsList(s: SyncSession): [string, string][] {
  const out: [string, string][] = [];
  const mode = SYNC_MODES.find((m) => m[0] === (s.mode || "two-way-safe"));
  out.push(["Mode", (mode?.[1] ?? s.mode ?? "") + (s.mode ? "" : " (default)")]);
  const spec = specFromSync(s);
  const all = SYNC_GROUPS.flatMap((g) => g.opts);
  for (const [k, v] of Object.entries(spec.options)) {
    if (k === "mode") continue;
    const base = all.find((o) => k === o.flag || k === `${o.flag}-alpha` || k === `${o.flag}-beta`);
    const side = k.endsWith("-alpha") ? " (alpha)" : k.endsWith("-beta") ? " (beta)" : "";
    const label = base ? base.label + side : k === "ignore-vcs" ? "VCS folders" : k === "no-ignore-vcs" ? "VCS folders" : k;
    const value = k === "ignore-vcs" ? "ignored" : k === "no-ignore-vcs" ? "synced" : base?.choices?.find((c) => c[0] === v)?.[1] ?? v;
    out.push([label, value]);
  }
  return out;
}
