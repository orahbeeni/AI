// Thin wrappers over the Rust commands.
import { invoke } from "@tauri-apps/api/core";
import type {
  AutostartStatus, CreateSpec, EnvInfo, Found, LogEntry, PathStatus, ProjectInfo, Release, RunOutput, Settings, Snapshot,
} from "./types";

export const api = {
  envInfo: () => invoke<EnvInfo>("env_info"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  locateAll: () => invoke<Found[]>("locate_all"),
  refresh: () => invoke<Snapshot>("refresh"),
  lastSnapshot: () => invoke<Snapshot | null>("last_snapshot"),

  startJob: (args: string[], title: string, cwd?: string | null) => invoke<number>("start_job", { args, title, cwd: cwd ?? null }),
  jobInput: (id: number, text: string) => invoke<void>("job_input", { id, text }),
  jobKill: (id: number) => invoke<void>("job_kill", { id }),
  runQuick: (args: string[], title: string) => invoke<RunOutput>("run_quick", { args, title }),
  previewCreate: (spec: CreateSpec) => invoke<{ args: string[]; line: string }>("preview_create", { spec }),
  createSession: (spec: CreateSpec) => invoke<number>("create_session", { spec }),

  daemon: (action: "start" | "stop" | "restart") => invoke<void>("daemon", { action }),
  daemonAutostart: () => invoke<AutostartStatus>("daemon_autostart"),
  setDaemonAutostart: (enable: boolean) => invoke<AutostartStatus>("set_daemon_autostart", { enable }),
  guiAutostart: () => invoke<boolean>("gui_autostart"),
  setGuiAutostart: (enable: boolean) => invoke<boolean>("set_gui_autostart", { enable }),

  releases: () => invoke<Release[]>("releases"),
  installRelease: (release: Release) => invoke<string>("install_release", { release }),
  uninstallManaged: () => invoke<void>("uninstall_managed"),
  pathStatus: () => invoke<PathStatus>("path_status"),
  pathSet: (add: boolean) => invoke<PathStatus>("path_set", { add }),

  resolveConflict: (session: string, root: string, keep: "alpha" | "beta") => invoke<string>("resolve_conflict", { session, root, keep }),
  openPath: (path: string, reveal = false) => invoke<void>("open_path", { path, reveal }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),

  projects: () => invoke<ProjectInfo[]>("projects"),
  projectAdd: (path: string, create: boolean) => invoke<ProjectInfo[]>("project_add", { path, create }),
  projectRemove: (path: string) => invoke<ProjectInfo[]>("project_remove", { path }),
  readText: (path: string) => invoke<string>("read_text", { path }),
  writeText: (path: string, text: string) => invoke<void>("write_text", { path, text }),
  checkYaml: (text: string) => invoke<string | null>("check_yaml", { text }),

  activity: () => invoke<LogEntry[]>("activity"),
  clearActivity: () => invoke<void>("clear_activity"),
  quit: () => invoke<void>("quit"),
};
