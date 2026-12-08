// What the Rust side sends (app/src/gui/view.rs and ws.rs).

export type Mode = "server" | "client";
export type Side = "left" | "right" | "top" | "bottom";
export interface Rect { x: number; y: number; w: number; h: number }
export interface Screen { monitors: Rect[] }

export interface ClientLayout { name: string; side: Side; speed: number; swap_cmd_ctrl: boolean | null }
export interface ShareCfg { name: string; path: string; write: boolean }
export interface AudioCfg { send: boolean; play_here: boolean; receive: boolean; buffer_ms: number }

export interface Config {
  mode: Mode | null;
  name: string;
  port: number;
  network: { heartbeat_ms: number; timeout_ms: number };
  server: { default_side: Side; swap_cmd_ctrl: boolean; clients: ClientLayout[] };
  client: { server: string | null; screen: number[][] | null; scroll_speed: number | null };
  clipboard: { enabled: boolean; max_files_mb: number; max_text_mb: number; max_image_mb: number };
  audio: AudioCfg;
  files: { shares: ShareCfg[] };
  phone: { enabled: boolean; inbox: string | null };
  gui: { start_sharing: boolean; keep_running: boolean };
}

export interface Info {
  config: Config;
  key: string;
  configFile: string;
  screen: Screen;
  autostart: boolean;
  launcherInstalled: boolean;
  canSendAudio: boolean;
  hasTray: boolean;
  os: string;
  version: string;
  defaultInbox: string | null;
  home: string | null;
}

export interface Peer { name: string; key: string; fingerprint: string; role: "server" | "client" | "phone"; lastAddr: string | null }

export type Link =
  | { state: "idle" }
  | { state: "unpaired" }
  | { state: "searching"; server: string; since: number; error: string | null }
  | { state: "connected"; server: string; addr: string; since: number; rtt: number | null };

export interface ClientInfo { name: string; os: string; addr: string; screen: Screen; side: Side; since: number; rtt: number | null }
export interface PhoneInfo { name: string; addr: string; since: number; rtt: number | null }
export interface PairPrompt { id: number; peer: string; os: string; addr: string; code: string; incoming: boolean }
export interface FileJob {
  id: number; kind: "download" | "upload"; peer: string; what: string; place: string;
  done: number; total: number; state: "running" | "waiting" | "done" | "failed" | "cancelled"; reason: string | null;
}

export interface Status {
  running: boolean;
  error: string | null;
  warnings: string[];
  localScreen: Screen | null;
  capturing: boolean;
  clients: ClientInfo[];
  phones: PhoneInfo[];
  active: string | null;
  link: Link;
  discovered: { name: string; addr: string; paired: boolean; key: string }[];
  clipboard: { text: string; at: number } | null;
  transfers: { label: string; done: number; total: number }[];
  audio: { peer: string; sending: boolean; since: number; packets: number; lost: number }[];
  notice: { text: string; at: number } | null;
  pairPrompts: PairPrompt[];
  jobs: FileJob[];
  peers: Peer[];
  filesReady: boolean;
}

export interface Item { name: string; dir: boolean; size: number }
