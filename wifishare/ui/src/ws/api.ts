import { invoke } from "@tauri-apps/api/core";
import type { AudioCfg, Config, Info, Item, Mode, ShareCfg, Side, Status } from "./types";

export const ws = {
  info: () => invoke<Info>("ws_info"),
  status: () => invoke<Status>("ws_status"),
  saveConfig: (config: Config) => invoke<Config>("ws_save_config", { config }),
  setMode: (mode: Mode) => invoke<Config>("ws_set_mode", { mode }),
  start: () => invoke<void>("ws_start"),
  stop: () => invoke<void>("ws_stop"),
  moveClient: (name: string, side: Side) => invoke<Config>("ws_move_client", { name, side }),
  forget: (name: string) => invoke<void>("ws_forget", { name }),
  pair: (target: string) => invoke<void>("ws_pair", { target }),
  answerPair: (id: number, accept: boolean) => invoke<void>("ws_answer_pair", { id, accept }),
  setAudio: (audio: AudioCfg) => invoke<Config>("ws_set_audio", { audio }),
  setShares: (shares: ShareCfg[]) => invoke<Config>("ws_set_shares", { shares }),
  setAutostart: (on: boolean) => invoke<boolean>("ws_set_autostart", { on }),
  installLauncher: () => invoke<void>("ws_install_launcher"),
  log: () => invoke<string[]>("ws_log"),
  localList: (dir: string | null) => invoke<{ dir: string; parent: string | null; items: Item[] }>("ws_local_list", { dir }),
  localMkdir: (dir: string, name: string) => invoke<void>("ws_local_mkdir", { dir, name }),
  remoteShares: (peer: string) => invoke<{ name: string; write: boolean }[]>("ws_remote_shares", { peer }),
  remoteList: (peer: string, share: string, path: string) => invoke<Item[]>("ws_remote_list", { peer, share, path }),
  remoteMkdir: (peer: string, share: string, path: string) => invoke<void>("ws_remote_mkdir", { peer, share, path }),
  upload: (peer: string, share: string, dir: string, sources: string[]) => invoke<void>("ws_upload", { peer, share, dir, sources }),
  download: (peer: string, share: string, dir: string, names: string[], dest: string) =>
    invoke<void>("ws_download", { peer, share, dir, names, dest }),
  jobCancel: (id: number) => invoke<void>("ws_job_cancel", { id }),
  jobsClear: () => invoke<void>("ws_jobs_clear"),
  openFolder: (path: string) => invoke<void>("ws_open_folder", { path }),
  openSettingsUrl: (url: string) => invoke<void>("ws_open_settings_url", { url }),
  openManager: (view?: string) => invoke<void>("ws_open_manager", { view: view ?? null }),
  quit: () => invoke<void>("ws_quit"),
};
