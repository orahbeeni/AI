# Mutagen GUI

A desktop app for [Mutagen](https://mutagen.io) — fast file sync and network forwarding for remote development — on
**Ubuntu/Linux, macOS and Windows**. It installs and updates Mutagen for you, runs its daemon, and puts every Mutagen
feature behind buttons, with live status, conflict resolution, notifications and a tray icon.

It is an unofficial front end: it drives the `mutagen` command line (reading its JSON output), so it works with the
same sessions, daemon and configuration as the CLI, and what you do in one shows up in the other.

## What it does

| Area | Features |
| --- | --- |
| **Install** | Finds Mutagen on the PATH, Homebrew, Scoop, Chocolatey… or installs any GitHub release (checked against its `SHA256SUMS`) into the app's own folder, no admin rights; update / reinstall / remove; warns when a binary lacks its agent bundle (SSH and Docker need it); optional `mutagen` command for terminals. |
| **Daemon** | Live state; start / stop / restart; detects a CLI/daemon version mismatch; *start at login* (systemd user service or XDG autostart on Linux, `mutagen daemon register` on macOS/Windows); custom data folder (`MUTAGEN_DATA_DIRECTORY`). |
| **Sync sessions** | List with status, progress, conflicts, problems, labels; filter and search; multi-select **flush / pause / resume / reset / terminate**; details for both endpoints; **resolve conflicts** by keeping alpha's or beta's version (local, SSH and Docker endpoints); scan and transition problems; settings; **Edit** and **Duplicate** (recreate with changes); copy the equivalent CLI command. |
| **New session** | Endpoints as *Local folder / SSH host / Docker container / raw URL*, folder picker, recent endpoints; the four sync modes explained; ignore patterns with suggestions; VCS and ignore syntax; **every advanced `create` flag**, including per-side (alpha/beta) overrides; labels; create paused; extra config files; templates; live command preview. SSH passwords and host-key questions are answered in the app. |
| **Forwarding** | TCP, Unix socket and named-pipe forwards, local/SSH/Docker; connections and traffic; pause / resume / terminate / edit / duplicate; socket options. |
| **Projects** | Add or create `mutagen.yml` project files; start / flush / pause / resume / reset / terminate; run the project's `commands`; see its sessions; edit with YAML checking. |
| **Configuration** | Edit the global `~/.mutagen.yml` with validation and snippets. |
| **Console & activity** | Run any `mutagen` command; a log of everything the app ran, with output and the exact command. |
| **Everywhere** | Command palette (**Ctrl/⌘ K**), tray menu (state colour, flush/pause/resume all, daemon), desktop notifications for conflicts, problems, errors and halted sessions, light/dark theme, start at login. |

Keyboard: **Ctrl/⌘ K** commands · **Ctrl/⌘ N** new sync (**Shift** for a forward) · **Ctrl/⌘ 1–7** pages ·
**Ctrl/⌘ R** refresh · **/** filter · **Ctrl/⌘ S** save in editors.

## Run and build

Needs Node 20+ and Rust. On Ubuntu also:
`sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev build-essential`.

```sh
./run.sh                    # build if needed, then start (Linux)
./tools/build-linux.sh      # dist/: .deb and AppImage
./tools/build-windows.sh    # on Linux: dist/Mutagen GUI_<v>_x64-setup.exe (Windows 10/11, per-user, no admin)
./tools/build-macos.sh      # on a Mac: dist/Mutagen GUI_<v>_<arch>.dmg (ad-hoc signed)
```

The macOS build is signed ad hoc, so the first open needs *System Settings → Privacy & Security → Open Anyway*.

For a step-by-step example of syncing a Mac folder to an Ubuntu machine over SSH, see [MANUAL.md](MANUAL.md).

## Where things live

| | Linux | macOS | Windows |
| --- | --- | --- | --- |
| App settings | `~/.config/MutagenGUI/settings.json` | `~/Library/Application Support/MutagenGUI/` | `%APPDATA%\MutagenGUI\` |
| Mutagen installed by the app | `~/.local/share/MutagenGUI/mutagen/` | `~/Library/Application Support/MutagenGUI/mutagen/` | `%LOCALAPPDATA%\MutagenGUI\mutagen\` |
| `mutagen` for terminals | `~/.local/bin/mutagen` (launcher script) | `~/.local/bin/mutagen` | folder added to the user PATH |
| Mutagen's own data | `~/.mutagen/`, `~/.mutagen.yml` | same | `%USERPROFILE%\.mutagen\`, `.mutagen.yml` |

## How it works

- `core/` (Rust, no UI): finding and installing Mutagen (`locate.rs`, `install.rs`), running it and reading
  `list --template '{{json .}}'` (`cli.rs`), building `create` arguments from the form with an allow-list of flags
  (`args.rs`), login start (`autostart.rs`), project files (`project.rs`), conflict resolution (`resolve.rs`), and a
  pseudo-terminal runner (`pty.rs`, ConPTY on Windows) so Mutagen can ask for SSH passwords. `cargo test -p mutagen-gui-core`.
- `app/` (Tauri 2 + Svelte 5): the window, tray and notifications. State is polled every 1.5 s with
  `MUTAGEN_DISABLE_AUTOSTART=1`, so looking never starts a daemon you stopped. Commands that may prompt run in a
  pseudo-terminal whose output appears in a console window when they take a while or ask something.
- Mutagen runs with the usual tool folders added to its PATH (Homebrew, Docker Desktop, OpenSSH on Windows), so a
  daemon started from the app finds `ssh` and `docker` even when the desktop gives apps a short PATH.
- Downloads use the operating system's trusted certificates, so they work behind company proxies that inspect HTTPS.

## Testing

`tools/xsession.sh` runs the app on a hidden X display with HOME pointed at a temporary folder, so tests never touch
your real daemon, sessions or `~/.mutagen.yml` (note that `ssh` still reads your real `~/.ssh`):

```sh
tools/xsession.sh start           # prints the temporary HOME
tools/xsession.sh mutagen sync create --name t ~/a ~/b    # against the test HOME
tools/xsession.sh drive "key ctrl+2" "click 450 190" "type hello"
tools/xsession.sh shot /tmp/shot.png
tools/xsession.sh stop
```
