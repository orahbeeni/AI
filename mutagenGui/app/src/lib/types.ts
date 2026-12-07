// Shapes of what the Rust side sends. Session objects are Mutagen's own JSON (`list --template '{{json .}}'`).

export type DaemonState =
  | { state: "running" }
  | { state: "stopped" }
  | { state: "missing" }
  | { state: "versionMismatch"; message: string }
  | { state: "error"; message: string };

export interface Problem {
  path: string;
  error: string;
}

export interface Entry {
  kind: "directory" | "file" | "symlink" | "untracked" | "problematic" | string;
  digest?: string;
  target?: string;
  executable?: boolean;
  contents?: Record<string, Entry>;
}

export interface Change {
  path: string;
  old: Entry | null;
  new: Entry | null;
}

export interface Conflict {
  root: string;
  alphaChanges: Change[];
  betaChanges: Change[];
}

export interface StagingProgress {
  path: string;
  receivedSize: number;
  expectedSize: number;
  receivedFiles: number;
  expectedFiles: number;
  totalReceivedSize: number;
}

export interface Endpoint {
  protocol: "local" | "ssh" | "docker" | string;
  user?: string;
  host?: string;
  port?: number;
  path: string;
  environment?: Record<string, string>;
  parameters?: Record<string, string>;
  connected: boolean;
  scanned: boolean;
  directories?: number;
  files?: number;
  symbolicLinks?: number;
  totalFileSize?: number;
  scanProblems?: Problem[];
  excludedScanProblems?: number;
  transitionProblems?: Problem[];
  excludedTransitionProblems?: number;
  stagingProgress?: StagingProgress;
  // endpoint-specific configuration
  [key: string]: unknown;
}

export interface SyncSession {
  identifier: string;
  version: number;
  creationTime: string;
  creatingVersion: string;
  alpha: Endpoint;
  beta: Endpoint;
  name?: string;
  labels?: Record<string, string>;
  paused: boolean;
  status: string;
  lastError?: string;
  successfulCycles?: number;
  conflicts?: Conflict[];
  excludedConflicts?: number;
  // configuration (only what was set)
  mode?: string;
  hash?: string;
  maxEntryCount?: number;
  maxStagingFileSize?: number | string;
  probeMode?: string;
  scanMode?: string;
  stageMode?: string;
  ignore?: { syntax?: string; paths?: string[]; vcs?: boolean | string };
  symlink?: { mode?: string };
  watch?: { mode?: string; pollingInterval?: number };
  permissions?: { mode?: string; defaultFileMode?: number | string; defaultDirectoryMode?: number | string; defaultOwner?: string; defaultGroup?: string };
  compression?: { algorithm?: string };
}

export interface ForwardEndpoint {
  protocol: string;
  user?: string;
  host?: string;
  port?: number;
  endpoint: string;
  environment?: Record<string, string>;
  socket?: Record<string, unknown>;
  connected: boolean;
}

export interface ForwardSession {
  identifier: string;
  version: number;
  creationTime: string;
  creatingVersion: string;
  source: ForwardEndpoint;
  destination: ForwardEndpoint;
  socket?: { overwriteMode?: string; owner?: string; group?: string; permissionMode?: number | string };
  name?: string;
  labels?: Record<string, string>;
  paused: boolean;
  status: string;
  lastError?: string;
  openConnections: number;
  totalConnections: number;
  totalOutboundData: number;
  totalInboundData: number;
}

export interface Snapshot {
  daemon: DaemonState;
  sync: SyncSession[];
  forward: ForwardSession[];
  time: number;
  exe?: string;
}

export interface Settings {
  mutagenPath: string | null;
  dataDir: string | null;
  projects: string[];
  pollMs: number;
  notify: boolean;
  closeToTray: boolean;
  theme: "system" | "light" | "dark";
  templates: Template[];
  recentEndpoints: string[];
}

export interface Template {
  name: string;
  spec: CreateSpec;
}

export interface EnvInfo {
  os: "linux" | "macos" | "windows" | string;
  arch: string;
  platform: string | null;
  appVersion: string;
  managedDir: string;
  globalConfig: string;
  dataFolder: string | null;
  exe: string | null;
  version: string | null;
  home: string | null;
}

export interface Found {
  path: string;
  source: "custom" | "managed" | "path" | "common";
  version: string | null;
  agentBundle: string | null;
}

export interface Release {
  tag: string;
  version: string;
  prerelease: boolean;
  published: string;
  pageUrl: string;
  asset: { name: string; url: string; size: number } | null;
  sumsUrl: string | null;
}

export interface InstallProgress {
  phase: "download" | "verify" | "extract" | "swap" | "done";
  done: number;
  total: number;
}

export interface PathStatus {
  location: string;
  installed: boolean;
  onPath: boolean;
  foreign: boolean;
}

export interface AutostartStatus {
  enabled: boolean;
  method: "systemd" | "xdg" | "launchd" | "registry" | "none";
  location: string;
  systemdManaged: boolean;
}

export interface ProjectInfo {
  path: string;
  exists: boolean;
  valid: boolean;
  error: string | null;
  syncs: string[];
  forwards: string[];
  commands: string[];
  hooks: string[];
  identifier: string | null;
}

export interface LogEntry {
  id: number;
  time: number;
  title: string;
  command: string;
  ok: boolean | null;
  output: string;
}

export type Kind = "sync" | "forward";

export interface CreateSpec {
  kind: Kind;
  name: string;
  labels: string[];
  paused: boolean;
  noGlobalConfig: boolean;
  configFiles: string[];
  first: string;
  second: string;
  ignores: string[];
  options: Record<string, string>;
}

export interface RunOutput {
  ok: boolean;
  code: number | null;
  stdout: string;
  stderr: string;
}
